// SPDX-License-Identifier: GPL-3.0-only
//! What the Filer does to files: listing, opening, making, renaming,
//! copying, moving, deleting, uploading and downloading.

use std::io;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use wimp::{filetype, store};

use super::{Action, Filer};
use crate::listing;

impl Filer {
    /// Lists the directory again, keeping the selection by name.
    pub(super) fn refresh(&mut self) {
        let chosen: Vec<String> = self.selected_items().map(|i| i.name.clone()).collect();
        match store::list(&self.dir) {
            Ok(entries) => {
                self.items = listing::items(entries, self.sort, self.hidden);
                if std::mem::take(&mut self.unlisted) {
                    self.message = None;
                }
            }
            Err(e) => {
                self.items.clear();
                self.message = Some(format!("{}: {e}", self.dir.display()));
                self.unlisted = true;
            }
        }
        self.unfinished = store::unfinished_uploads(&self.dir);
        self.selected = self
            .items
            .iter()
            .map(|i| chosen.contains(&i.name))
            .collect();
        self.clamp_scroll();
    }

    pub(super) fn selected_items(&self) -> impl Iterator<Item = &listing::Item> {
        self.items
            .iter()
            .zip(&self.selected)
            .filter(|(_, s)| **s)
            .map(|(i, _)| i)
    }

    /// The paths of the selected icons.
    pub(super) fn selected_paths(&self) -> Vec<PathBuf> {
        self.selected_items()
            .map(|i| self.dir.join(&i.name))
            .collect()
    }

    pub(super) fn selected_count(&self) -> usize {
        self.selected.iter().filter(|s| **s).count()
    }

    /// The one selected icon, if exactly one is.
    pub(super) fn only_selected(&self) -> Option<usize> {
        let mut chosen = (0..self.items.len()).filter(|&i| self.selected[i]);
        match (chosen.next(), chosen.next()) {
            (Some(i), None) => Some(i),
            _ => None,
        }
    }

    /// Opens icon `i`: a directory in this window (with Shift held, in
    /// a new one), a file in the application the `runs` rules name for it.
    pub(super) fn open_item(&mut self, i: usize) -> Action {
        let path = self.dir.join(&self.items[i].name);
        if self.items[i].dir {
            self.go(path)
        } else {
            self.run_file(&path)
        }
    }

    /// Opens every selected icon. A single directory opens as
    /// [`Self::open_item`] does; several each get a window of their own.
    pub(super) fn open_selected(&mut self) -> Action {
        let chosen: Vec<(PathBuf, bool)> = self
            .selected_items()
            .map(|i| (self.dir.join(&i.name), i.dir))
            .collect();
        match chosen.as_slice() {
            [] => self.say("Nothing selected"),
            [(dir, true)] => self.go(dir.clone()),
            _ => chosen
                .into_iter()
                .fold(Action::None, |action, (path, dir)| {
                    let next = if dir {
                        self.window(path)
                    } else {
                        self.run_file(&path)
                    };
                    action.and(next)
                }),
        }
    }

    /// The directory above, as [`Self::go`] goes there.
    pub(super) fn open_parent(&mut self) -> Action {
        match self.dir.parent() {
            Some(parent) => self.go(parent.to_owned()),
            None => self.say("This is the top"),
        }
    }

    /// The home directory, as [`Self::go`] goes there.
    pub(super) fn open_home(&mut self) -> Action {
        match store::home() {
            Some(home) => self.go(home),
            None => self.say("No home directory"),
        }
    }

    /// Shows `dir` in this window, or in a new one while Shift is held.
    pub(super) fn go(&mut self, dir: PathBuf) -> Action {
        if self.shift {
            return self.window(dir);
        }
        self.selected.fill(false);
        self.dir = dir;
        self.scroll = 0;
        self.prompt = None;
        self.deleting = None;
        self.pressed = None;
        self.refresh();
        Action::Redraw
    }

    /// A new window on `dir`.
    pub(super) fn window(&self, dir: PathBuf) -> Action {
        Action::Open(Box::new(Filer::new(dir, Rc::clone(&self.config))))
    }

