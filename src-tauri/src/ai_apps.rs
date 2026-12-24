//! Finds AI apps on this computer and adds or removes our MCP server in their settings.

use std::collections::HashMap;
use std::fs;
use std::io::ErrorKind;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant, SystemTime};

use serde::Serialize;
use serde_json::{json, Map, Value};
use toml_edit::{value, Array, DocumentMut, Item, Table};

use crate::{dirs, files};

/// Not just "doc2md": other MCP servers already use that name.
pub const SERVER_NAME: &str = "doc2md-desktop";

const DESKTOP_CONFIG: &str = "claude_desktop_config.json";
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const MAX_COMMAND_TIME: Duration = Duration::from_secs(30);

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Status {
    Connected,
    /// Our entry is there but points somewhere else, for example an old install.
    Outdated,
    NotConnected,
    /// The app's settings could not be read, so we leave them alone.
    Unreadable,
}

/// What the window shows for one AI app.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AiApp {
    pub id: String,
    pub name: String,
    pub status: Status,
    pub problem: Option<String>,
    /// What the user does after a change, for the app to notice it.
    pub next_step: String,
}

/// The program and arguments that start our MCP server.
pub struct Server {
    pub helper: PathBuf,
    pub settings: PathBuf,
}

impl Server {
    fn args(&self) -> [String; 3] {
        let settings = self.settings.to_string_lossy().into_owned();
        ["mcp".into(), "--settings".into(), settings]
    }

    fn command(&self) -> String {
        self.helper.to_string_lossy().into_owned()
    }

    /// For apps we do not know: most of them accept this.
    pub fn manual_setup(&self) -> String {
        let entry = json!({ "command": self.command(), "args": self.args() });
        let config = json!({ "mcpServers": { SERVER_NAME: entry } });
        serde_json::to_string_pretty(&config).unwrap_or_default()
    }
}

enum Place {
    /// A JSON file with a list named "mcpServers". `extra` is added to our entry.
    Json { path: PathBuf, extra: Value },
    /// Codex keeps its list in TOML.
    Toml { path: PathBuf },
    /// Claude Code changes its settings while it runs, so we go through its own command.
    ClaudeCode { cli: PathBuf },
}

struct Found {
    id: String,
    name: String,
    place: Place,
    next_step: String,
}

impl Found {
    fn new(id: &str, name: &str, place: Place, next_step: &str) -> Self {
        Self { id: id.into(), name: name.into(), place, next_step: next_step.into() }
    }

    fn json(id: &str, name: &str, path: PathBuf, extra: Value) -> Self {
        let next_step = format!("Restart {name} to finish.");
        Self::new(id, name, Place::Json { path, extra }, &next_step)
    }

    /// The command in our entry, or None without an entry.
    fn current_command(&self) -> Result<Option<String>, String> {
        let command = match &self.place {
            Place::Json { path, .. } => command_in(&read_json(path)?)?,
            Place::ClaudeCode { .. } => match claude_code_file() {
                Some(path) => command_in(&read_json(&path)?)?,
                None => None,
            },
            Place::Toml { path } => read_toml(path)?
                .get("mcp_servers")
                .and_then(|servers| servers.get(SERVER_NAME))
                .map(|entry| entry.get("command").and_then(Item::as_str).unwrap_or("").into()),
        };
        Ok(command)
    }

    fn describe(&self, server: &Server) -> AiApp {
        let (status, problem) = match self.current_command() {
            Err(problem) => (Status::Unreadable, Some(problem)),
            Ok(None) => (Status::NotConnected, None),
            Ok(Some(command)) if command.eq_ignore_ascii_case(&server.command()) => {
                (Status::Connected, None)
            }
            Ok(Some(_)) => (Status::Outdated, None),
        };
        AiApp {
            id: self.id.clone(),
            name: self.name.clone(),
            status,
            problem,
            next_step: self.next_step.clone(),
        }
    }

