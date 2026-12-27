//! Emails that were saved from Outlook (.msg).

use std::io::{Cursor, Read};

use cfb::CompoundFile;

use crate::convert::{DAMAGED, Outcome};
use crate::{html, text};

struct Message(CompoundFile<Cursor<Vec<u8>>>);

impl Message {
    fn bytes(&mut self, name: &str) -> Option<Vec<u8>> {
        let mut bytes = Vec::new();
        self.0.open_stream(name).ok()?.read_to_end(&mut bytes).ok()?;
        Some(bytes)
    }

    /// One text property. 001F is Unicode, 001E is the older kind.
    fn text(&mut self, tag: &str, folder: &str) -> Option<String> {
        let unicode = self.bytes(&format!("{folder}/__substg1.0_{tag}001F")).map(|bytes| {
            let units: Vec<u16> = bytes.chunks_exact(2).map(|pair| u16::from_le_bytes([pair[0], pair[1]])).collect();
            String::from_utf16_lossy(&units)
        });
        let text = unicode.or_else(|| {
            Some(text::decode(&self.bytes(&format!("{folder}/__substg1.0_{tag}001E"))?))
        })?;
        let text = text.trim_matches(['\0', ' ']).to_string();
        (!text.is_empty()).then_some(text)
    }

    /// When it was sent, or else when it arrived.
    fn date(&mut self) -> Option<String> {
        let data = self.bytes("/__properties_version1.0")?;
        let ticks = data.get(32..)?.chunks_exact(16).find_map(|entry| {
            let tag = u32::from_le_bytes(entry[..4].try_into().ok()?);
            let value = u64::from_le_bytes(entry[8..].try_into().ok()?);
            (matches!(tag, 0x0039_0040 | 0x0E06_0040) && value > 0).then_some(value)
        })?;
        let minutes = ticks / 600_000_000;
        let (days, minute) = ((minutes / 1440) as i64, minutes % 1440);
        let (year, month, day) = calendar(days.checked_sub(134_774)?)?;
        Some(format!("{year:04}-{month:02}-{day:02} {:02}:{:02} UTC", minute / 60, minute % 60))
    }
}

/// Days since 1970 as a date (Howard Hinnant's algorithm).
fn calendar(days: i64) -> Option<(i64, i64, i64)> {
    let days = days + 719_468;
    let era = days.div_euclid(146_097);
    let day = days.rem_euclid(146_097);
    let year = (day - day / 1460 + day / 36_524 - day / 146_096) / 365;
    let rest = day - (365 * year + year / 4 - year / 100);
    let month = (5 * rest + 2) / 153;
    let year = year + era * 400 + i64::from(month >= 10);
    (year <= 9999).then_some((year, if month < 10 { month + 3 } else { month - 9 }, rest - (153 * month + 2) / 5 + 1))
}

pub fn convert(data: &[u8]) -> Outcome {
    let mut message = Message(CompoundFile::open(Cursor::new(data.to_vec())).map_err(|_| DAMAGED)?);
    let mut folders: Vec<String> = message.0.read_root_storage().map(|entry| entry.path().to_string_lossy().replace('\\', "/")).collect();
    folders.retain(|path| path.starts_with("/__attach_version1.0_"));
    folders.sort();
    let attachments: Vec<String> = folders.iter().filter_map(|folder| message.text("3707", folder).or_else(|| message.text("3704", folder))).collect();

    let subject = message.text("0037", "");
    let from = match (message.text("0C1A", ""), message.text("5D01", "").or_else(|| message.text("0C1F", ""))) {
        (Some(name), Some(address)) if address.contains('@') && name != address => Some(format!("{name} <{address}>")),
        (name, address) => name.or(address),
    };
    let details = [
        ("From", from),
        ("To", message.text("0E04", "")),
        ("CC", message.text("0E03", "")),
        ("Date", message.date()),
        ("Subject", subject),
        ("Attachments", (!attachments.is_empty()).then(|| attachments.join(", "))),
    ];
    let mut out = String::from("# Email Message\n\n");
    for (name, value) in details.iter().filter_map(|(name, value)| Some((name, value.as_ref()?))) {
        out.push_str(&format!("**{name}:** {}  \n", value.split_whitespace().collect::<Vec<_>>().join(" ").replace('<', "\\<")));
    }
    let body = message.text("1000", "").or_else(|| {
        let page = message.text("1013", "").or_else(|| Some(text::decode_html(&message.bytes("/__substg1.0_10130102")?)))?;
        html::page(&page).ok().filter(|text| !text.trim().is_empty())
    });
    if body.is_none() && details.iter().all(|(_, value)| value.is_none()) {
        return Err(DAMAGED.into());
    }
    out.push_str("\n## Content\n\n");
    out.push_str(&body.unwrap_or_else(|| "[The text of this email is saved in a format that cannot be read yet.]".into()));
    Ok(out)
}
