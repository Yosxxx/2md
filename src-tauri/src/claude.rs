//! Finds Claude on this computer and adds or removes our MCP server.

use std::fs;
use std::io::ErrorKind;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde::Serialize;
use serde_json::{json, Map, Value};

use crate::{dirs, files};

/// Not just "doc2md": other MCP servers already use that name.
pub const SERVER_NAME: &str = "doc2md-desktop";

const CONFIG_NAME: &str = "claude_desktop_config.json";
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Status {
    Connected,
    /// Our entry is there but points somewhere else, for example an old install.
    Outdated,
    NotConnected,
    /// Claude's settings could not be read, so we leave them alone.
    Unreadable,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Target {
    pub id: String,
    pub name: String,
    pub kind: Kind,
    pub status: Status,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    Desktop,
    Code,
}

enum Place {
    Desktop(PathBuf),
    Code(PathBuf),
}

struct Found {
    id: String,
    name: String,
    place: Place,
}

fn is_claude_folder(dir: &Path) -> bool {
    dir.join(CONFIG_NAME).is_file() || dir.join("config.json").is_file()
}

fn subfolders(dir: &Path) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_dir())
        .collect();
    found.sort();
    found
}

/// Claude Desktop has used three locations. Newer versions leave old files behind,
/// so an older location only counts when no newer one is in use.
fn desktop_folders(local: Option<&Path>, roaming: Option<&Path>) -> Vec<PathBuf> {
    if let Some(local) = local {
        let current: Vec<PathBuf> = subfolders(&local.join("Claude-Data"))
            .into_iter()
            .filter(|dir| is_claude_folder(dir))
            .collect();
        if !current.is_empty() {
            return current;
        }
        let packaged: Vec<PathBuf> = subfolders(&local.join("Packages"))
            .into_iter()
            .filter(|dir| {
                let name = dir.file_name().unwrap_or_default().to_string_lossy();
                name.starts_with("Claude_")
            })
            .map(|dir| dir.join("LocalCache").join("Roaming").join("Claude"))
            .filter(|dir| is_claude_folder(dir))
            .collect();
        if !packaged.is_empty() {
            return packaged;
        }
    }
    roaming
        .map(|dir| dir.join("Claude"))
        .filter(|dir| is_claude_folder(dir))
        .into_iter()
        .collect()
}

fn desktop_name(dir: &Path, only_one: bool) -> String {
    let folder = dir.file_name().unwrap_or_default().to_string_lossy();
    // The main profile is named after the Windows package: Claude_<publisher id>.
    if only_one || folder.to_lowercase().starts_with("claude_") {
        "Claude Desktop".into()
    } else {
        format!("Claude Desktop ({folder})")
    }
}

fn find_claude_cli() -> Option<PathBuf> {
    if let Ok(path) = which::which("claude") {
        return Some(path);
    }
    let native = dirs::home().map(|dir| dir.join(".local").join("bin").join("claude.exe"));
    let npm = dirs::roaming().map(|dir| dir.join("npm").join("claude.cmd"));
    [native, npm].into_iter().flatten().find(|path| path.is_file())
}

fn code_config_file() -> Option<PathBuf> {
    dirs::claude_code_config()
        .or_else(dirs::home)
        .map(|dir| dir.join(".claude.json"))
}

fn find() -> Vec<Found> {
    let folders = desktop_folders(dirs::local().as_deref(), dirs::roaming().as_deref());
    let only_one = folders.len() == 1;
    let mut found: Vec<Found> = folders
        .into_iter()
        .map(|dir| Found {
            id: format!("desktop:{}", dir.display()),
            name: desktop_name(&dir, only_one),
            place: Place::Desktop(dir.join(CONFIG_NAME)),
        })
        .collect();
    if let Some(cli) = find_claude_cli() {
        found.push(Found {
            id: "code".into(),
            name: "Claude Code".into(),
            place: Place::Code(cli),
        });
    }
    found
}

fn read_config(path: &Path) -> Result<Map<String, Value>, String> {
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(err) if err.kind() == ErrorKind::NotFound => return Ok(Map::new()),
        Err(err) => return Err(format!("Could not read {}: {err}", path.display())),
    };
    if bytes.iter().all(u8::is_ascii_whitespace) {
        return Ok(Map::new());
    }
    match files::parse_json(&bytes) {
        Ok(Value::Object(map)) => Ok(map),
        _ => Err(format!(
            "Claude's settings file is not valid, so nothing was changed: {}",
            path.display()
        )),
    }
}