    fn connect(&self, server: &Server) -> Result<(), String> {
        match &self.place {
            Place::Json { path, extra } => add_to_json(path, server, extra)?,
            Place::Toml { path } => add_to_toml(path, server)?,
            Place::ClaudeCode { cli } => {
                // "add" refuses to replace an entry, so clear an old one first.
                if self.current_command()?.is_some() {
                    run_claude(cli, &["mcp", "remove", "--scope", "user", SERVER_NAME])?;
                }
                let (command, args) = (server.command(), server.args());
                let mut line = vec!["mcp", "add", "--scope", "user", SERVER_NAME, "--", &command];
                line.extend(args.iter().map(String::as_str));
                run_claude(cli, &line)?;
            }
        }
        match self.describe(server).status {
            Status::Connected => Ok(()),
            _ => Err(format!("{} did not keep the connection. Try the manual setup below.", self.name)),
        }
    }

    fn disconnect(&self) -> Result<(), String> {
        match &self.place {
            Place::Json { path, .. } => remove_from_json(path),
            Place::Toml { path } => remove_from_toml(path),
            Place::ClaudeCode { cli } => {
                run_claude(cli, &["mcp", "remove", "--scope", "user", SERVER_NAME])
            }
        }
    }
}

// Finding apps

fn is_claude_folder(dir: &Path) -> bool {
    dir.join(DESKTOP_CONFIG).is_file() || dir.join("config.json").is_file()
}

fn folder_name(dir: &Path) -> String {
    dir.file_name().unwrap_or_default().to_string_lossy().into_owned()
}

fn subfolders(dir: &Path) -> Vec<PathBuf> {
    let entries = fs::read_dir(dir).into_iter().flatten().flatten();
    entries.map(|entry| entry.path()).filter(|path| path.is_dir()).collect()
}

/// The main profile and the packaged app are named after the package: Claude_<publisher id>.
fn has_package_name(dir: &Path) -> bool {
    folder_name(dir).to_lowercase().starts_with("claude_")
}

/// Claude Desktop has used three locations. Newer versions leave old files behind,
/// so an older location only counts when no newer one is in use.
/// Returns the folder with the settings, and the folder that tells profiles apart.
fn desktop_folders(local: Option<&Path>, roaming: Option<&Path>) -> Vec<(PathBuf, String)> {
    if let Some(local) = local {
        let mut current = subfolders(&local.join("Claude-Data"));
        current.retain(|dir| is_claude_folder(dir));
        if !current.is_empty() {
            current.sort_by_key(|dir| (!has_package_name(dir), folder_name(dir)));
            return current.into_iter().map(|dir| (dir.clone(), folder_name(&dir))).collect();
        }
        let mut packages = subfolders(&local.join("Packages"));
        packages.retain(|dir| has_package_name(dir));
        packages.sort();
        let packaged: Vec<_> = packages
            .into_iter()
            .map(|dir| (dir.join("LocalCache").join("Roaming").join("Claude"), folder_name(&dir)))
            .filter(|(dir, _)| is_claude_folder(dir))
            .collect();
        if !packaged.is_empty() {
            return packaged;
        }
    }
    let classic = roaming.map(|dir| dir.join("Claude")).filter(|dir| is_claude_folder(dir));
    classic.into_iter().map(|dir| (dir, "Claude".into())).collect()
}

fn find_claude_desktop() -> Vec<Found> {
    let folders = desktop_folders(dirs::local().as_deref(), dirs::roaming().as_deref());
    let folders = folders.into_iter().enumerate();
    folders
        .map(|(index, (dir, profile))| {
            // The first one is the main one. The others need their folder to tell them apart.
            let name = match index {
                0 => "Claude Desktop".to_string(),
                _ => format!("Claude Desktop ({profile})"),
            };
            let mut found = Found::json("", &name, dir.join(DESKTOP_CONFIG), json!({}));
            found.id = format!("claude-desktop:{}", dir.display());
            found.next_step = "Quit Claude Desktop completely and open it again to finish.".into();
            found
        })
        .collect()
}