    fn run_file(&mut self, path: &Path) -> Action {
        let name = path.file_name().map_or_else(
            || path.display().to_string(),
            |n| n.to_string_lossy().into_owned(),
        );
        let Some(app) = self.config.runs.app_for(path) else {
            return self.say(format!("No application opens {name}"));
        };
        match (self.config.outside.open_with)(app, path) {
            Ok(()) => self.say(format!("{app} opens {name}")),
            Err(e) => self.say(format!("{app}: {e}")),
        }
    }

    /// Makes the directory `name` here.
    pub(super) fn new_dir(&mut self, name: &str) -> Action {
        let path = match self.new_path(name) {
            Ok(path) => path,
            Err(e) => return self.say(e),
        };
        let made = store::create_dir_all(&path);
        self.after(made, &path)
    }

    /// Renames icon `i` to `name`, in this directory.
    pub(super) fn rename(&mut self, i: usize, name: &str) -> Action {
        let to = match self.new_path(&filetype::renamed(&self.items[i].name, name)) {
            Ok(path) => path,
            Err(e) => return self.say(e),
        };
        let from = self.dir.join(&self.items[i].name);
        let renamed = store::rename(&from, &to);
        self.after(renamed, &to)
    }

    /// Copies icon `i` as `name`, in this directory.
    pub(super) fn copy_as(&mut self, i: usize, name: &str) -> Action {
        let to = match self.new_path(&filetype::renamed(&self.items[i].name, name)) {
            Ok(path) => path,
            Err(e) => return self.say(e),
        };
        let from = self.dir.join(&self.items[i].name);
        let copied = store::copy(&from, &to);
        self.after(copied, &to)
    }

    /// Gives the selected files the type `text` names (see
    /// [`filetype::parse`]): their `,xxx` suffixes change. They stay
    /// selected.
    pub(super) fn set_type(&mut self, text: &str) -> Action {
        let Some(filetype) = filetype::parse(text) else {
            return self.say(format!("{text}: no filetype; a name like Text, or &xxx"));
        };
        let files: Vec<String> = self
            .selected_items()
            .filter(|i| !i.dir)
            .map(|i| i.name.clone())
            .collect();
        let mut typed = Vec::new();
        for name in files {
            let from = self.dir.join(&name);
            let to = filetype::with(&from, filetype);
            if to != from
                && let Err(e) = store::rename(&from, &to)
            {
                self.refresh();
                return self.say(format!("{name}: {e}"));
            }
            typed.extend(to.file_name().map(|n| n.to_string_lossy().into_owned()));
        }
        self.refresh();
        for (item, selected) in self.items.iter().zip(&mut self.selected) {
            *selected = typed.contains(&item.name);
        }
        Action::Redraw
    }

    /// The type all selected files have, if they share one; untyped ones
    /// count as Text, as long as they have no extension.
    pub(super) fn selected_type(&self) -> Option<u16> {
        let mut types = self.selected_items().filter(|i| !i.dir).map(|i| {
            let path = Path::new(&i.name);
            let text = path.extension().is_none().then_some(filetype::TEXT);
            filetype::of(path).or(text)
        });
        let first = types.next()??;
        types.all(|t| t == Some(first)).then_some(first)
    }

    /// Lists again after an operation on `path`, selecting it if it
    /// worked, else says what went wrong.
    fn after(&mut self, done: io::Result<()>, path: &Path) -> Action {
        if let Err(e) = done {
            return self.say(format!("{}: {e}", path.display()));
        }
        self.selected.fill(false);
        self.refresh();
        let name = path.file_name().map(|n| n.to_string_lossy());
        if let Some(i) = self
            .items
            .iter()
            .position(|i| Some(i.name.as_str()) == name.as_deref())
        {
            self.selected[i] = true;
        }
        Action::Redraw
    }

    /// `name` in this directory, if it is a name: something, without a
    /// slash, not `.` or `..`.
    fn new_path(&self, name: &str) -> Result<PathBuf, String> {
        let name = name.trim();
        if name.is_empty() || name == "." || name == ".." || name.contains('/') {
            return Err(format!("Not a name: {name:?}"));
        }
        Ok(self.dir.join(name))
    }

