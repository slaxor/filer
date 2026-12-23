// SPDX-License-Identifier: GPL-3.0-only
use std::cell::RefCell;
use std::io;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use wimp::app::View;
use wimp::canvas::Canvas;
use wimp::command;
use wimp::input::{Button, Input};
use wimp::keymap::{Key, Stroke};
use wimp::menus::Submenu;
use wimp::palette::ORANGE;
use wimp::popups::MenuHost;

use super::commands::exists;
use super::{Action, Filer};
use crate::config::{Config, Outside, Sources};

thread_local! {
    /// What the Filer asked applications to open.
    static OPENED: RefCell<Vec<(String, PathBuf)>> = const { RefCell::new(Vec::new()) };
}

fn config() -> Rc<Config> {
    let outside = Outside {
        open_with: |app: &str, path: &Path| {
            OPENED.with_borrow_mut(|o| o.push((app.into(), path.into())));
            Ok(())
        },
        upload: |_| Err(io::ErrorKind::Unsupported.into()),
        browser: false,
    };
    Rc::new(Config::from_sources(&Sources::BUNDLED, outside).expect("bundled config"))
}

/// A fresh directory `name` with `Music/`, `logo,aff` and `ode.ly`.
fn tree(name: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("rsfiler-{name}-{}", std::process::id()));
    if root.exists() {
        std::fs::remove_dir_all(&root).expect("stale tree");
    }
    std::fs::create_dir_all(root.join("Music")).expect("Music");
    std::fs::write(root.join("logo,aff"), "Draw").expect("logo");
    std::fs::write(root.join("ode.ly"), "{ c }").expect("ode");
    root
}

fn filer(dir: &Path) -> Filer {
    let mut f = Filer::new(dir.to_owned(), config());
    f.handle(Input::Resize { w: 480, h: 320 });
    f
}

/// The window point in the middle of `name`'s icon.
fn centre(f: &Filer, name: &str) -> (i32, i32) {
    let i = f.items.iter().position(|i| i.name == name).expect(name);
    let (r, cell) = (f.work_rect(), f.grid().cell(i));
    (
        r.x + cell.x + cell.w / 2,
        r.y + cell.y + cell.h / 2 - f.scroll,
    )
}

fn chosen(f: &Filer) -> Vec<&str> {
    f.selected_items().map(|i| i.name.as_str()).collect()
}

fn press(f: &mut Filer, (x, y): (i32, i32), button: Button) -> Action {
    f.handle(Input::Press { x, y, button })
}

fn press_on(f: &mut Filer, name: &str, button: Button) -> Action {
    let at = centre(f, name);
    press(f, at, button)
}

fn run(f: &mut Filer, src: &str) -> Action {
    f.run(&command::parse(src).expect("a command"))
}

fn key(f: &mut Filer, key: Key) -> Action {
    f.handle(Input::Key(Stroke::plain(key)))
}

fn typed(f: &mut Filer, text: &str) {
    for c in text.chars() {
        f.handle(Input::Char(c));
    }
}

/// Drags the selection from `from` to `to` in `f`, Shift held if `shift`.
fn drag(f: &mut Filer, from: (i32, i32), to: (i32, i32), shift: bool) {
    f.modifiers(shift);
    press(f, from, Button::Select);
    f.handle(Input::Motion { x: to.0, y: to.1 });
}

#[test]
fn menus_and_keys_only_name_known_commands() {
    let config = config();
    for name in config.menus.names() {
        let def = config.menus.get(name).expect("a listed menu");
        for entry in &def.entries {
            for call in entry.command.iter().flatten() {
                assert!(exists(&call.name), "{name}: {}", call.name);
            }
            if let Some(Submenu::Menu(sub)) = &entry.submenu {
                assert!(config.menus.get(sub).is_some(), "{name}: {sub}");
            }
        }
    }
    for (stroke, calls) in config.keys.bindings() {
        assert!(calls.iter().all(|c| exists(&c.name)), "{stroke}");
    }
}