fn find_claude_code() -> Option<Found> {
    let native = dirs::home().map(|dir| dir.join(".local").join("bin").join("claude.exe"));
    let npm = dirs::roaming().map(|dir| dir.join("npm").join("claude.cmd"));
    let usual = [native, npm].into_iter().flatten().find(|path| path.is_file());
    let cli = which::which("claude").ok().or(usual)?;
    let next_step = "Start a new Claude Code session to finish.";
    Some(Found::new("claude-code", "Claude Code", Place::ClaudeCode { cli }, next_step))
}

/// Claude Code still uses the older file name when that file exists.
fn claude_code_file() -> Option<PathBuf> {
    let custom = dirs::app_home("CLAUDE_CONFIG_DIR", ".claude")?;
    let older = custom.join(".config.json");
    if older.is_file() {
        return Some(older);
    }
    let folder = if dirs::has_own_folder("CLAUDE_CONFIG_DIR") { custom } else { dirs::home()? };
    Some(folder.join(".claude.json"))
}

fn find_others() -> Vec<Found> {
    let mut found = Vec::new();
    let roaming_has = |name: &str| dirs::roaming().is_some_and(|dir| dir.join(name).is_dir());

    if let Some(dir) = dirs::app_home("CODEX_HOME", ".codex").filter(|dir| dir.is_dir()) {
        let place = Place::Toml { path: dir.join("config.toml") };
        let next_step = "Restart Codex to finish. The ChatGPT desktop app uses the same settings.";
        found.push(Found::new("codex", "Codex", place, next_step));
    }
    if let Some(dir) = dirs::home().map(|home| home.join(".gemini")) {
        let used = [dir.join("antigravity"), dir.join("config")].iter().any(|dir| dir.is_dir());
        if used || roaming_has("Antigravity") {
            let path = dir.join("config").join("mcp_config.json");
            found.push(Found::json("antigravity", "Antigravity", path, json!({})));
        }
    }
    if let Some(dir) = dirs::app_home("COPILOT_HOME", ".copilot") {
        if dir.is_dir() || roaming_has("Code") {
            let extra = json!({ "type": "stdio", "tools": ["*"] });
            let path = dir.join("mcp-config.json");
            found.push(Found::json("copilot", "VS Code (GitHub Copilot)", path, extra));
        }
    }
    if let Some(dir) = dirs::home().map(|home| home.join(".cursor")).filter(|dir| dir.is_dir()) {
        found.push(Found::json("cursor", "Cursor", dir.join("mcp.json"), json!({})));
    }
    found
}

fn find() -> Vec<Found> {
    let mut found = find_claude_desktop();
    found.extend(find_claude_code());
    found.extend(find_others());
    found
}

// Reading and writing settings

fn read(path: &Path) -> Result<Vec<u8>, String> {
    match fs::read(path) {
        Ok(bytes) => Ok(bytes),
        Err(err) if err.kind() == ErrorKind::NotFound => Ok(Vec::new()),
        Err(_) => Err(format!(
            "Its settings file cannot be opened right now. Close the app, then try again. ({})",
            path.display()
        )),
    }
}

fn damaged(path: &Path) -> String {
    format!(
        "Its settings file is damaged or has comments in it, so it was left alone. \
         Fix the file or use the manual setup below. ({})",
        path.display()
    )
}

fn read_json(path: &Path) -> Result<Map<String, Value>, String> {
    let bytes = read(path)?;
    if bytes.iter().all(u8::is_ascii_whitespace) {
        return Ok(Map::new());
    }
    match files::parse_json(&bytes) {
        Ok(Value::Object(map)) => Ok(map),
        _ => Err(damaged(path)),
    }
}

fn command_in(config: &Map<String, Value>) -> Result<Option<String>, String> {
    match config.get("mcpServers") {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Object(servers)) => Ok(servers.get(SERVER_NAME).map(|entry| {
            entry.get("command").and_then(Value::as_str).unwrap_or("").to_string()
        })),
        Some(_) => Err("Its list of MCP servers is not valid, so it was left alone.".into()),
    }
}

