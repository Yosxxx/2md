//! What is new, from CHANGELOG.md.

pub struct Release {
    pub version: String,
    pub groups: Vec<Group>,
}

pub struct Group {
    pub title: String,
    pub changes: Vec<String>,
}

/// Reads three kinds of lines: `## version`, `### New` and `- change`.
fn parse(text: &str) -> Vec<Release> {
    let mut releases: Vec<Release> = Vec::new();
    for line in text.lines() {
        if let Some(title) = line.strip_prefix("### ") {
            if let Some(release) = releases.last_mut() {
                release.groups.push(Group { title: title.into(), changes: Vec::new() });
            }
        } else if let Some(version) = line.strip_prefix("## ") {
            releases.push(Release { version: version.into(), groups: Vec::new() });
        } else if let Some(change) = line.strip_prefix("- ") {
            if let Some(group) = releases.last_mut().and_then(|release| release.groups.last_mut()) {
                group.changes.push(change.into());
            }
        }
    }
    releases
}

pub fn releases() -> Vec<Release> {
    parse(include_str!("../../CHANGELOG.md"))
}

#[cfg(test)]
mod tests {
    #[test]
    fn has_this_version_on_top() {
        let releases = super::releases();
        assert_eq!(releases[0].version, env!("CARGO_PKG_VERSION"));
        assert!(releases.iter().all(|release| release.groups.iter().all(|group| !group.changes.is_empty())));
    }
}