#[test]
fn the_menu_button_asks_for_the_window_menu_whose_help_shows_below() {
    let root = tree("menu");
    let mut f = filer(&root);
    let centre = centre(&f, "Music");
    let press = Input::Press {
        x: centre.0,
        y: centre.1,
        button: Button::Menu,
    };
    assert_eq!(f.handle(press), Action::Menu(super::WINDOW_MENU.into()));
    let ctx = f.menus().expect("the filer has menus");
    assert!(ctx.menus.get(super::WINDOW_MENU).is_some());
    let help = "Show the directory above";
    assert_eq!(f.menu_help(Some(help.into())), Action::Redraw);
    assert_eq!(f.menu_help.as_deref(), Some(help));
    assert_eq!(
        f.menu_chosen(&command::parse("SELECTALL").expect("a command")),
        Action::Redraw
    );
    assert!(f.selected.iter().all(|s| *s), "menus run commands");
}

#[test]
fn types_show_nowhere_but_in_icons_and_set_type_changes_them() {
    let root = tree("settype");
    std::fs::write(root.join("mounts"), "[shared]").expect("mounts");
    let mut f = filer(&root);
    let shown: Vec<&str> = f.items.iter().map(|i| i.shown()).collect();
    assert_eq!(shown, ["logo", "mounts", "Music", "ode.ly"]);
    press_on(&mut f, "mounts", Button::Select);
    assert_eq!(
        f.selected_type(),
        Some(0xfff),
        "no type, no extension: Text"
    );
    assert!(f.ticked(&command::parse("SETTYPE \"&FFF\"").expect("a command")));
    run(&mut f, "SETTYPE");
    assert_eq!(f.prompt.as_ref().map(|p| p.text.text()), Some("Text"));
    for _ in 0.."Text".len() {
        key(&mut f, Key::Backspace);
    }
    typed(&mut f, "DrawFile");
    key(&mut f, Key::Return);
    assert!(root.join("mounts,aff").exists());
    assert_eq!(chosen(&f), ["mounts,aff"], "still selected");
    run(&mut f, "SELECTALL");
    run(&mut f, "SETTYPE \"&fff\"");
    let mut names: Vec<String> = std::fs::read_dir(&root)
        .expect("listing")
        .map(|e| e.expect("entry").file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    assert_eq!(
        names,
        ["Music", "logo,fff", "mounts,fff", "ode.ly,fff"],
        "directories keep no type"
    );
    let menu = f.dynamic("FILETYPES").expect("the Set type menu");
    assert_eq!(menu.entries.first().map(|e| e.label.as_str()), Some("Text"));
    assert_eq!(
        menu.entries.last().map(|e| e.label.as_str()),
        Some("Other...")
    );
    std::fs::remove_dir_all(&root).expect("cleanup");
}

#[test]
fn clicks_select_like_the_risc_os_filer() {
    let root = tree("select");
    type Clicks = &'static [(&'static str, Button)];
    let cases: [(&str, Clicks, &[&str]); 5] = [
        ("one", &[("logo,aff", Button::Select)], &["logo,aff"]),
        (
            "another",
            &[("logo,aff", Button::Select), ("ode.ly", Button::Select)],
            &["ode.ly"],
        ),
        (
            "adjust adds",
            &[("logo,aff", Button::Select), ("Music", Button::Adjust)],
            &["logo,aff", "Music"],
        ),
        (
            "adjust takes away",
            &[("logo,aff", Button::Adjust), ("logo,aff", Button::Adjust)],
            &[],
        ),
        (
            "between icons",
            &[("logo,aff", Button::Select), ("", Button::Select)],
            &[],
        ),
    ];
    for (label, clicks, want) in cases {
        let mut f = filer(&root);
        for (name, button) in clicks {
            let empty = (f.work_rect().x + 20, f.work_rect().bottom() - 10);
            let at = if name.is_empty() {
                empty
            } else {
                centre(&f, name)
            };
            press(&mut f, at, *button);
            f.handle(Input::Release { button: *button });
        }
        assert_eq!(chosen(&f), *want, "{label}");
    }
    std::fs::remove_dir_all(&root).expect("cleanup");
}