fn read_toml(path: &Path) -> Result<DocumentMut, String> {
    let bytes = read(path)?;
    let text = std::str::from_utf8(&bytes).map_err(|_| damaged(path))?;
    text.trim_start_matches('\u{feff}').parse().map_err(|_| damaged(path))
}

fn backup_path(path: &Path) -> PathBuf {
    path.with_file_name(format!("{}.bak-doc2md", folder_name(path)))
}

fn backup_and_write(path: &Path, text: &[u8]) -> Result<(), String> {
    let failed = |err| {
        format!(
            "Its settings could not be saved: {err}. Check that the file is not read-only. ({})",
            path.display()
        )
    };
    if path.is_file() {
        // Written as a new file, because a copy would also be hidden or read-only
        // when the original is, and then the next backup would fail.
        files::write_atomic(&backup_path(path), &read(path)?).map_err(failed)?;
    }
    files::write_atomic(path, text).map_err(failed)
}

fn write_json(path: &Path, config: Map<String, Value>) -> Result<(), String> {
    let text = serde_json::to_vec_pretty(&Value::Object(config)).map_err(|err| err.to_string())?;
    backup_and_write(path, &text)
}

fn add_to_json(path: &Path, server: &Server, extra: &Value) -> Result<(), String> {
    let mut config = read_json(path)?;
    command_in(&config)?;
    let servers = config.entry("mcpServers").or_insert(Value::Null);
    if servers.is_null() {
        *servers = json!({});
    }
    // Anything the user added to our entry, such as env, stays.
    let mut entry = match servers.get(SERVER_NAME) {
        Some(Value::Object(entry)) => entry.clone(),
        _ => extra.as_object().cloned().unwrap_or_default(),
    };
    entry.insert("command".into(), json!(server.command()));
    entry.insert("args".into(), json!(server.args()));
    servers[SERVER_NAME] = Value::Object(entry);
    write_json(path, config)
}

fn remove_from_json(path: &Path) -> Result<(), String> {
    let mut config = read_json(path)?;
    let servers = config.get_mut("mcpServers").and_then(Value::as_object_mut);
    // shift_remove keeps the other servers in the order the user had them.
    match servers.and_then(|servers| servers.shift_remove(SERVER_NAME)) {
        Some(_) => write_json(path, config),
        None => Ok(()),
    }
}

fn add_to_toml(path: &Path, server: &Server) -> Result<(), String> {
    let mut config = read_toml(path)?;
    let servers = config.entry("mcp_servers").or_insert_with(|| {
        let mut table = Table::new();
        // Avoids an empty [mcp_servers] line above our own.
        table.set_implicit(true);
        Item::Table(table)
    });
    let servers = servers.as_table_like_mut().ok_or_else(|| damaged(path))?;
    if servers.get(SERVER_NAME).and_then(Item::as_table_like).is_none() {
        servers.insert(SERVER_NAME, Item::Table(Table::new()));
    }
    let entry = servers.get_mut(SERVER_NAME).and_then(Item::as_table_like_mut);
    let entry = entry.ok_or_else(|| damaged(path))?;
    entry.insert("command", value(server.command()));
    entry.insert("args", value(Array::from_iter(server.args())));
    backup_and_write(path, config.to_string().as_bytes())
}

fn remove_from_toml(path: &Path) -> Result<(), String> {
    let mut config = read_toml(path)?;
    let servers = config.get_mut("mcp_servers").and_then(Item::as_table_like_mut);
    match servers.and_then(|servers| servers.remove(SERVER_NAME)) {
        Some(_) => backup_and_write(path, config.to_string().as_bytes()),
        None => Ok(()),
    }
}