fn status_of(config: Result<Map<String, Value>, String>, helper: &Path) -> Status {
    let Ok(config) = config else {
        return Status::Unreadable;
    };
    match config.get("mcpServers").and_then(|servers| servers.get(SERVER_NAME)) {
        None => Status::NotConnected,
        Some(entry) => {
            let command = entry.get("command").and_then(Value::as_str).unwrap_or("");
            if command.eq_ignore_ascii_case(&helper.to_string_lossy()) {
                Status::Connected
            } else {
                Status::Outdated
            }
        }
    }
}

fn backup_and_write(path: &Path, config: Map<String, Value>) -> Result<(), String> {
    if path.is_file() {
        let backup = path.with_file_name(format!("{CONFIG_NAME}.bak-doc2md"));
        fs::copy(path, backup)
            .map_err(|err| format!("Could not back up Claude's settings: {err}"))?;
    }
    let text = serde_json::to_vec_pretty(&Value::Object(config)).map_err(|err| err.to_string())?;
    files::write_atomic(path, &text)
        .map_err(|err| format!("Could not save Claude's settings: {err}"))
}

fn add_to_config(path: &Path, helper: &Path, settings: &Path) -> Result<(), String> {
    let mut config = read_config(path)?;
    let servers = config.entry("mcpServers").or_insert_with(|| json!({}));
    let Some(servers) = servers.as_object_mut() else {
        return Err("Claude's list of MCP servers is not valid, so nothing was changed.".into());
    };
    servers.insert(
        SERVER_NAME.into(),
        json!({
            "command": helper.to_string_lossy(),
            "args": ["mcp", "--settings", settings.to_string_lossy()],
        }),
    );
    backup_and_write(path, config)
}

fn remove_from_config(path: &Path) -> Result<(), String> {
    let mut config = read_config(path)?;
    let removed = config
        .get_mut("mcpServers")
        .and_then(Value::as_object_mut)
        // shift_remove keeps the other servers in the order the user had them.
        .and_then(|servers| servers.shift_remove(SERVER_NAME));
    if removed.is_none() {
        return Ok(());
    }
    backup_and_write(path, config)
}

/// Claude Code changes its settings file while it runs, so we go through its own command.
fn run_claude(cli: &Path, args: &[&str]) -> Result<(), String> {
    let mut command = Command::new(cli);
    command.args(args).creation_flags(CREATE_NO_WINDOW);
    if let Some(dir) = dirs::claude_code_config() {
        command.env("CLAUDE_CONFIG_DIR", dir);
    }
    let output = command
        .output()
        .map_err(|err| format!("Could not run Claude Code: {err}"))?;
    if output.status.success() {
        return Ok(());
    }
    let details = String::from_utf8_lossy(&output.stderr).trim().to_string();
    Err(format!("Claude Code reported a problem: {details}"))
}

pub fn targets(helper: &Path) -> Vec<Target> {
    find()
        .into_iter()
        .map(|found| {
            let (kind, config) = match &found.place {
                Place::Desktop(path) => (Kind::Desktop, read_config(path)),
                Place::Code(_) => (
                    Kind::Code,
                    code_config_file().map_or(Ok(Map::new()), |path| read_config(&path)),
                ),
            };
            Target {
                id: found.id,
                name: found.name,
                kind,
                status: status_of(config, helper),
            }
        })
        .collect()
}

fn find_by_id(id: &str) -> Result<Found, String> {
    find()
        .into_iter()
        .find(|found| found.id == id)
        .ok_or_else(|| "That Claude app is no longer on this computer.".into())
}

pub fn connect(id: &str, helper: &Path, settings: &Path) -> Result<(), String> {
    match find_by_id(id)?.place {
        Place::Desktop(path) => add_to_config(&path, helper, settings),
        Place::Code(cli) => {
            // "add" refuses to replace an entry, so clear an old one first.
            let _ = run_claude(&cli, &["mcp", "remove", "--scope", "user", SERVER_NAME]);
            run_claude(
                &cli,
                &[
                    "mcp",
                    "add",
                    "--scope",
                    "user",
                    SERVER_NAME,
                    "--",
                    &helper.to_string_lossy(),
                    "mcp",
                    "--settings",
                    &settings.to_string_lossy(),
                ],
            )
        }
    }
}

