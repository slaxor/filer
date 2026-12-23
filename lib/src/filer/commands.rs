// SPDX-License-Identifier: GPL-3.0-only
//! Commands, named as in keys and menus files. Each has help text for
//! menus and `--help`, a handler, and whether it can run now: menus
//! shade it otherwise.

use wimp::command::Call;
use wimp::dialog::Dialog;
use wimp::filetype;
use wimp::menus::{Entry, MenuDef};
use wimp::popups::MenuHost;

use super::prompt::Ask;
use super::{Action, Filer};
use crate::listing::{Display, Sort};

type Handler = fn(&mut Filer, &Call) -> Action;
type Usable = fn(&Filer) -> bool;

/// A command: name, help text, handler, and when it can run.
pub struct Command {
    pub name: &'static str,
    pub help: &'static str,
    run: Handler,
    usable: Usable,
}

const fn cmd(name: &'static str, help: &'static str, run: Handler) -> Command {
    Command {
        name,
        help,
        run,
        usable: |_| true,
    }
}

/// A command that needs `usable` to hold to run.
const fn when(name: &'static str, help: &'static str, usable: Usable, run: Handler) -> Command {
    Command {
        name,
        help,
        run,
        usable,
    }
}

fn some_selected(f: &Filer) -> bool {
    f.selected_count() > 0
}

fn one_selected(f: &Filer) -> bool {
    f.only_selected().is_some()
}

fn files_selected(f: &Filer) -> bool {
    f.selected_items().any(|i| !i.dir)
}

/// The dynamic menu of filetypes, `> FILETYPES` in a menus file.
const FILETYPES: &str = "FILETYPES";

/// The Set type menu: the known types, then any other.
fn filetypes_menu() -> MenuDef {
    let entry = |label: &str, call: Call| Entry {
        label: label.into(),
        command: Some(vec![call]),
        submenu: None,
        separator_after: false,
    };
    let mut entries: Vec<Entry> = filetype::KNOWN
        .iter()
        .map(|(t, name)| entry(name, Call::new("SETTYPE").with(format!("&{t:03X}"))))
        .collect();
    if let Some(last) = entries.last_mut() {
        last.separator_after = true;
    }
    entries.push(entry("Other...", Call::new("SETTYPE")));
    MenuDef {
        title: "Set type".into(),
        entries,
    }
}