#[test]
fn dragging_onto_a_directory_icon_copies_or_moves() {
    let cases = [("copy", false, true), ("move", true, false)];
    for (label, shift, kept) in cases {
        let root = tree(label);
        let mut f = filer(&root);
        let (logo, music) = (centre(&f, "logo,aff"), centre(&f, "Music"));
        press(&mut f, logo, Button::Select);
        f.handle(Input::Release {
            button: Button::Select,
        });
        drag(&mut f, logo, music, shift);
        f.handle(Input::Release {
            button: Button::Select,
        });
        assert!(root.join("Music/logo,aff").is_file(), "{label}: arrived");
        assert_eq!(root.join("logo,aff").exists(), kept, "{label}: source");
        let names: Vec<_> = f.items.iter().map(|i| i.name.as_str()).collect();
        assert_eq!(names.contains(&"logo,aff"), kept, "{label}: listed");
        std::fs::remove_dir_all(&root).expect("cleanup");
    }
}

#[test]
fn other_windows_take_drops() {
    let cases = [
        ("into-window", false, false),
        ("into-icon", false, true),
        ("move-there", true, false),
    ];
    for (label, shift, on_icon) in cases {
        let root = tree(label);
        std::fs::create_dir_all(root.join("Music/Old")).expect("Old");
        let mut source = filer(&root);
        let mut target = filer(&root.join("Music"));
        let ode = centre(&source, "ode.ly");
        press(&mut source, ode, Button::Select);
        source.handle(Input::Release {
            button: Button::Select,
        });
        drag(&mut source, ode, (600, 100), shift);
        let (x, y) = if on_icon {
            centre(&target, "Old")
        } else {
            (400, 250)
        };
        assert_eq!(
            target.drop_from(&mut source, x, y),
            Action::Redraw,
            "{label}"
        );
        source.handle(Input::Release {
            button: Button::Select,
        });
        let into = if on_icon {
            root.join("Music/Old")
        } else {
            root.join("Music")
        };
        assert!(into.join("ode.ly").is_file(), "{label}: arrived");
        assert_eq!(root.join("ode.ly").exists(), !shift, "{label}: source");
        let listed = source.items.iter().any(|i| i.name == "ode.ly");
        assert_eq!(listed, !shift, "{label}: source listed");
        std::fs::remove_dir_all(&root).expect("cleanup");
    }
}

#[test]
fn a_drop_back_into_the_same_directory_does_nothing() {
    let root = tree("same");
    let mut source = filer(&root);
    let mut other = filer(&root);
    let ode = centre(&source, "ode.ly");
    press(&mut source, ode, Button::Select);
    drag(&mut source, ode, (600, 100), false);
    assert_eq!(other.drop_from(&mut source, 400, 250), Action::None);
    std::fs::remove_dir_all(&root).expect("cleanup");
}

#[test]
fn prompts_name_new_renamed_and_copied_objects() {
    let cases = [
        ("NEWDIR", None, 0, "Scores", "Scores", true),
        ("RENAME", Some("ode.ly"), 6, "song.ly", "song.ly", false),
        ("COPY", Some("ode.ly"), 0, "", "Copy of ode.ly", true),
        ("RENAME", Some("ode.ly"), 6, "a/b", "ode.ly", true),
        ("RENAME", Some("logo,aff"), 4, "plan", "plan,aff", true),
        ("COPY", Some("logo,aff"), 0, "", "Copy of logo,aff", true),
    ];
    for (command, select, erased, typed_text, want, ode_stays) in cases {
        let root = tree(&format!("prompt-{command}-{}", typed_text.len()));
        let mut f = filer(&root);
        if let Some(name) = select {
            press_on(&mut f, name, Button::Select);
        }
        run(&mut f, command);
        for _ in 0..erased {
            key(&mut f, Key::Backspace);
        }
        typed(&mut f, typed_text);
        key(&mut f, Key::Return);
        let label = format!("{command} {typed_text:?}");
        assert!(root.join(want).exists(), "{label}: {want}");
        assert_eq!(root.join("ode.ly").exists(), ode_stays, "{label}");
        assert_eq!(chosen(&f), [want], "{label}: selected");
        std::fs::remove_dir_all(&root).expect("cleanup");
    }
}