pub fn disconnect(id: &str) -> Result<(), String> {
    match find_by_id(id)?.place {
        Place::Desktop(path) => remove_from_config(&path),
        Place::Code(cli) => run_claude(&cli, &["mcp", "remove", "--scope", "user", SERVER_NAME]),
    }
}

/// Used by the uninstaller. Carries on past problems, since nobody is there to see them.
pub fn disconnect_all() {
    for target in targets(Path::new("")) {
        if target.status == Status::Outdated {
            let _ = disconnect(&target.id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn helper() -> PathBuf {
        PathBuf::from("C:\\Apps\\Doc2MD\\helper\\doc2md-helper.exe")
    }

    fn settings() -> PathBuf {
        PathBuf::from("C:\\Users\\me\\.doc2md\\settings.json")
    }

    #[test]
    fn keeps_everything_else_in_the_config() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(CONFIG_NAME);
        let before = r#"{"zeta": 1, "mcpServers": {"other": {"command": "x"}}, "alpha": {"n": 0.1}}"#;
        fs::write(&path, before).unwrap();

        add_to_config(&path, &helper(), &settings()).unwrap();
        assert_eq!(status_of(read_config(&path), &helper()), Status::Connected);
        let backup = dir.path().join(format!("{CONFIG_NAME}.bak-doc2md"));
        assert_eq!(fs::read_to_string(backup).unwrap(), before);

        remove_from_config(&path).unwrap();
        let after = Value::Object(read_config(&path).unwrap());
        // Compared as text, because the order of the keys matters here too.
        let expected: Value = serde_json::from_str(before).unwrap();
        assert_eq!(after.to_string(), expected.to_string());
    }

    #[test]
    fn creates_a_missing_config_and_accepts_a_bom() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(CONFIG_NAME);
        add_to_config(&path, &helper(), &settings()).unwrap();
        assert_eq!(status_of(read_config(&path), &helper()), Status::Connected);

        fs::write(&path, b"\xEF\xBB\xBF{\"a\": 1}").unwrap();
        add_to_config(&path, &helper(), &settings()).unwrap();
        assert_eq!(read_config(&path).unwrap()["a"], 1);
    }

    #[test]
    fn never_overwrites_a_config_it_cannot_read() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(CONFIG_NAME);
        for broken in ["{oops", "[]", r#"{"mcpServers": []}"#] {
            fs::write(&path, broken).unwrap();
            assert!(add_to_config(&path, &helper(), &settings()).is_err());
            assert_eq!(fs::read_to_string(&path).unwrap(), broken);
        }
    }

    #[test]
    fn notices_an_entry_from_an_old_install() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(CONFIG_NAME);
        add_to_config(&path, Path::new("D:\\old\\doc2md-helper.exe"), &settings()).unwrap();
        assert_eq!(status_of(read_config(&path), &helper()), Status::Outdated);
    }

    #[test]
    fn prefers_the_newest_claude_location() {
        let root = tempfile::tempdir().unwrap();
        let (local, roaming) = (root.path().join("Local"), root.path().join("Roaming"));
        let add = |dir: PathBuf| {
            fs::create_dir_all(&dir).unwrap();
            fs::write(dir.join("config.json"), "{}").unwrap();
            dir
        };
        let find = || desktop_folders(Some(&local), Some(&roaming));

        assert!(find().is_empty());
        let classic = add(roaming.join("Claude"));
        assert_eq!(find(), [classic]);
        let packaged = add(local.join("Packages\\Claude_abc\\LocalCache\\Roaming\\Claude"));
        assert_eq!(find(), [packaged]);
        let second = add(local.join("Claude-Data\\claude-account2"));
        let main = add(local.join("Claude-Data\\claude_abc"));
        assert_eq!(find(), [second.clone(), main.clone()]);
        assert_eq!(desktop_name(&main, false), "Claude Desktop");
        assert_eq!(desktop_name(&second, false), "Claude Desktop (claude-account2)");
    }
}
