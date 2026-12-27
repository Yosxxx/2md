//! Decides which files AI apps may read: documents on the drives of this computer.
//!
//! Nothing has to be set up. Private places are refused: hidden folders, AppData, where browsers
//! keep passwords, and the folders of Windows and of programs.

use std::path::{Component, Path, PathBuf, Prefix};

use crate::convert::{Outcome, Problem};

/// Not documents of a person. They would also crowd out the real ones in a search.
const PRIVATE: [&str; 9] = [
    "appdata", "node_modules", "__pycache__", "windows", "program files", "program files (x86)", "programdata",
    "system volume information", "recovery",
];

/// A file or folder that AI apps never see.
pub fn is_private(name: &str) -> bool {
    name.starts_with(['.', '$']) || PRIVATE.contains(&name.to_lowercase().as_str())
}

/// Where to look for documents: the user folder first, then the other drives.
///
/// TWOMD_HOME replaces all of them, so tests stay inside their own folder.
pub fn places() -> Vec<PathBuf> {
    if let Some(home) = std::env::var_os("TWOMD_HOME").filter(|home| !home.is_empty()) {
        return vec![home.into()];
    }
    let home = std::env::var_os("USERPROFILE").map(PathBuf::from).filter(|home| home.is_absolute());
    let own_drive = home.as_deref().and_then(drive);
    let others = local_drives().into_iter().filter(|other| drive(other) != own_drive);
    home.clone().into_iter().chain(others).collect()
}

fn local_drives() -> Vec<PathBuf> {
    use windows_sys::Win32::Storage::FileSystem::{GetDriveTypeW, GetLogicalDrives};
    const REMOVABLE: u32 = 2;
    const FIXED: u32 = 3;
    // SAFETY: takes nothing and only returns a number.
    let drives = unsafe { GetLogicalDrives() };
    let roots = (0..26u8).filter(|number| drives & (1 << number) != 0).map(|number| format!("{}:\\", char::from(b'A' + number)));
    // Asking for the type does not contact a network drive. Reading from it would.
    let local = |root: &String| {
        let wide: Vec<u16> = root.encode_utf16().chain([0]).collect();
        // SAFETY: the text ends with a zero.
        matches!(unsafe { GetDriveTypeW(wide.as_ptr()) }, REMOVABLE | FIXED)
    };
    roots.filter(local).map(PathBuf::from).collect()
}

/// The letter of the drive. Nothing for other computers and devices.
fn drive(path: &Path) -> Option<char> {
    match path.components().next()? {
        Component::Prefix(prefix) => match prefix.kind() {
            Prefix::Disk(letter) | Prefix::VerbatimDisk(letter) => Some(char::from(letter).to_ascii_uppercase()),
            _ => None,
        },
        _ => None,
    }
}

/// The form people know, without the prefix for long paths.
pub fn display(path: &Path) -> String {
    let text = path.to_string_lossy();
    match text.strip_prefix(r"\\?\") {
        Some(rest) if rest.as_bytes().get(1..3) == Some(b":\\") => rest.to_string(),
        _ => text.into_owned(),
    }
}

/// Accept a normal path or a `file:` link. Nothing else, so no web requests.
pub fn parse_location(location: &str) -> Outcome<PathBuf> {
    let location = location.trim().trim_matches('"');
    if location.is_empty() {
        return Err("No file path was given.".into());
    }
    if location.contains('\0') || location.len() > 32_000 {
        return Err("That is not a valid file path.".into());
    }
    let lower = location.to_lowercase();
    let path = if let Some(rest) = lower.starts_with("file:").then(|| &location[5..]) {
        let (host, path) = match rest.strip_prefix("//") {
            Some(rest) => rest.split_at(rest.find('/').unwrap_or(rest.len())),
            None => ("", rest),
        };
        if !host.is_empty() && !host.eq_ignore_ascii_case("localhost") {
            return Err("Files on other computers cannot be opened by link.".into());
        }
        let path = path.split(['?', '#']).next().unwrap_or_default();
        let path = decode_link(path).ok_or("That is not a valid file path.")?;
        if path.contains('\0') {
            return Err("That is not a valid file path.".into());
        }
        // The slashes in front of the drive are part of the link.
        let start = path.trim_start_matches('/');
        PathBuf::from(if start.as_bytes().get(1) == Some(&b':') { start.replace('/', "\\") } else { path })
    } else if location.contains("://") || lower.starts_with("data:") {
        return Err("Only files on this computer can be opened, not web links.".into());
    } else {
        PathBuf::from(location)
    };
    if path.is_absolute() { Ok(path) } else { Err("Give the full path, for example C:\\Users\\me\\report.pdf".into()) }
}

fn decode_link(text: &str) -> Option<String> {
    let mut bytes = Vec::with_capacity(text.len());
    let mut rest = text.as_bytes();
    while let Some((byte, after)) = rest.split_first() {
        rest = after;
        match (byte, after) {
            (b'%', [high, low, after @ ..]) => {
                let digit = |byte: &u8| char::from(*byte).to_digit(16);
                bytes.push((digit(high)? * 16 + digit(low)?) as u8);
                rest = after;
            }
            _ => bytes.push(*byte),
        }
    }
    String::from_utf8(bytes).ok()
}

/// Follows links. The part that does not exist stays as it is.
fn real(path: &Path) -> PathBuf {
    let mut rest = Vec::new();
    for parent in path.ancestors() {
        if let Ok(found) = parent.canonicalize() {
            return rest.iter().rev().fold(PathBuf::from(display(&found)), |path, name| path.join(name));
        }
        rest.extend(parent.file_name());
    }
    path.to_path_buf()
}

fn same(one: &Component, other: &Component) -> bool {
    one.as_os_str().to_string_lossy().to_lowercase() == other.as_os_str().to_string_lossy().to_lowercase()
}

fn allowed(path: &Path, folders: &[PathBuf]) -> bool {
    folders.iter().any(|folder| {
        let mut parts = path.components();
        folder.components().all(|wanted| parts.next().is_some_and(|part| same(&part, &wanted)))
            // A colon opens a hidden part of a file or folder, and hides its real name.
            && parts.all(|part| {
                let name = part.as_os_str().to_string_lossy();
                matches!(part, Component::Normal(_)) && !is_private(&name) && !name.contains(':')
            })
    })
}

/// Return the real path if AI apps may read it.
pub fn check_allowed(path: &Path, folders: &[PathBuf]) -> Outcome<PathBuf> {
    // The same words for files that exist and files that do not.
    let denied = |path: &Path| -> Problem {
        format!(
            "{} cannot be read by AI apps. Only documents in the user folder and on other drives of this computer can. \
             Hidden folders, AppData and network drives are private. The user can copy the file to Documents.",
            display(path)
        )
        .into()
    };
    let path = std::path::absolute(path).map_err(|_| denied(path))?;
    // Looking up a network path such as \\server\share already contacts that server, so compare its
    // text first.
    let known = |folder: &PathBuf| drive(folder).is_some() && drive(folder) == drive(&path);
    if !folders.iter().any(known) {
        return Err(denied(&path));
    }
    let folders: Vec<PathBuf> = folders.iter().map(|folder| real(folder)).collect();
    // Follow links, so a shortcut cannot lead to a private place.
    let found = real(&path);
    if allowed(&found, &folders) { Ok(found) } else { Err(denied(&path)) }
}