#[test]
fn deleting_asks_first() {
    let cases = [(Key::Escape, true), (Key::Return, false)];
    for (answer, kept) in cases {
        let root = tree(&format!("delete-{kept}"));
        let mut f = filer(&root);
        press_on(&mut f, "Music", Button::Select);
        press_on(&mut f, "ode.ly", Button::Adjust);
        run(&mut f, "DELETE");
        assert!(f.deleting.is_some(), "a box asks");
        key(&mut f, answer);
        assert!(f.deleting.is_none());
        assert_eq!(root.join("Music").exists(), kept, "{answer:?}");
        assert_eq!(root.join("ode.ly").exists(), kept, "{answer:?}");
        assert!(root.join("logo,aff").exists());
        std::fs::remove_dir_all(&root).expect("cleanup");
    }
}

/// The directory of the window `action` opens, if it opens one.
fn new_window_on(action: &Action) -> Option<PathBuf> {
    match action {
        Action::Open(filer) => Some(filer.dir.clone()),
        _ => None,
    }
}

#[test]
fn double_clicks_open_directories_here_or_with_shift_anew_and_files_elsewhere() {
    let root = tree("open");
    let music = root.join("Music");
    let cases = [
        ("Music", false, &music, None, None),
        ("Music", true, &root, Some(&music), None),
        ("logo,aff", false, &root, None, Some("rsdraw")),
        ("ode.ly", false, &root, None, Some("rsscore")),
    ];
    for (name, shift, here, new, app) in cases {
        let mut f = filer(&root);
        OPENED.with_borrow_mut(Vec::clear);
        f.modifiers(shift);
        let (x, y) = centre(&f, name);
        press(&mut f, (x, y), Button::Select);
        let action = f.handle(Input::Repeat { x, y, count: 2 });
        assert_eq!(&f.dir, here, "{name} shift {shift}: this window");
        assert_eq!(
            new_window_on(&action).as_ref(),
            new,
            "{name} shift {shift}: a new one"
        );
        let opened = OPENED.with_borrow(|o| o.first().map(|(a, p)| (a.clone(), p.clone())));
        assert_eq!(
            opened,
            app.map(|a| (a.to_owned(), root.join(name))),
            "{name}"
        );
    }
    std::fs::remove_dir_all(&root).expect("cleanup");
}

#[test]
fn listing_problems_go_once_the_directory_lists_and_other_messages_stay() {
    let root = tree("unlisted");
    let later = root.join("later");
    let mut f = filer(&later);
    assert!(
        f.message
            .as_deref()
            .is_some_and(|m| m.starts_with(&*later.to_string_lossy()))
    );
    std::fs::create_dir(&later).expect("later");
    f.refresh();
    assert_eq!(f.message, None, "listed now");

    f.say("copied 3 files");
    f.refresh();
    assert_eq!(f.message.as_deref(), Some("copied 3 files"));
    std::fs::remove_dir_all(&root).expect("cleanup");
}

#[test]
fn parent_moves_along_and_new_window_opens_another() {
    let root = tree("along");
    let music = root.join("Music");
    let cases = [
        ("OPENPARENT", false, &root, None),
        ("OPENPARENT", true, &music, Some(&root)),
        ("NEWWINDOW", false, &music, Some(&music)),
    ];
    for (src, shift, here, new) in cases {
        let mut f = filer(&music);
        f.modifiers(shift);
        let action = run(&mut f, src);
        assert_eq!(&f.dir, here, "{src} shift {shift}: this window");
        assert_eq!(
            new_window_on(&action).as_ref(),
            new,
            "{src} shift {shift}: a new one"
        );
    }
    std::fs::remove_dir_all(&root).expect("cleanup");
}

