//! The MCP server that AI apps start and talk to over stdin and stdout.

use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::SystemTime;

use rmcp::handler::server::router::tool::ToolRouter;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::{CallToolResult, ContentBlock, Implementation, MetaObject, ServerCapabilities, ServerConfig};
use rmcp::{ServerHandler, ServiceExt, tool, tool_handler, tool_router};
use schemars::JsonSchema;
use serde::Deserialize;
use tokio::sync::Semaphore;

use crate::access::{check_allowed, display, parse_location, places};
use crate::convert::{Outcome, convert_file};
use crate::search;

/// AI apps refuse very large tool results, so long documents are sent in parts.
pub const PART_SIZE: usize = 60_000;
const MAX_AT_ONCE: usize = 4;
const KEPT_DOCUMENTS: usize = 4;

type Version = (Option<SystemTime>, u64);
type Shared = Arc<OnceLock<Outcome<Arc<Vec<char>>>>>;

#[derive(Default)]
struct Kept {
    /// Recent results, so reading a long file in parts converts it once.
    recent: VecDeque<(PathBuf, Version, Shared)>,
    /// The version of each long file whose first part was sent.
    started: HashMap<PathBuf, Version>,
}

#[derive(Default)]
pub struct DocumentReader {
    kept: Mutex<Kept>,
}

impl DocumentReader {
    fn kept(&self) -> std::sync::MutexGuard<'_, Kept> {
        self.kept.lock().unwrap_or_else(|broken| broken.into_inner())
    }

    pub fn read(&self, location: &str, offset: i64) -> Outcome {
        let path = check_allowed(&parse_location(location)?, &places())?;
        let info = std::fs::metadata(&path).map_err(|_| format!("File not found: {}", display(&path)))?;
        let version = (info.modified().ok(), info.len());
        if offset > 0 && self.kept().started.get(&path).is_some_and(|started| *started != version) {
            return Err("The file has changed since you read the first part. Start again with offset=0.".into());
        }
        let text = self.convert(&path, version)?;
        let Some(start) = usize::try_from(offset).ok().filter(|start| *start < text.len()) else {
            return Err(format!("offset must be between 0 and {}.", text.len().saturating_sub(1)).into());
        };
        let end = (start + PART_SIZE).min(text.len());
        let mut part: String = text[start..end].iter().collect();
        if end < text.len() {
            if start == 0 {
                self.kept().started.insert(path, version);
            }
            part.push_str(&format!(
                "\n\n[Showing characters {start}-{end} of {}. To read on, call this tool again with offset={end}.]",
                text.len()
            ));
        }
        Ok(part)
    }

    fn convert(&self, path: &Path, version: Version) -> Outcome<Arc<Vec<char>>> {
        let shared = {
            let mut kept = self.kept();
            let known = kept.recent.iter().position(|(file, kind, _)| file == path && *kind == version);
            let entry = known.and_then(|place| kept.recent.remove(place)).unwrap_or_else(|| (path.to_path_buf(), version, Shared::default()));
            let shared = entry.2.clone();
            kept.recent.push_back(entry);
            while kept.recent.len() > KEPT_DOCUMENTS {
                kept.recent.pop_front();
            }
            shared
        };
        // Someone else may ask for the same file at the same time. Then both wait for one result.
        let result = shared.get_or_init(|| convert_file(path, &|_| ()).map(|text| Arc::new(text.chars().collect()))).clone();
        if result.is_err() {
            // The next try may work, for example when the file was open in another program.
            self.kept().recent.retain(|(_, _, other)| !Arc::ptr_eq(other, &shared));
        }
        result
    }
}

#[derive(Deserialize, JsonSchema)]
struct Document {
    /// Full path to the file, for example C:\Users\me\report.pdf. Use find_files first if you do not know it.
    path: String,
    /// Where to continue in a long document. Start with 0.
    #[serde(default)]
    offset: i64,
}

