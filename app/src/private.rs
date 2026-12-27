//! People share pictures of their screen, so the name of their user folder is never shown.

pub fn hide_user(text: &str) -> String {
    let lower = text.to_ascii_lowercase();
    let (mut out, mut last) = (String::with_capacity(text.len()), 0);
    for (place, _) in lower.match_indices("users") {
        let before = &lower.as_bytes()[..place];
        let slashes = before.iter().rev().take_while(|letter| matches!(letter, b'\\' | b'/')).count();
        let drive = before[..place - slashes].ends_with(b":");
        let after = place + 5;
        let same = lower.as_bytes()[after..].iter().take_while(|letter| matches!(letter, b'\\' | b'/')).count();
        if place < last || slashes == 0 || !drive || same == 0 {
            continue;
        }
        let start = after + same;
        let end = text[start..].find(['\\', '/', '"']).map_or(text.len(), |length| start + length);
        if end > start {
            out.push_str(&text[last..start]);
            out.push('…');
            last = end;
        }
    }
    out.push_str(&text[last..]);
    out
}

#[cfg(test)]
mod tests {
    use super::hide_user;

    #[test]
    fn hides_the_name_everywhere() {
        assert_eq!(hide_user(r"C:\Users\Anna Müller\a.pdf and c:/users/bob/x"), r"C:\Users\…\a.pdf and c:/users/…/x");
        assert_eq!(hide_user(r#""C:\\Users\\Anna\\a.exe""#), r#""C:\\Users\\…\\a.exe""#);
        assert_eq!(hide_user(r"C:\Users\Anna"), r"C:\Users\…");
        assert_eq!(hide_user(r"D:\Work\users guide.pdf"), r"D:\Work\users guide.pdf");
        assert_eq!(hide_user("é users"), "é users");
    }
}