    /// Deletes the selected icons with everything in them.
    pub(super) fn delete_selected(&mut self) {
        let problems: Vec<String> = self
            .selected_paths()
            .into_iter()
            .filter_map(|p| {
                store::remove_all(&p)
                    .err()
                    .map(|e| format!("{}: {e}", p.display()))
            })
            .collect();
        self.selected.fill(false);
        self.refresh();
        if let Some(first) = problems.first() {
            self.message = Some(first.clone());
        }
    }

    /// Copies `paths` into the directory `into`, or moves them; each
    /// keeps its name. What could not be done is said in the status line.
    pub(super) fn transfer(&mut self, paths: &[PathBuf], into: &Path, moving: bool) {
        let mut problems = Vec::new();
        let mut done = 0;
        for from in paths {
            let Some(name) = from.file_name() else {
                continue;
            };
            let to = into.join(name);
            let result = if moving {
                store::rename(from, &to)
            } else {
                store::copy(from, &to)
            };
            match result {
                Ok(()) => done += 1,
                Err(e) => problems.push(format!("{}: {e}", from.display())),
            }
        }
        self.refresh();
        let verb = if moving { "Moved" } else { "Copied" };
        self.message = Some(match problems.first() {
            Some(first) => first.clone(),
            None => format!("{verb} {done} into {}", into.display()),
        });
    }

    /// Gives up the unfinished uploads to this directory.
    pub(super) fn abandon_uploads(&mut self) -> Action {
        let names: Vec<String> = self.unfinished.iter().map(|u| u.name.clone()).collect();
        let problems: Vec<String> = names
            .iter()
            .filter_map(|n| {
                store::abandon_upload(self.dir.join(n))
                    .err()
                    .map(|e| format!("{n}: {e}"))
            })
            .collect();
        self.refresh();
        match problems.first() {
            Some(first) => self.say(first.clone()),
            None => self.say(format!("Abandoned {} uploads", names.len())),
        }
    }

    /// Asks for files from the computer to come into this directory.
    pub(super) fn upload(&mut self) -> Action {
        match (self.config.outside.upload)(&self.dir) {
            Ok(()) => Action::None,
            Err(e) => self.say(format!("Upload: {e}")),
        }
    }

    /// Hands the selected files to the computer as downloads.
    pub(super) fn download_selected(&mut self) -> Action {
        let chosen: Vec<_> = self.selected_items().cloned().collect();
        if chosen.is_empty() {
            return self.say("Nothing selected");
        }
        for item in chosen {
            if item.dir {
                return self.say(format!("{}: directories are not downloaded", item.name));
            }
            if let Err(e) = store::download(self.dir.join(&item.name)) {
                return self.say(format!("{}: {e}", item.name));
            }
        }
        Action::Redraw
    }
}

/// `done` of `total` bytes, for the status line: "3.2 of 16.0 GiB (20 %)".
pub(super) fn progress(done: u64, total: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KiB", "MiB", "GiB", "TiB"];
    let exponent = (0..UNITS.len())
        .rev()
        .find(|&e| total >= 1024_u64.pow(e as u32))
        .unwrap_or(0);
    let unit = 1024_u64.pow(exponent as u32) as f64;
    let percent = (done * 100).checked_div(total).unwrap_or(100);
    format!(
        "{:.1} of {:.1} {} ({percent} %)",
        done as f64 / unit,
        total as f64 / unit,
        UNITS[exponent]
    )
}

#[cfg(test)]
mod tests {
    use super::progress;

    #[test]
    fn progress_reads_in_the_files_unit() {
        const GIB: u64 = 1024 * 1024 * 1024;
        let cases = [
            (0, 16 * GIB, "0.0 of 16.0 GiB (0 %)"),
            (16 * GIB / 5, 16 * GIB, "3.2 of 16.0 GiB (19 %)"),
            (16 * GIB / 4, 16 * GIB, "4.0 of 16.0 GiB (25 %)"),
            (512, 2048, "0.5 of 2.0 KiB (25 %)"),
            (0, 0, "0.0 of 0.0 B (100 %)"),
        ];
        for (done, total, want) in cases {
            assert_eq!(progress(done, total), want, "{done} of {total}");
        }
    }
}