#[derive(Deserialize, JsonSchema)]
struct Search {
    /// Words from the file name, for example "invoice march" or "*.pdf". Leave it empty to list all documents.
    #[serde(default)]
    name: String,
}

#[derive(Clone)]
struct Server {
    reader: Arc<DocumentReader>,
    limit: Arc<Semaphore>,
    tool_router: ToolRouter<Self>,
}

impl Server {
    /// Off the main thread, so a slow file does not hold up other requests.
    async fn run(&self, work: impl FnOnce() -> Outcome + Send + 'static) -> CallToolResult {
        let Ok(permit) = self.limit.clone().acquire_owned().await else { return failed("2md is closing.".into()) };
        let result = tokio::task::spawn_blocking(move || {
            let _permit = permit;
            work()
        });
        match result.await {
            Ok(Ok(text)) => CallToolResult::success(vec![ContentBlock::text(text)]),
            Ok(Err(problem)) => failed(problem.0),
            Err(_) => failed("2md had an unexpected problem.".into()),
        }
    }
}

fn failed(message: String) -> CallToolResult {
    CallToolResult::error(vec![ContentBlock::text(message)])
}

/// Claude Code puts results of more than 50,000 characters in a file, and the AI then only sees the beginning. This asks
/// it not to do that with our parts.
fn show_whole_parts() -> MetaObject {
    let mut meta = MetaObject::default();
    meta.insert("anthropic/maxResultSizeChars".into(), (PART_SIZE + 10_000).into());
    meta
}

#[tool_router(router = tool_router)]
impl Server {
    /// Read a document on the user's computer and return its text as Markdown.
    ///
    /// Use this instead of reading PDF or Office files directly. Works with PDF (also scanned), Word, Excel,
    /// PowerPoint, OpenDocument, RTF, Outlook .msg, EPUB, HTML, CSV, JSON, XML, ZIP and text files, and with
    /// text in pictures (PNG, JPEG, TIFF). Files in hidden or system folders and on network drives cannot be read.
    #[tool(annotations(read_only_hint = true, open_world_hint = false), meta = show_whole_parts())]
    async fn convert_to_markdown(&self, Parameters(document): Parameters<Document>) -> CallToolResult {
        let reader = self.reader.clone();
        self.run(move || reader.read(&document.path, document.offset)).await
    }

    /// List documents on the user's computer, newest first, with their full paths.
    ///
    /// Searches the user folder (Documents, Downloads, Desktop and more) and other drives.
    #[tool(annotations(read_only_hint = true, open_world_hint = false))]
    async fn find_files(&self, Parameters(search): Parameters<Search>) -> CallToolResult {
        self.run(move || Ok(search::find_files(&places(), &search.name))).await
    }
}

#[tool_handler(router = self.tool_router)]
impl ServerHandler for Server {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build()).with_server_info(Implementation::new("2md", env!("CARGO_PKG_VERSION")))
    }
}

pub fn run() -> i32 {
    // Before anything waits for input. A missing part is reported when a PDF is read.
    let _ = crate::pdf::prepare();
    let Ok(runtime) = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build() else { return 1 };
    let server = Server { reader: Arc::default(), limit: Arc::new(Semaphore::new(MAX_AT_ONCE)), tool_router: Server::tool_router() };
    let ended = runtime.block_on(async {
        let running = server.serve(rmcp::transport::stdio()).await.map_err(|_| ())?;
        running.waiting().await.map_err(|_| ())
    });
    // The app that started us is gone. Do not finish work nobody will read.
    std::process::exit(i32::from(ended.is_err()));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn claude_code_shows_whole_parts() {
        let tools = Server::tool_router().list_all();
        let convert = tools.iter().find(|tool| tool.name == "convert_to_markdown").unwrap();
        let limit = convert.meta.as_ref().unwrap()["anthropic/maxResultSizeChars"].as_u64().unwrap();
        // The line that says how to read on is added to a part.
        assert!(limit > PART_SIZE as u64 + 1_000);
    }
}