fn run_claude(cli: &Path, args: &[&str]) -> Result<(), String> {
    let mut command = Command::new(cli);
    command
        .args(args)
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(home) = dirs::test_home() {
        command.env("CLAUDE_CONFIG_DIR", home.join(".claude"));
    }
    let failed = |err| format!("Could not run Claude Code: {err}");
    let mut child = command.spawn().map_err(failed)?;
    let deadline = Instant::now() + MAX_COMMAND_TIME;
    while child.try_wait().map_err(failed)?.is_none() {
        if Instant::now() > deadline {
            let _ = child.kill();
            return Err("Claude Code did not answer. Try again in a moment.".into());
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    let output = child.wait_with_output().map_err(failed)?;
    if output.status.success() {
        return Ok(());
    }
    let details = [&output.stderr, &output.stdout]
        .map(|bytes| String::from_utf8_lossy(bytes).trim().to_string())
        .into_iter()
        .find(|text| !text.is_empty())
        .unwrap_or_else(|| "it gave no reason".into());
    Err(format!("Claude Code reported a problem: {details}"))
}

// What the window and the installer use

pub fn list(server: &Server) -> Vec<AiApp> {
    find().iter().map(|found| found.describe(server)).collect()
}

fn find_by_id(id: &str) -> Result<Found, String> {
    let found = find().into_iter().find(|found| found.id == id);
    found.ok_or_else(|| "That app is no longer on this computer.".into())
}

pub fn connect(id: &str, server: &Server) -> Result<(), String> {
    find_by_id(id)?.connect(server)
}

pub fn disconnect(id: &str) -> Result<(), String> {
    find_by_id(id)?.disconnect()
}

/// Remembers what was connected, for a new version that is installed right after.
fn reconnect_file() -> Option<PathBuf> {
    dirs::settings_file().map(|path| path.with_file_name("reconnect.json"))
}

/// Used by the uninstaller. Carries on past problems, since nobody is there to see them.
pub fn disconnect_all(forget: bool) {
    let mut done = Vec::new();
    for found in find() {
        if matches!(found.current_command(), Ok(Some(_))) && found.disconnect().is_ok() {
            done.push(found.id.clone());
        }
        // Backups are full copies of the app's settings, so do not leave them behind.
        if let Place::Json { path, .. } | Place::Toml { path } = &found.place {
            let _ = fs::remove_file(backup_path(path));
        }
    }
    if forget {
        for path in [reconnect_file(), dirs::settings_file()].into_iter().flatten() {
            let _ = fs::remove_file(path);
        }
    } else if let (Some(path), false) = (reconnect_file(), done.is_empty()) {
        let _ = files::write_atomic(&path, json!(done).to_string().as_bytes());
    }
}

/// Used by the installer. The old version may just have been removed to make room.
pub fn reconnect(server: &Server) {
    let Some(path) = reconnect_file() else { return };
    let changed = fs::metadata(&path).and_then(|info| info.modified());
    let age = changed.ok().and_then(|time| SystemTime::now().duration_since(time).ok());
    let ids: Vec<String> = fs::read(&path)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default();
    let _ = fs::remove_file(&path);
    if age.is_some_and(|age| age < Duration::from_secs(3600)) {
        let mut found: HashMap<_, _> = find().into_iter().map(|app| (app.id.clone(), app)).collect();
        for app in ids.iter().filter_map(|id| found.remove(id)) {
            let _ = app.connect(server);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn server() -> Server {
        Server {
            helper: "C:\\Apps\\Doc2MD\\helper\\doc2md-helper.exe".into(),
            settings: "C:\\Users\\me\\.doc2md\\settings.json".into(),
        }
    }

    fn app(path: &Path) -> Found {
        if path.extension().is_some_and(|ext| ext == "toml") {
            return Found::new("t", "T", Place::Toml { path: path.into() }, "");
        }
        Found::json("j", "J", path.into(), json!({ "type": "stdio" }))
    }

    fn status(path: &Path) -> Status {
        app(path).describe(&server()).status
    }

    #[test]
    fn keeps_everything_else_in_json() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.json");
        let before = r#"{"zeta": 1, "mcpServers": {"other": {"command": "x"}}, "alpha": {"n": 0.1}}"#;
        fs::write(&path, before).unwrap();

        app(&path).connect(&server()).unwrap();
        assert_eq!(status(&path), Status::Connected);
        assert_eq!(read_json(&path).unwrap()["mcpServers"][SERVER_NAME]["type"], "stdio");
        assert_eq!(fs::read_to_string(backup_path(&path)).unwrap(), before);

        app(&path).disconnect().unwrap();
        let after = Value::Object(read_json(&path).unwrap());
        // Compared as text, because the order of the keys matters here too.
        let expected: Value = serde_json::from_str(before).unwrap();
        assert_eq!(after.to_string(), expected.to_string());
    }

    #[test]
    fn keeps_everything_else_in_toml() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.toml");
        let before = "# my notes\nmodel = \"x\"\n\n[mcp_servers.other]\ncommand = \"npx\" # keep\n";
        fs::write(&path, before).unwrap();
        app(&path).connect(&server()).unwrap();
        assert_eq!(status(&path), Status::Connected);
        assert!(fs::read_to_string(&path).unwrap().starts_with(before));
        app(&path).disconnect().unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), before);

        fs::write(&path, "oops = = 1").unwrap();
        assert_eq!(status(&path), Status::Unreadable);
        assert!(app(&path).connect(&server()).is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), "oops = = 1");
    }

    #[test]
    fn starts_from_missing_empty_and_null_settings() {
        let dir = tempfile::tempdir().unwrap();
        for name in ["config.json", "config.toml"] {
            let path = dir.path().join(name);
            app(&path).connect(&server()).unwrap();
            assert_eq!(status(&path), Status::Connected);
        }
        let path = dir.path().join("other.json");
        for start in ["", "  \r\n", "\u{feff}{\"a\": 1}", r#"{"mcpServers": null}"#] {
            fs::write(&path, start).unwrap();
            app(&path).connect(&server()).unwrap();
            assert_eq!(status(&path), Status::Connected);
        }
    }

    #[test]
    fn never_overwrites_settings_it_cannot_read() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.json");
        for broken in ["{oops", "[]", "{} // note", r#"{"mcpServers": []}"#] {
            fs::write(&path, broken).unwrap();
            assert_eq!(status(&path), Status::Unreadable);
            assert!(app(&path).connect(&server()).is_err());
            assert_eq!(fs::read_to_string(&path).unwrap(), broken);
        }
    }

    #[test]
    fn updates_an_old_entry_and_keeps_what_the_user_added() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.json");
        let old = json!({ "mcpServers": { SERVER_NAME: { "command": "D:\\old.exe", "env": { "A": "1" } } } });
        fs::write(&path, old.to_string()).unwrap();
        assert_eq!(status(&path), Status::Outdated);
        app(&path).connect(&server()).unwrap();
        assert_eq!(status(&path), Status::Connected);
        assert_eq!(read_json(&path).unwrap()["mcpServers"][SERVER_NAME]["env"]["A"], "1");
    }

    #[test]
    fn a_hidden_file_can_be_changed_twice() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.json");
        fs::write(&path, "{}").unwrap();
        Command::new("attrib").arg("+h").arg(&path).status().unwrap();
        app(&path).connect(&server()).unwrap();
        app(&path).disconnect().unwrap();
        assert_eq!(status(&path), Status::NotConnected);
    }

    #[test]
    fn prefers_the_newest_claude_location_and_the_main_profile() {
        let root = tempfile::tempdir().unwrap();
        let (local, roaming) = (root.path().join("Local"), root.path().join("Roaming"));
        let add = |dir: PathBuf| {
            fs::create_dir_all(&dir).unwrap();
            fs::write(dir.join("config.json"), "{}").unwrap();
        };
        let find = || -> Vec<String> {
            let found = desktop_folders(Some(&local), Some(&roaming));
            found.into_iter().map(|(_, name)| name).collect()
        };
        assert!(find().is_empty());
        add(roaming.join("Claude"));
        assert_eq!(find(), ["Claude"]);
        add(local.join("Packages\\Claude_abc\\LocalCache\\Roaming\\Claude"));
        assert_eq!(find(), ["Claude_abc"]);
        add(local.join("Claude-Data\\claude-account2"));
        add(local.join("Claude-Data\\claude_abc"));
        assert_eq!(find(), ["claude_abc", "claude-account2"]);
    }
}
