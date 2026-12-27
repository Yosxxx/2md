//! Converts many files in one go, for the app window.
//!
//! The app sends one line with a JSON list of files and folders, then keeps stdin open.
//! Every reply is one line of JSON:
//!
//!     {"files": [...]}               all files found, in order; "index" below points into it
//!     {"index": 0}                   started
//!     {"index": 0, "percent": 40}    how far it is, for scans only
//!     {"index": 0, "text": "..."}    done
//!     {"index": 0, "error": "..."}   failed, with the reason
//!     {"problem": "..."}             nothing could be converted at all

use std::collections::HashSet;
use std::io::{BufRead, Write};
use std::os::windows::io::AsRawHandle;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::access::display;
use crate::convert::{Outcome, convert_file};
use crate::search::walk;

const MAX_FILES: usize = 1000;
const MAX_TIME: Duration = Duration::from_secs(20);

/// Looks at the pipe once a second. Waiting in a read would be simpler, but on Windows a waiting read
/// blocks other threads from loading libraries.
fn stop_when_the_app_is_gone() {
    use windows_sys::Win32::System::Pipes::PeekNamedPipe;
    std::thread::spawn(|| {
        let pipe = std::io::stdin().as_raw_handle();
        // SAFETY: stdin stays open as long as the program runs, and nothing is written.
        while unsafe { PeekNamedPipe(pipe, std::ptr::null_mut(), 0, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut()) } != 0 {
            std::thread::sleep(Duration::from_secs(1));
        }
        std::process::exit(1);
    });
}

/// Replace each folder with the documents inside it, and drop repeats.
pub fn expand(paths: &[String]) -> Outcome<Vec<String>> {
    let deadline = Instant::now() + MAX_TIME;
    let (mut files, mut seen) = (Vec::new(), HashSet::new());
    for path in paths {
        let mut inside: Vec<PathBuf> = Vec::new();
        if Path::new(path).is_dir() {
            walk(Path::new(path), deadline, |file, _| inside.push(file), |_| ())
                .map_err(|_| "That folder is too large to search. Choose a smaller one.")?;
            inside.sort();
        } else {
            inside.push(path.into());
        }
        for file in inside.iter().map(|file| display(file)) {
            if seen.insert(file.to_lowercase()) {
                files.push(file);
            }
        }
    }
    match files.len() {
        0 => Err("There are no documents in that folder.".into()),
        count if count > MAX_FILES => Err(format!("That is {count} files. Convert up to {MAX_FILES} at a time.").into()),
        _ => Ok(files),
    }
}

pub fn run(output: impl Write + Send) -> i32 {
    let output = Mutex::new(output);
    let send = |message: Value| {
        if let Ok(mut output) = output.lock() {
            // Without the app there is nobody to tell about a problem.
            let _ = writeln!(output, "{message}").and_then(|()| output.flush());
        }
    };
    let mut line = String::new();
    let paths: Vec<String> = match std::io::stdin().lock().read_line(&mut line).ok().and_then(|_| serde_json::from_str(&line).ok()) {
        Some(paths) => paths,
        None => return 2,
    };
    stop_when_the_app_is_gone();
    let files = match expand(&paths) {
        Ok(files) => files,
        Err(problem) => {
            send(json!({ "problem": problem.0 }));
            return 2;
        }
    };
    send(json!({ "files": files }));
    for (index, file) in files.iter().enumerate() {
        send(json!({ "index": index }));
        let result = convert_file(Path::new(file), &|percent| send(json!({ "index": index, "percent": percent })));
        send(match result {
            Ok(text) => json!({ "index": index, "text": text }),
            Err(problem) => json!({ "index": index, "error": problem.0 }),
        });
    }
    0
}
