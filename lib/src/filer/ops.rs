//! What the Filer does to files: listing, opening, making, renaming,
//! copying, moving, deleting, uploading and downloading.

use std::io;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use wimp::store;

use super::{Action, Filer};
use crate::listing;

impl Filer {
    /// Lists the directory again, keeping the selection by name.
    pub(super) fn refresh(&mut self) {
        let chosen: Vec<String> = self.selected_items().map(|i| i.name.clone()).collect();
        match store::list(&self.dir) {
            Ok(entries) => self.items = listing::items(entries, self.sort, self.hidden),
            Err(e) => {
                self.items.clear();
                self.message = Some(format!("{}: {e}", self.dir.display()));
            }
        }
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

    /// Opens icon `i`: a directory in a new window, a file in the
    /// application the `runs` rules name for it.
    pub(super) fn open_item(&mut self, i: usize) -> Action {
        let path = self.dir.join(&self.items[i].name);
        if self.items[i].dir {
            return Action::Open(Box::new(Filer::new(path, Rc::clone(&self.config))));
        }
        let Some(app) = self.config.runs.app_for(&path) else {
            return self.say(format!("No application opens {}", self.items[i].name));
        };
        match (self.config.outside.open_with)(app, &path) {
            Ok(()) => self.say(format!("{} opens {}", app, self.items[i].name)),
            Err(e) => self.say(format!("{app}: {e}")),
        }
    }

    /// Opens every selected icon.
    pub(super) fn open_selected(&mut self) -> Action {
        let chosen: Vec<usize> = (0..self.items.len())
            .filter(|&i| self.selected[i])
            .collect();
        if chosen.is_empty() {
            return self.say("Nothing selected");
        }
        chosen
            .into_iter()
            .fold(Action::None, |action, i| action.and(self.open_item(i)))
    }

    /// A window on the directory above.
    pub(super) fn open_parent(&mut self) -> Action {
        match self.dir.parent() {
            Some(parent) => Action::Open(Box::new(Filer::new(
                parent.to_owned(),
                Rc::clone(&self.config),
            ))),
            None => self.say("This is the top"),
        }
    }

    /// A window on the home directory.
    pub(super) fn open_home(&mut self) -> Action {
        match store::home() {
            Some(home) => Action::Open(Box::new(Filer::new(home, Rc::clone(&self.config)))),
            None => self.say("No home directory"),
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
        let to = match self.new_path(name) {
            Ok(path) => path,
            Err(e) => return self.say(e),
        };
        let from = self.dir.join(&self.items[i].name);
        let renamed = store::rename(&from, &to);
        self.after(renamed, &to)
    }

    /// Copies icon `i` as `name`, in this directory.
    pub(super) fn copy_as(&mut self, i: usize, name: &str) -> Action {
        let to = match self.new_path(name) {
            Ok(path) => path,
            Err(e) => return self.say(e),
        };
        let from = self.dir.join(&self.items[i].name);
        let copied = store::copy(&from, &to);
        self.after(copied, &to)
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
