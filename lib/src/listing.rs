// SPDX-License-Identifier: GPL-3.0-only
//! What a Filer window shows: the entries of a directory as items in
//! order, and the grid that places their icons.

use std::cmp::Ordering;
use std::path::Path;

use wimp::canvas::Rect;
use wimp::filetype;
use wimp::store::Entry;

/// How big the icons are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Display {
    /// A big icon with the name below.
    Large,
    /// A small icon with the name beside it.
    Small,
}

/// The order of the icons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sort {
    /// By name, upper and lower case alike.
    Name,
    /// Directories first, then by kind, then by name.
    Type,
}

/// A file or directory in the window.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    pub name: String,
    pub dir: bool,
}

impl Item {
    /// The name as the window shows it: without its `,xxx` filetype.
    pub fn shown(&self) -> &str {
        filetype::shown(&self.name)
    }

    /// What kind of file it is ([`filetype::kind`]); empty for a
    /// directory.
    pub fn kind(&self) -> String {
        if self.dir {
            return String::new();
        }
        filetype::kind(&self.name)
    }

    /// The kind as the status line names it: the type's name and
    /// number, the extension, or Text.
    pub fn kind_name(&self) -> String {
        match filetype::of(Path::new(&self.name)) {
            Some(t) if filetype::KNOWN.iter().any(|(k, _)| *k == t) => {
                format!("{}, &{t:03X}", filetype::name(t))
            }
            Some(t) => filetype::name(t),
            None => match Path::new(&self.name).extension() {
                Some(e) => format!(".{}", e.to_string_lossy()),
                None => filetype::name(filetype::TEXT),
            },
        }
    }
}

/// `entries` as the window shows them, in `sort` order; names starting
/// with a dot only if `hidden`.
pub fn items(entries: Vec<Entry>, sort: Sort, hidden: bool) -> Vec<Item> {
    let mut items: Vec<Item> = entries
        .into_iter()
        .filter(|e| hidden || !e.name.starts_with('.'))
        .map(|e| Item {
            name: e.name,
            dir: e.dir,
        })
        .collect();
    items.sort_by(|a, b| match sort {
        Sort::Name => by_name(a, b),
        Sort::Type => b
            .dir
            .cmp(&a.dir)
            .then_with(|| a.kind().cmp(&b.kind()))
            .then_with(|| by_name(a, b)),
    });
    items
}

fn by_name(a: &Item, b: &Item) -> Ordering {
    a.shown()
        .to_lowercase()
        .cmp(&b.shown().to_lowercase())
        .then_with(|| a.name.cmp(&b.name))
}

/// Space around the grid and between the icon and the name.
const MARGIN: i32 = 4;
/// The icon's side: large and small.
pub const LARGE_ICON: i32 = 32;
pub const SMALL_ICON: i32 = 16;

/// Where the icons go in a work area: cells of one size, row by row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Grid {
    pub display: Display,
    pub cell_w: i32,
    pub cell_h: i32,
    pub columns: i32,
}

impl Grid {
    /// The grid for a work area `width` wide, names in a font of
    /// `char_w` by `char_h` pixels.
    pub fn new(display: Display, width: i32, char_w: i32, char_h: i32) -> Grid {
        let (cell_w, cell_h) = match display {
            Display::Large => (12 * char_w, LARGE_ICON + char_h + 3 * MARGIN),
            Display::Small => (22 * char_w, SMALL_ICON.max(char_h) + MARGIN),
        };
        let columns = ((width - MARGIN) / cell_w).max(1);
        Grid {
            display,
            cell_w,
            cell_h,
            columns,
        }
    }

    /// Item `i`'s cell, from the top left of the work area unscrolled.
    pub fn cell(&self, i: usize) -> Rect {
        let i = i32::try_from(i).unwrap_or(i32::MAX);
        let (row, column) = (i / self.columns, i % self.columns);
        Rect::new(
            MARGIN + column * self.cell_w,
            MARGIN + row * self.cell_h,
            self.cell_w,
            self.cell_h,
        )
    }

    /// The item of `count` whose cell has `x`, `y` (unscrolled).
    pub fn at(&self, x: i32, y: i32, count: usize) -> Option<usize> {
        if x < MARGIN || y < MARGIN {
            return None;
        }
        let (column, row) = ((x - MARGIN) / self.cell_w, (y - MARGIN) / self.cell_h);
        let i = usize::try_from(row * self.columns + column).ok()?;
        (column < self.columns && i < count).then_some(i)
    }

    /// The height of `count` items' cells, margins included.
    pub fn height(&self, count: usize) -> i32 {
        let count = i32::try_from(count).unwrap_or(i32::MAX);
        let rows = (count + self.columns - 1) / self.columns;
        2 * MARGIN + rows * self.cell_h
    }

