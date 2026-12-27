//! Runs the converter: `2md-helper.exe batch`. See helper/src/batch.rs for what it says.

use std::io::{BufRead, BufReader, Write};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::Duration;

use serde::Deserialize;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// A file that says nothing for this long is skipped.
const MAX_PER_FILE: Duration = Duration::from_secs(600);

/// What the helper reports, with positions in the list of files.
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    Found(Vec<String>),
    Started(usize),
    /// How far the file is, in percent.
    Reading(usize, u8),
    Done(usize, String),
    Failed(usize, String),
}

#[derive(Deserialize)]
struct Line {
    files: Option<Vec<String>>,
    index: Option<usize>,
    percent: Option<u8>,
    text: Option<String>,
    error: Option<String>,
    problem: Option<String>,
}

/// The helper is installed in a folder next to this program.
pub fn path() -> Result<PathBuf, String> {
    let program = std::env::current_exe().map_err(|err| err.to_string())?;
    let folder = dunce::simplified(program.parent().unwrap_or(&program));
    let helper = folder.join("helper").join("2md-helper.exe");
    if helper.is_file() {
        Ok(helper)
    } else {
        Err("The converter is missing. Install the app again to repair it.".into())
    }
}

/// Stops a conversion that runs on another thread.
#[derive(Default)]
pub struct Cancel {
    stopped: AtomicBool,
    child: Mutex<Option<Child>>,
}

impl Cancel {
    pub fn stop(&self) {
        self.stopped.store(true, Ordering::SeqCst);
        self.kill();
    }

    fn kill(&self) {
        if let Some(mut child) = self.child.lock().unwrap().take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

/// Convert files and folders. Returns false when it was stopped. Takes as long as the files need.
pub fn convert(exe: &Path, paths: Vec<String>, cancel: &Cancel, mut report: impl FnMut(Event)) -> Result<bool, String> {
    let mut remaining = paths;
    let mut files: Option<Vec<String>> = None;
    // Position in `files` where the running helper began.
    let mut base = 0;

    // Usually runs once. If a file crashes the helper, carry on with the next file.
    loop {
        let mut child = Command::new(exe)
            .arg("batch")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(|err| format!("Could not start the converter: {err}"))?;
        // Kept open until the end: the helper stops by itself when this closes.
        let mut stdin = child.stdin.take().ok_or("The converter has no input.")?;
        let stdout = child.stdout.take().ok_or("The converter has no output.")?;
        *cancel.child.lock().unwrap() = Some(child);
        if cancel.stopped.load(Ordering::SeqCst) {
            cancel.kill();
            return Ok(false);
        }
        let mut request = serde_json::to_vec(&remaining).map_err(|err| err.to_string())?;
        request.push(b'\n');
        // A write error means the helper is gone, which reading reports below.
        let _ = stdin.write_all(&request).and_then(|()| stdin.flush());

        let (sender, lines) = mpsc::channel();
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                if sender.send(line).is_err() {
                    break;
                }
            }
        });
        let mut running = None;
        let mut finished = base;
        let mut reason = "The converter stopped unexpectedly. The file may be damaged.";
        loop {
            let line = match lines.recv_timeout(MAX_PER_FILE) {
                Ok(line) => line,
                Err(RecvTimeoutError::Disconnected) => break,
                Err(RecvTimeoutError::Timeout) => {
                    reason = "This file took too long, so it was skipped.";
                    break;
                }
            };
            let Ok(line) = serde_json::from_str::<Line>(&line) else { continue };
            if let Some(problem) = line.problem {
                cancel.kill();
                return Err(problem);
            }
            if let Some(found) = line.files {
                if files.is_none() {
                    report(Event::Found(found.clone()));
                    files = Some(found);
                }
                continue;
            }
            let Some(index) = line.index.map(|index| base + index) else { continue };
            if let Some(percent) = line.percent {
                report(Event::Reading(index, percent));
                continue;
            }
            match (line.text, line.error) {
                (Some(text), _) => report(Event::Done(index, text)),
                (_, Some(error)) => report(Event::Failed(index, error)),
                _ => {
                    running = Some(index);
                    report(Event::Started(index));
                    continue;
                }
            }
            running = None;
            finished = index + 1;
        }
        drop(stdin);
        cancel.kill();
        if cancel.stopped.load(Ordering::SeqCst) {
            return Ok(false);
        }
        let Some(files) = &files else {
            return Err("The converter could not start. Install the app again to repair it.".into());
        };
        if finished >= files.len() {
            return Ok(true);
        }
        // Without a running file, trying again would fail the same way forever.
        let failed = running.unwrap_or(finished);
        report(Event::Failed(failed, reason.into()));
        base = failed + 1;
        if base >= files.len() {
            return Ok(true);
        }
        remaining = files[base..].to_vec();
    }
}