#[test]
fn menus_shade_what_needs_a_selection() {
    let root = tree("shade");
    let mut f = filer(&root);
    let calls = |src: &str| command::parse(src).expect("a command");
    let cases = [
        ("RENAME", false, true),
        ("DELETE", false, true),
        ("SELECTALL", true, true),
        ("UPLOAD", false, false),
    ];
    for (src, before, after) in cases {
        f.selected.fill(false);
        assert_eq!(f.known(&calls(src)), before, "{src} with nothing selected");
        let at = centre(&f, "ode.ly");
        press(&mut f, at, Button::Select);
        assert_eq!(f.known(&calls(src)), after, "{src} with one selected");
    }
    std::fs::remove_dir_all(&root).expect("cleanup");
}

#[test]
fn snapshots_bring_windows_back() {
    let root = tree("snapshot");
    let mut f = filer(&root);
    run(&mut f, "DISPLAY \"small\":SORT \"type\":HIDDEN");
    let kept = f.snapshot().expect("a snapshot");
    let back = Filer::restore(&kept, config()).expect("restored");
    assert_eq!(back.snapshot(), Some(kept));
    assert_eq!(back.title(), root.display().to_string());
    assert_eq!(
        back.items.first().map(|i| i.name.as_str()),
        Some("Music"),
        "by type"
    );
    std::fs::remove_dir_all(&root).expect("cleanup");
}

#[test]
fn arriving_files_appear() {
    let root = tree("arrive");
    let mut f = filer(&root);
    std::fs::write(root.join("new,fff"), "hi").expect("new");
    assert_eq!(
        f.files_arrived(&root.join("Music")),
        Action::None,
        "elsewhere"
    );
    assert_eq!(f.files_arrived(&root), Action::Redraw);
    assert!(f.items.iter().any(|i| i.name == "new,fff"));
    std::fs::remove_dir_all(&root).expect("cleanup");
}

#[test]
fn icons_and_names_are_drawn() {
    let root = tree("draw");
    let f = filer(&root);
    let mut px = vec![0u32; 480 * 320];
    f.draw(&mut Canvas::new(&mut px, 480, 320));
    assert!(px.contains(&ORANGE), "the directory icon");
    std::fs::remove_dir_all(&root).expect("cleanup");
}

#[test]
fn help_lists_the_mouse_keys_and_commands() {
    let text = Filer::help_text(&config());
    for want in ["Shift drag", "F5         REFRESH", "DOWNLOAD"] {
        assert!(text.contains(want), "{want}");
    }
}

#[test]
fn uploads_here_show_their_progress() {
    const GIB: u64 = 1024 * 1024 * 1024;
    let root = tree("uploading");
    let cases = [
        (
            root.join("big.iso"),
            Action::Redraw,
            Some("Uploading big.iso: 4.0 of 16.0 GiB (25 %)"),
        ),
        (root.join("Music/big.iso"), Action::None, None),
    ];
    for (path, want, hint) in cases {
        let mut f = filer(&root);
        assert_eq!(
            f.uploading(&path, 4 * GIB, 16 * GIB),
            want,
            "{}",
            path.display()
        );
        assert_eq!(f.hint().starts_with("Uploading"), hint.is_some());
        if let Some(hint) = hint {
            assert_eq!(f.hint(), hint);
            f.files_arrived(&root);
            assert_eq!(f.hint(), "3 objects", "done");
        }
    }
    std::fs::remove_dir_all(&root).expect("cleanup");
}

#[test]
fn info_shows_which_filer_runs_until_ok() {
    let root = tree("info");
    let mut f = filer(&root);
    run(&mut f, "INFO");
    assert!(f.info.is_open());
    assert_eq!(
        press_on(&mut f, "ode.ly", Button::Select),
        Action::None,
        "the box takes clicks"
    );
    assert!(chosen(&f).is_empty());
    key(&mut f, Key::Return);
    assert!(!f.info.is_open());
    assert!(f.config.about.text().starts_with("rsfiler "));
    std::fs::remove_dir_all(&root).expect("cleanup");
}