/// Every command rsfiler knows.
pub static COMMANDS: &[Command] = &[
    when(
        "RUN",
        "Open the selection: a directory in this window (Shift: a new one), files in their application",
        some_selected,
        |f, _| f.open_selected(),
    ),
    cmd(
        "INFO",
        "Which filer this is: version, authors, license",
        |f, _| {
            f.info.open(&f.config.about);
            Action::Redraw
        },
    ),
    cmd("SELECTALL", "Select every icon", |f, _| {
        f.selected.fill(true);
        Action::Redraw
    }),
    cmd("CLEARSELECTION", "Select no icon", |f, _| {
        f.selected.fill(false);
        Action::Redraw
    }),
    cmd("NEWDIR", "Make a directory here", |f, _| {
        f.ask(Ask::NewDir, "")
    }),
    when(
        "RENAME",
        "Give the selected icon another name",
        one_selected,
        |f, _| {
            let Some(i) = f.only_selected() else {
                return f.say("Select one icon to rename");
            };
            let name = f.items[i].shown().to_owned();
            f.ask(Ask::Rename(i), &name)
        },
    ),
    when(
        "COPY",
        "Copy the selected icon here under another name",
        one_selected,
        |f, _| {
            let Some(i) = f.only_selected() else {
                return f.say("Select one icon to copy");
            };
            let name = format!("Copy of {}", f.items[i].shown());
            f.ask(Ask::Copy(i), &name)
        },
    ),
    when(
        "SETTYPE",
        "SETTYPE \"&xxx\" or a type's name: the selected files' type; without one it asks",
        files_selected,
        |f, call| match call.str() {
            Some(text) => f.set_type(text),
            None => {
                let current = f.selected_type().map(filetype::name).unwrap_or_default();
                f.ask(Ask::SetType, &current)
            }
        },
    ),
    when(
        "DELETE",
        "Delete the selection, directories with all in them",
        some_selected,
        |f, _| {
            let count = f.selected_count();
            let what = match f.only_selected() {
                Some(i) => format!("'{}'", f.items[i].name),
                None => format!("{count} objects"),
            };
            f.deleting = Some(
                Dialog::new("Delete", &format!("Delete {what}?"))
                    .button("Cancel", false)
                    .cancel()
                    .button("Delete", true)
                    .default(),
            );
            Action::Redraw
        },
    ),
    when(
        "OPENPARENT",
        "Show the directory above (Shift: in a new window)",
        |f| f.dir.parent().is_some(),
        |f, _| f.open_parent(),
    ),
    cmd(
        "HOME",
        "Show the home directory (Shift: in a new window)",
        |f, _| f.open_home(),
    ),
    cmd(
        "NEWWINDOW",
        "Open this directory in another window",
        |f, _| f.window(f.dir.clone()),
    ),
    cmd("REFRESH", "List the directory again", |f, _| {
        f.refresh();
        Action::Redraw
    }),
    when(
        "UPLOAD",
        "Bring files from your computer into this directory",
        |f| f.config.outside.browser,
        |f, _| f.upload(),
    ),
    when(
        "ABANDON",
        "Give up the unfinished uploads to this directory",
        |f| !f.unfinished.is_empty(),
        |f, _| f.abandon_uploads(),
    ),
    when(
        "DOWNLOAD",
        "Save the selected files on your computer",
        |f| f.config.outside.browser && some_selected(f),
        |f, _| f.download_selected(),
    ),
    cmd(
        "DISPLAY",
        "DISPLAY \"large\" or \"small\": the icons' size",
        |f, call| {
            match call.str() {
                Some("large") => f.display = Display::Large,
                Some("small") => f.display = Display::Small,
                _ => return f.say("DISPLAY needs \"large\" or \"small\""),
            }
            f.clamp_scroll();
            Action::Redraw
        },
    ),
    cmd(
        "SORT",
        "SORT \"name\" or \"type\": the icons' order",
        |f, call| {
            match call.str() {
                Some("name") => f.sort = Sort::Name,
                Some("type") => f.sort = Sort::Type,
                _ => return f.say("SORT needs \"name\" or \"type\""),
            }
            f.refresh();
            Action::Redraw
        },
    ),
    cmd(
        "HIDDEN",
        "Show or hide names starting with a dot",
        |f, _| {
            f.hidden = !f.hidden;
            f.refresh();
            Action::Redraw
        },
    ),
    cmd(
        "SCROLL",
        "SCROLL \"PageUp\" or \"PageDown\": a window's height",
        |f, call| {
            let page = f.work_rect().h;
            match call.str() {
                Some("PageUp") => f.scroll_by(-page),
                Some("PageDown") => f.scroll_by(page),
                _ => f.say("SCROLL needs \"PageUp\" or \"PageDown\""),
            }
        },
    ),
    cmd("CLOSEWINDOW", "Close this window", |_, _| Action::Close),
];

fn find(name: &str) -> Option<&'static Command> {
    COMMANDS.iter().find(|c| c.name == name)
}

impl Filer {
    /// Runs `calls` in order.
    pub fn run(&mut self, calls: &[Call]) -> Action {
        calls.iter().fold(Action::None, |action, call| {
            let next = match find(&call.name) {
                Some(c) if (c.usable)(self) => (c.run)(self, call),
                Some(c) => self.say(format!("{} cannot run now", c.name)),
                None => self.say(format!("Unknown command {}", call.name)),
            };
            action.and(next)
        })
    }
}

impl MenuHost for Filer {
    /// Known and usable now; menus shade the rest.
    fn known(&self, calls: &[Call]) -> bool {
        calls
            .iter()
            .all(|c| find(&c.name).is_some_and(|c| (c.usable)(self)))
    }

    fn ticked(&self, calls: &[Call]) -> bool {
        let [call] = calls else {
            return false;
        };
        match (call.name.as_str(), call.str()) {
            ("DISPLAY", Some("large")) => self.display == Display::Large,
            ("DISPLAY", Some("small")) => self.display == Display::Small,
            ("SORT", Some("name")) => self.sort == Sort::Name,
            ("SORT", Some("type")) => self.sort == Sort::Type,
            ("HIDDEN", _) => self.hidden,
            ("SETTYPE", Some(text)) => {
                filetype::parse(text).is_some_and(|t| self.selected_type() == Some(t))
            }
            _ => false,
        }
    }

    fn shortcut(&self, calls: &[Call]) -> Option<String> {
        self.config.keys.key_for(calls).map(|s| s.label())
    }

    fn dynamic(&self, name: &str) -> Option<MenuDef> {
        (name == FILETYPES).then(filetypes_menu)
    }

    fn help(&self, calls: &[Call]) -> Option<String> {
        calls
            .first()
            .and_then(|c| find(&c.name))
            .map(|c| c.help.to_owned())
    }
}

/// Whether rsfiler has a command of this name.
#[cfg(test)]
pub(super) fn exists(name: &str) -> bool {
    find(name).is_some()
}
