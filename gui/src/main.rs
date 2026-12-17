// SPDX-License-Identifier: GPL-3.0-only
//! filer: a window per directory, one [`Filer`] each.
#![cfg_attr(windows, windows_subsystem = "windows")]

use std::error::Error;
use std::path::PathBuf;
use std::rc::Rc;

use filer::config::{Config, DEFAULT_KEYS, DEFAULT_MENUS, DEFAULT_RUNS, Outside, Sources};
use filer::filer::Filer;
use wimp::crash::{self, Destination};
use wimp::frontend;

const APP: &str = "filer";
/// Where crash reports go: release builds get it from the CI (variables
/// CRASH_REPORTS_ENDPOINT, _BUCKET, _KEY_ID, secret _SECRET); others
/// keep reports on disk.
const CRASH_REPORTS: Option<Destination> = wimp::crash_destination!();
const WINDOW_SIZE: (u32, u32) = (520, 360);

fn main() -> Result<(), Box<dyn Error>> {
    let about = wimp::about!(APP);
    crash::init(about.name, about.version, CRASH_REPORTS);
    let config = Rc::new(load_config()?);
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if args.iter().any(|a| a == "--help" || a == "-h") {
        println!(
            "usage: {APP} [--help] [directory...]\n\n{}",
            Filer::help_text(&config)
        );
        return Ok(());
    }
    let dirs: Vec<PathBuf> = if args.is_empty() {
        vec![wimp::store::home().unwrap_or_else(|| PathBuf::from("/"))]
    } else {
        args.into_iter().map(PathBuf::from).collect()
    };
    if let Some(dir) = dirs.iter().find(|d| !wimp::store::is_dir(d)) {
        return Err(format!("{}: not a directory", dir.display()).into());
    }
    let filers = dirs
        .into_iter()
        .map(|d| Filer::new(d, Rc::clone(&config)))
        .collect();
    frontend::run_restoring(APP, WINDOW_SIZE, filers, move |bytes| {
        Filer::restore(bytes, Rc::clone(&config))
    })
}

/// Keys, menus and the rules for opening files from the configuration
/// directory, each falling back to the bundled one.
fn load_config() -> Result<Config, Box<dyn Error>> {
    let keys = frontend::read_config(APP, "keys", DEFAULT_KEYS)?;
    let menus = frontend::read_config(APP, "menus", DEFAULT_MENUS)?;
    let runs = frontend::read_config(APP, "runs", DEFAULT_RUNS)?;
    let outside = Outside {
        open_with: frontend::open_with,
        upload: frontend::upload,
        browser: cfg!(target_arch = "wasm32"),
    };
    let sources = Sources {
        keys: &keys,
        menus: &menus,
        runs: &runs,
    };
    Ok(Config::from_sources(&sources, outside)?)
}