    /// Where the icon goes in `cell`, and where the name starts.
    pub fn icon_and_name(&self, cell: Rect, char_h: i32) -> (Rect, (i32, i32)) {
        match self.display {
            Display::Large => {
                let icon = Rect::new(
                    cell.x + (cell.w - LARGE_ICON) / 2,
                    cell.y + MARGIN,
                    LARGE_ICON,
                    LARGE_ICON,
                );
                (icon, (cell.x, icon.bottom() + MARGIN))
            }
            Display::Small => {
                let icon = Rect::new(
                    cell.x,
                    cell.y + (cell.h - SMALL_ICON) / 2,
                    SMALL_ICON,
                    SMALL_ICON,
                );
                (
                    icon,
                    (icon.right() + MARGIN, cell.y + (cell.h - char_h) / 2),
                )
            }
        }
    }

    /// How many characters of a name fit in a cell.
    pub fn name_chars(&self, char_w: i32) -> usize {
        let room = match self.display {
            Display::Large => self.cell_w,
            Display::Small => self.cell_w - SMALL_ICON - 2 * MARGIN,
        };
        usize::try_from(room / char_w.max(1)).unwrap_or(0)
    }
}

/// `name` cut to `chars` characters, the cut marked with `~`.
pub fn fit(name: &str, chars: usize) -> String {
    if name.chars().count() <= chars {
        return name.to_owned();
    }
    let kept: String = name.chars().take(chars.saturating_sub(1)).collect();
    format!("{kept}~")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(name: &str, dir: bool) -> Entry {
        Entry {
            name: name.into(),
            dir,
        }
    }

    fn names(items: &[Item]) -> Vec<&str> {
        items.iter().map(|i| i.name.as_str()).collect()
    }

    #[test]
    fn items_come_in_order_without_hidden_ones() {
        let entries = || {
            vec![
                entry("zeta,fff", false),
                entry("Alpha", true),
                entry(".config", true),
                entry("beta.ly", false),
                entry("logo,aff", false),
                entry("alpha,aff", false),
            ]
        };
        let cases = [
            (
                Sort::Name,
                false,
                vec!["Alpha", "alpha,aff", "beta.ly", "logo,aff", "zeta,fff"],
            ),
            (
                Sort::Type,
                false,
                vec!["Alpha", "alpha,aff", "logo,aff", "zeta,fff", "beta.ly"],
            ),
            (
                Sort::Name,
                true,
                vec![
                    ".config",
                    "Alpha",
                    "alpha,aff",
                    "beta.ly",
                    "logo,aff",
                    "zeta,fff",
                ],
            ),
        ];
        for (sort, hidden, want) in cases {
            assert_eq!(
                names(&items(entries(), sort, hidden)),
                want,
                "{sort:?} {hidden}"
            );
        }
    }

    #[test]
    fn kinds_are_filetypes_or_extensions() {
        let cases = [
            ("logo,aff", false, "aff"),
            ("logo,AFF", false, "aff"),
            ("Ode.LY", false, "ly"),
            ("score.ly,fff", false, "fff"),
            ("README", false, "fff"),
            ("mounts", false, "fff"),
            ("dir.d", true, ""),
        ];
        for (name, dir, want) in cases {
            let item = Item {
                name: name.into(),
                dir,
            };
            assert_eq!(item.kind(), want, "{name}");
        }
    }

    #[test]
    fn kinds_have_names_for_the_status_line() {
        let cases = [
            ("logo,aff", "DrawFile, &AFF"),
            ("thing,123", "&123"),
            ("ode.ly", ".ly"),
            ("mounts", "Text"),
        ];
        for (name, want) in cases {
            let item = Item {
                name: name.into(),
                dir: false,
            };
            assert_eq!(item.kind_name(), want, "{name}");
        }
    }

    #[test]
    fn the_grid_places_and_finds_cells() {
        let grid = Grid::new(Display::Large, 300, 8, 16);
        assert_eq!((grid.cell_w, grid.cell_h, grid.columns), (96, 60, 3));
        let cases = [
            (0, Rect::new(4, 4, 96, 60)),
            (2, Rect::new(196, 4, 96, 60)),
            (3, Rect::new(4, 64, 96, 60)),
        ];
        for (i, want) in cases {
            assert_eq!(grid.cell(i), want, "cell {i}");
            let r = grid.cell(i);
            assert_eq!(grid.at(r.x + 1, r.y + 1, 5), Some(i), "at cell {i}");
        }
        let misses = [(2, 10), (10, 2), (295, 10), (10, 130)];
        for (x, y) in misses {
            assert_eq!(grid.at(x, y, 5), None, "{x},{y}");
        }
        assert_eq!(grid.height(5), 8 + 2 * 60);
        assert_eq!(grid.height(0), 8);
    }

    #[test]
    fn a_narrow_window_keeps_one_column() {
        let grid = Grid::new(Display::Small, 50, 8, 16);
        assert_eq!(grid.columns, 1);
        assert_eq!(grid.at(20, 30, 3), Some(1));
    }

    #[test]
    fn names_are_cut_to_fit() {
        let cases = [
            ("short", 8, "short"),
            ("exactly8", 8, "exactly8"),
            ("much too long", 8, "much to~"),
            ("äöüßäöüß!", 4, "äöü~"),
        ];
        for (name, chars, want) in cases {
            assert_eq!(fit(name, chars), want, "{name}");
        }
    }
}
