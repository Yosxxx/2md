//! Finds documents on this computer, so people can say "my latest invoice".

use std::collections::{HashMap, VecDeque};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use crate::access::{display, is_private};
use crate::convert::extension;

/// Pictures are left out, because most of them are photos. They work when they are picked directly.
pub const DOCUMENTS: [&str; 30] = [
    "pdf", "docx", "docm", "doc", "rtf", "odt", "xlsx", "xlsm", "xlsb", "xls", "ods", "pptx", "pptm", "ppsx", "ppt", "odp", "msg",
    "epub", "html", "htm", "csv", "tsv", "json", "xml", "txt", "md", "ipynb", "zip", "tif", "tiff",
];
const MAX_RESULTS: usize = 50;
const MAX_TIME: Duration = Duration::from_secs(10);

pub struct TooSlow;

/// Every document in a folder and its subfolders, with links and private places left out.
pub fn walk(top: &Path, deadline: Instant, mut found: impl FnMut(PathBuf, &fs::DirEntry), mut closed: impl FnMut(&Path)) -> Result<(), TooSlow> {
    let mut folders = VecDeque::from([top.to_path_buf()]);
    while let Some(folder) = folders.pop_front() {
        let Ok(entries) = fs::read_dir(&folder) else {
            closed(&folder);
            continue;
        };
        for entry in entries.flatten() {
            if Instant::now() > deadline {
                return Err(TooSlow);
            }
            let name = entry.file_name();
            let name = name.to_string_lossy();
            // Links and junctions could lead to a private place, or in a circle.
            let Ok(kind) = entry.file_type() else { continue };
            if kind.is_symlink() {
                continue;
            }
            if kind.is_dir() {
                if !is_private(&name) {
                    folders.push_back(entry.path());
                }
            // Office keeps "~$" lock files next to documents that are open.
            } else if !name.starts_with(['.']) && !name.starts_with("~$") && DOCUMENTS.contains(&extension(Path::new(&*name)).as_str()) {
                found(entry.path(), &entry);
            }
        }
    }
    Ok(())
}

/// `*` stands for any text and `?` for one letter.
fn fits(name: &[char], pattern: &[char]) -> bool {
    let (mut at, mut star, mut from) = (0, None, 0);
    let mut place = 0;
    while place < name.len() {
        match pattern.get(at) {
            Some('*') => {
                star = Some(at);
                from = place;
                at += 1;
            }
            Some(letter) if *letter == '?' || *letter == name[place] => {
                at += 1;
                place += 1;
            }
            _ => match star {
                Some(last) => {
                    at = last + 1;
                    from += 1;
                    place = from;
                }
                None => return false,
            },
        }
    }
    pattern[at..].iter().all(|letter| *letter == '*')
}

fn matches(name: &str, words: &[String]) -> bool {
    let name = name.to_lowercase();
    words.iter().all(|word| {
        if word.contains(['*', '?']) {
            fits(&name.chars().collect::<Vec<_>>(), &word.chars().collect::<Vec<_>>())
        } else {
            name.contains(word)
        }
    })
}

/// A moment as local date and time.
fn local_time(time: SystemTime) -> Option<String> {
    use windows_sys::Win32::Foundation::{FILETIME, SYSTEMTIME};
    use windows_sys::Win32::System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime};
    let since_1601 = Duration::from_secs(11_644_473_600);
    let ticks = match time.duration_since(SystemTime::UNIX_EPOCH) {
        Ok(after) => (after + since_1601).as_nanos() / 100,
        Err(before) => since_1601.checked_sub(before.duration())?.as_nanos() / 100,
    };
    let ticks = u64::try_from(ticks).ok()?;
    let file_time = FILETIME { dwLowDateTime: ticks as u32, dwHighDateTime: (ticks >> 32) as u32 };
    // SAFETY: all pointers are to values that live here.
    let local = unsafe {
        let (mut world, mut local): (SYSTEMTIME, SYSTEMTIME) = std::mem::zeroed();
        if FileTimeToSystemTime(&file_time, &mut world) == 0 || SystemTimeToTzSpecificLocalTime(std::ptr::null(), &world, &mut local) == 0 {
            return None;
        }
        local
    };
    Some(format!("{:04}-{:02}-{:02} {:02}:{:02}", local.wYear, local.wMonth, local.wDay, local.wHour, local.wMinute))
}

/// List matching documents, newest first. Every word must be in the file name.
pub fn find_files(folders: &[PathBuf], name: &str) -> String {
    find_within(folders, name, MAX_TIME)
}

pub fn find_within(folders: &[PathBuf], name: &str, time: Duration) -> String {
    let words: Vec<String> = name.to_lowercase().split_whitespace().map(str::to_string).collect();
    let deadline = Instant::now() + time;
    let mut found: HashMap<String, (SystemTime, u64, String)> = HashMap::new();
    let (mut closed, mut notes) = (Vec::new(), Vec::new());
    for folder in folders {
        let add = |path: PathBuf, entry: &fs::DirEntry| {
            if matches(&entry.file_name().to_string_lossy(), &words) {
                if let Ok(info) = entry.metadata() {
                    let shown = display(&path);
                    let changed = info.modified().unwrap_or(SystemTime::UNIX_EPOCH);
                    // The key removes repeats when one folder is inside another.
                    found.insert(shown.to_lowercase(), (changed, info.len(), shown));
                }
            }
        };
        if walk(folder, deadline, add, |folder| closed.push(display(folder))).is_err() {
            notes.push("[The search was stopped because it took too long, so some files may be missing.]".to_string());
            break;
        }
    }
    if !closed.is_empty() {
        let more = if closed.len() > 5 { format!(" and {} more", closed.len() - 5) } else { String::new() };
        let shown = closed[..closed.len().min(5)].join("; ");
        notes.push(format!("[These folders could not be opened: {shown}{more}. They may be moved, unplugged or private.]"));
    }
    let mut files: Vec<_> = found.into_values().collect();
    files.sort_by(|one, other| other.0.cmp(&one.0).then_with(|| one.2.cmp(&other.2)));
    let mut lines: Vec<String> = files.iter().take(MAX_RESULTS).map(|(changed, size, path)| {
        let date = local_time(*changed).unwrap_or_else(|| "on an unknown date".into());
        format!("{path} (changed {date}, {} KB)", (size / 1024).max(1))
    }).collect();
    if files.len() > MAX_RESULTS {
        notes.insert(0, format!("[{} documents match. These are the newest {MAX_RESULTS}.]", files.len()));
    }
    if files.is_empty() {
        let what = if words.is_empty() { "No documents were found.".to_string() } else { format!("No documents match \"{name}\".") };
        let places: Vec<String> = folders.iter().map(|folder| display(folder)).collect();
        lines.push(format!("{what} Searched in: {}", places.join("; ")));
    }
    lines.extend(notes);
    lines.join("\n")
}
