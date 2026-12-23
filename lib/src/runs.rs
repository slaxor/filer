// SPDX-License-Identifier: GPL-3.0-only
//! Which application opens a file: the `runs` file, one rule per line,
//! the first that matches wins.
//!
//! ```text
//! | comment
//! &aff  rsdraw   a filetype: logo,aff
//! .ly   rsscore  an extension: ode.ly
//! *     rstext   anything else
//! ```
//!
//! A file with neither a filetype nor an extension is Text (`&fff`).
//!
//! The application is a command natively and an application of the
//! desktop page in the browser: the same names.

use std::fmt;
use std::path::Path;

use wimp::filetype;

/// What a rule matches.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Pattern {
    Filetype(u16),
    Extension(String),
    Any,
}

/// The rules of a `runs` file.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Runs {
    rules: Vec<(Pattern, String)>,
}

/// A line of a `runs` file that makes no sense.
#[derive(Debug, PartialEq, Eq)]
pub struct RunsError {
    pub line: usize,
    pub message: String,
}

impl fmt::Display for RunsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "runs line {}: {}", self.line, self.message)
    }
}

impl std::error::Error for RunsError {}

impl Runs {
    /// The rules in `src`.
    pub fn parse(src: &str) -> Result<Runs, RunsError> {
        let mut rules = Vec::new();
        for (n, line) in src.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('|') {
                continue;
            }
            let error = |message: &str| RunsError {
                line: n + 1,
                message: message.into(),
            };
            let mut words = line.split_whitespace();
            let (Some(pattern), Some(app), None) = (words.next(), words.next(), words.next())
            else {
                return Err(error("want a pattern and an application"));
            };
            let pattern = parse_pattern(pattern).ok_or_else(|| error("not &xxx, .ext or *"))?;
            rules.push((pattern, app.to_owned()));
        }
        Ok(Runs { rules })
    }

    /// The application that opens the file at `path`, if any does.
    pub fn app_for(&self, path: &Path) -> Option<&str> {
        let typed = filetype::of(path);
        let extension = path.extension().map(|e| e.to_string_lossy().to_lowercase());
        let filetype = typed.or_else(|| extension.is_none().then_some(filetype::TEXT));
        self.rules
            .iter()
            .find(|(pattern, _)| match pattern {
                Pattern::Filetype(t) => filetype == Some(*t),
                Pattern::Extension(e) => typed.is_none() && extension.as_deref() == Some(e),
                Pattern::Any => true,
            })
            .map(|(_, app)| app.as_str())
    }
}

fn parse_pattern(word: &str) -> Option<Pattern> {
    if word == "*" {
        return Some(Pattern::Any);
    }
    if let Some(hex) = word.strip_prefix('&') {
        let ok = hex.len() == 3 && hex.bytes().all(|b| b.is_ascii_hexdigit());
        return ok
            .then(|| u16::from_str_radix(hex, 16).ok())
            .flatten()
            .map(Pattern::Filetype);
    }
    let extension = word.strip_prefix('.')?;
    (!extension.is_empty()).then(|| Pattern::Extension(extension.to_lowercase()))
}

#[cfg(test)]
mod tests {
    use super::*;

    const RUNS: &str = "\
| test rules
&aff rsdraw
.ly  rsscore
&FFF rstext
";

    #[test]
    fn the_first_matching_rule_names_the_application() {
        let runs = Runs::parse(RUNS).expect("valid");
        let with_any = Runs::parse(&format!("{RUNS}* rstext\n")).expect("valid");
        let cases = [
            ("logo,aff", Some("rsdraw"), Some("rsdraw")),
            ("ode.ly", Some("rsscore"), Some("rsscore")),
            ("ODE.LY", Some("rsscore"), Some("rsscore")),
            ("notes,fff", Some("rstext"), Some("rstext")),
            ("score.ly,aff", Some("rsdraw"), Some("rsdraw")),
            ("readme", Some("rstext"), Some("rstext")),
            ("mounts", Some("rstext"), Some("rstext")),
            ("picture.png", None, Some("rstext")),
        ];
        for (name, want, want_any) in cases {
            assert_eq!(runs.app_for(Path::new(name)), want, "{name}");
            assert_eq!(with_any.app_for(Path::new(name)), want_any, "{name} with *");
        }
    }

    #[test]
    fn nonsense_names_its_line() {
        let cases = [
            ("&aff\n", 1),
            ("* rstext\n&xyz rsdraw\n", 2),
            ("\n\nnotes rstext\n", 3),
            (".ly rsscore extra\n", 1),
            (". rstext\n", 1),
        ];
        for (src, line) in cases {
            assert_eq!(Runs::parse(src).map_err(|e| e.line), Err(line), "{src:?}");
        }
    }
}
