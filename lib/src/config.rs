// SPDX-License-Identifier: GPL-3.0-only
//! Everything windows share: the toolkit font, key bindings, menus, the
//! rules for opening files, and what the Filer asks of the world
//! outside: other applications, uploads.

use std::fmt;
use std::io;
use std::path::Path;

use wimp::font::Font;
use wimp::keymap::{Keymap, KeymapError};
use wimp::menus::{MenuSet, MenusError};

use crate::runs::{Runs, RunsError};

/// Bundled keys source, overridable by the user.
pub const DEFAULT_KEYS: &str = include_str!("../assets/keys");
/// Bundled menus source, overridable by the user.
pub const DEFAULT_MENUS: &str = include_str!("../assets/menus");
/// Bundled rules for opening files, overridable by the user.
pub const DEFAULT_RUNS: &str = include_str!("../assets/runs");

/// What happens outside the Filer's windows, given by the program: with
/// wimp's frontend there, without it in tests.
#[derive(Clone, Copy)]
pub struct Outside {
    /// Has an application open a file (`wimp::frontend::open_with`).
    pub open_with: fn(&str, &Path) -> io::Result<()>,
    /// Lets the user upload files into a directory, in the browser
    /// (`wimp::frontend::upload`).
    pub upload: fn(&Path) -> io::Result<()>,
    /// Whether uploads and downloads make sense: in the browser.
    pub browser: bool,
}

impl Outside {
    /// Nothing outside: every request fails.
    pub fn none() -> Outside {
        Outside {
            open_with: |_, _| Err(unsupported()),
            upload: |_| Err(unsupported()),
            browser: false,
        }
    }
}

fn unsupported() -> io::Error {
    io::Error::new(io::ErrorKind::Unsupported, "not here")
}

/// Shared configuration.
pub struct Config {
    pub font: Font,
    pub keys: Keymap,
    pub menus: MenuSet,
    pub runs: Runs,
    pub outside: Outside,
    /// What the Info box says.
    pub about: wimp::about::About,
}

/// A configuration source that failed to parse.
#[derive(Debug)]
pub enum ConfigError {
    Keys(KeymapError),
    Menus(MenusError),
    Runs(RunsError),
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ConfigError::Keys(e) => e.fmt(f),
            ConfigError::Menus(e) => e.fmt(f),
            ConfigError::Runs(e) => e.fmt(f),
        }
    }
}

impl std::error::Error for ConfigError {}

/// The configuration files' texts.
pub struct Sources<'a> {
    pub keys: &'a str,
    pub menus: &'a str,
    pub runs: &'a str,
}

impl Sources<'static> {
    /// The bundled files.
    pub const BUNDLED: Sources<'static> = Sources {
        keys: DEFAULT_KEYS,
        menus: DEFAULT_MENUS,
        runs: DEFAULT_RUNS,
    };
}

impl Config {
    /// The bundled configuration with nothing outside, for tests.
    pub fn builtin() -> Config {
        Config::from_sources(&Sources::BUNDLED, Outside::none()).expect("bundled config is valid")
    }

    /// The configuration from `sources`; the menus file's `#ifdef Web`
    /// parts only for the browser.
    pub fn from_sources(sources: &Sources, outside: Outside) -> Result<Config, ConfigError> {
        let defines: &[&str] = if outside.browser { &["Web"] } else { &[] };
        Ok(Config {
            font: Font::spleen(),
            keys: Keymap::parse(sources.keys).map_err(ConfigError::Keys)?,
            menus: MenuSet::parse(sources.menus, defines).map_err(ConfigError::Menus)?,
            runs: Runs::parse(sources.runs).map_err(ConfigError::Runs)?,
            outside,
            about: wimp::about!("rsfiler"),
        })
    }
}
