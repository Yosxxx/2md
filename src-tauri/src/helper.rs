//! Runs the bundled MarkItDown helper.

use std::path::{Path, PathBuf};
use std::process::Stdio;

use tauri::{AppHandle, Manager};
use tokio::process::Command;
use tokio::sync::Notify;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Default)]
pub struct Cancel(pub Notify);

pub fn path(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app.path().resource_dir().map_err(|err| err.to_string())?;
    let exe = dunce::simplified(&dir).join("helper").join("doc2md-helper.exe");
    if exe.is_file() {
        Ok(exe)
    } else {
        Err("The converter is missing. Install the app again to repair it.".into())
    }
}

/// `None` means the user cancelled.
pub async fn convert(exe: &Path, file: &str, cancel: &Cancel) -> Result<Option<String>, String> {
    let child = Command::new(exe)
        .arg("convert")
        .arg(file)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .creation_flags(CREATE_NO_WINDOW)
        .kill_on_drop(true)
        .spawn()
        .map_err(|err| format!("Could not start the converter: {err}"))?;

    let output = tokio::select! {
        output = child.wait_with_output() => output,
        _ = cancel.0.notified() => return Ok(None),
    }
    .map_err(|err| format!("The converter stopped: {err}"))?;

    match output.status.code() {
        Some(0) => Ok(Some(String::from_utf8_lossy(&output.stdout).into_owned())),
        // The helper uses 2 for problems it explains in plain words.
        Some(2) => Err(String::from_utf8_lossy(&output.stderr).trim().to_string()),
        _ => Err("The converter stopped unexpectedly. The file may be damaged.".into()),
    }
}
