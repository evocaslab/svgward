//! `svgward.toml`: which profile a repo's files have, chosen by path glob.
//!
//! ```toml
//! [[rules]]
//! paths = ["docs/diagrams/**/*.svg"]
//! profile = "diagram"
//! served_as_image = true
//! ```
//!
//! The first entry with a matching glob wins. `*` and `?` stay inside one path part, `**` crosses parts.

use serde::Deserialize;

use crate::profile::{Options, Profile};

/// The file `check` reads from the directory it runs in.
pub const FILE_NAME: &str = "svgward.toml";

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Document {
    #[serde(default)]
    rules: Vec<Entry>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    paths: Vec<String>,
    profile: String,
    max_bytes: Option<usize>,
    #[serde(default)]
    served_as_image: bool,
    durations_ms: Option<Vec<f64>>,
}

/// One parsed entry.
#[derive(Debug, Clone)]
pub struct Rule {
    paths: Vec<String>,
    /// The class of the matching files.
    pub profile: Profile,
    /// What the entry changes about that class.
    pub options: Options,
}

/// The whole file.
#[derive(Debug, Clone, Default)]
pub struct Config {
    rules: Vec<Rule>,
}

impl Config {
    /// Parse the text of a `svgward.toml`.
    ///
    /// # Errors
    /// A message for bad TOML, an unknown key or an unknown profile name.
    pub fn parse(text: &str) -> Result<Self, String> {
        let document: Document = toml::from_str(text).map_err(|err| format!("{FILE_NAME}: {err}"))?;
        let rules = document
            .rules
            .into_iter()
            .map(|entry| {
                let profile = Profile::from_name(&entry.profile)
                    .ok_or_else(|| format!("{FILE_NAME}: unknown profile {:?}", entry.profile))?;
                let options = Options {
                    max_bytes: entry.max_bytes,
                    served_as_image: entry.served_as_image,
                    durations_ms: entry.durations_ms,
                };
                Ok(Rule { paths: entry.paths, profile, options })
            })
            .collect::<Result<_, String>>()?;
        Ok(Self { rules })
    }

    /// The first entry whose glob matches the path (relative, `/` separated).
    #[must_use]
    pub fn rule_for(&self, path: &str) -> Option<&Rule> {
        self.rule_for_sep(path, std::path::MAIN_SEPARATOR)
    }

    fn rule_for_sep(&self, path: &str, sep: char) -> Option<&Rule> {
        // Windows paths come with `\`; globs are written with `/`.
        let path = normalize(path, sep);
        self.rules.iter().find(|rule| rule.paths.iter().any(|glob| matches(glob, &path)))
    }
}

/// Normalise `sep` to `/` and drop `.` and repeated separators so `.\icons\a.svg` matches `icons/*.svg`.
fn normalize(path: &str, sep: char) -> String {
    let path = path.replace(sep, "/");
    let absolute = path.starts_with('/');
    let parts: Vec<&str> = path.split('/').filter(|p| !p.is_empty() && *p != ".").collect();
    let joined = parts.join("/");
    match (absolute, joined.is_empty()) {
        (true, _) => format!("/{joined}"),
        (false, true) if path.is_empty() => String::new(),
        (false, true) => ".".to_owned(),
        (false, false) => joined,
    }
}

/// Whether the glob covers the whole path.
fn matches(glob: &str, path: &str) -> bool {
    let glob: Vec<&str> = glob.split('/').collect();
    let path: Vec<&str> = path.split('/').collect();
    // `reached[j]`: the glob parts read so far cover the first `j` path parts.
    let mut reached = vec![false; path.len() + 1];
    reached[0] = true;
    for part in glob {
        let mut next = vec![false; path.len() + 1];
        if part == "**" {
            let mut any = false;
            for (j, slot) in next.iter_mut().enumerate() {
                any |= reached[j];
                *slot = any;
            }
        } else {
            for (j, name) in path.iter().enumerate() {
                next[j + 1] = reached[j] && part_matches(part, name);
            }
        }
        reached = next;
    }
    reached[path.len()]
}

/// `*` and `?` within one path part.
fn part_matches(pattern: &str, name: &str) -> bool {
    let name: Vec<char> = name.chars().collect();
    let mut reached = vec![false; name.len() + 1];
    reached[0] = true;
    for p in pattern.chars() {
        let mut next = vec![false; name.len() + 1];
        if p == '*' {
            let mut any = false;
            for (j, slot) in next.iter_mut().enumerate() {
                any |= reached[j];
                *slot = any;
            }
        } else {
            for (j, &c) in name.iter().enumerate() {
                next[j + 1] = reached[j] && (p == '?' || p == c);
            }
        }
        reached = next;
    }
    reached[name.len()]
}

#[cfg(test)]
mod tests {
    use super::{Config, matches};
    use crate::profile::Profile;

    #[test]
    fn globs_cover_whole_paths() {
        assert!(matches("*.svg", "a.svg"));
        assert!(!matches("*.svg", "d/a.svg"));
        assert!(matches("**/*.svg", "a.svg"));
        assert!(matches("**/*.svg", "d/e/a.svg"));
        assert!(matches("d/**", "d/e/a.svg"));
        assert!(!matches("d/**/x?.svg", "e/x1.svg"));
    }

    #[test]
    fn first_matching_entry_wins_and_typos_are_errors() {
        let config = Config::parse(
            "[[rules]]\npaths = [\"icons/*.svg\"]\nprofile = \"icon\"\n\
             [[rules]]\npaths = [\"**\"]\nprofile = \"illustration\"\nmax_bytes = 10\n",
        )
        .map(|c| (c.rule_for("icons/a.svg").map(|r| r.profile), c.rule_for("a.svg").and_then(|r| r.options.max_bytes)));
        assert_eq!(config, Ok((Some(Profile::Icon), Some(10))));
        assert!(Config::parse("[[rules]]\npaths = []\nprofile = \"lgoo\"\n").is_err());
        assert!(Config::parse("[[rules]]\npaths = []\nprofile = \"logo\"\nmax_byte = 1\n").is_err());
    }

    #[test]
    fn windows_relative_paths_with_dot_match_globs() {
        let config = Config::parse("[[rules]]\npaths = [\"icons/*.svg\"]\nprofile = \"icon\"\n").expect("config");
        for (path, sep, want) in [
            (r".\icons\a.svg", '\\', Some(Profile::Icon)),
            (r"icons\.\a.svg", '\\', Some(Profile::Icon)),
            ("./icons/a.svg", '/', Some(Profile::Icon)),
            ("/icons/a.svg", '/', None),
        ] {
            assert_eq!(config.rule_for_sep(path, sep).map(|r| r.profile), want, "{path}");
        }
    }
}
