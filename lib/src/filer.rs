// SPDX-License-Identifier: GPL-3.0-only
//! A Filer window: the contents of one directory as icons, selected
//! with Select and Adjust, opened with a double click, dragged to copy
//! (Shift: move) into a directory icon or another Filer window, and
//! changed through the window menu.

mod commands;
mod help;
mod ops;
mod prompt;

use std::path::{Path, PathBuf};
use std::rc::Rc;

use wimp::about::InfoBox;
use wimp::canvas::{Canvas, Rect};
use wimp::dialog::{Dialog, DialogEvent};
use wimp::furniture::{self, Extent, Furniture, Layout, Part};
use wimp::input::{Button, Input};
use wimp::keymap::{Key, Stroke};
use wimp::palette::{BLACK, GREY1, GREY4, GREY6, WHITE};
use wimp::popups::{MenuContext, MenuEvent, Popups};

use crate::config::Config;
use crate::icons;
use crate::listing::{self, Display, Grid, Item, Sort};
pub use commands::COMMANDS;
use prompt::Prompt;

const WINDOW_MENU: &str = "Filer.Window";
const ARROW_PX: i32 = 16;
const WHEEL_PX: i32 = 40;
/// How far the pointer moves with a button down before it drags.
const DRAG_START: i32 = 4;

/// What the windows have to do after an input was handled.
pub type Action = wimp::app::Action<Filer>;

/// A press on a selected icon, which may become a drag.
#[derive(Clone, Copy, Debug)]
struct Pressed {
    x: i32,
    y: i32,
}

/// Icons being dragged: Shift moves them instead of copying.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Drag {
    from: (i32, i32),
    at: (i32, i32),
    shift: bool,
}

/// One window on a directory.
pub struct Filer {
    config: Rc<Config>,
    dir: PathBuf,
    items: Vec<Item>,
    selected: Vec<bool>,
    display: Display,
    sort: Sort,
    hidden: bool,
    furniture: Layout,
    scroll: i32,
    /// A drag of the scroll bar's slider and where it was grabbed.
    slider: Option<i32>,
    popups: Popups,
    prompt: Option<Prompt>,
    deleting: Option<Dialog<bool>>,
    info: InfoBox,
    pressed: Option<Pressed>,
    drag: Option<Drag>,
    shift: bool,
    message: Option<String>,
    /// The message says why the directory could not be listed, and goes
    /// once it can.
    unlisted: bool,
    focused: bool,
    /// Uploads to this directory begun and not finished.
    unfinished: Vec<wimp::store::Unfinished>,
    /// The upload under way to this directory: name, bytes there, size.
    uploading: Option<(String, u64, u64)>,
}

impl Filer {
    /// A window on the directory `dir`, listed.
    pub fn new(dir: PathBuf, config: Rc<Config>) -> Filer {
        let mut filer = Filer {
            config,
            dir,
            items: Vec::new(),
            selected: Vec::new(),
            display: Display::Large,
            sort: Sort::Name,
            hidden: false,
            furniture: Layout { w: 480, h: 320 },
            scroll: 0,
            slider: None,
            popups: Popups::default(),
            prompt: None,
            deleting: None,
            info: InfoBox::default(),
            pressed: None,
            drag: None,
            shift: false,
            message: None,
            unlisted: false,
            focused: true,
            unfinished: Vec::new(),
            uploading: None,
        };
        filer.refresh();
        filer
    }

    /// Where a filer starts when it is told no directory: the top, which
    /// in the browser holds `home` and `shared`.
    pub const START: &str = "/";

    /// The window as [`wimp::app::View::snapshot`] kept it.
    pub fn restore(bytes: &[u8], config: Rc<Config>) -> Option<Filer> {
        let text = std::str::from_utf8(bytes).ok()?;
        let mut lines = text.lines();
        let dir = PathBuf::from(lines.next()?);
        let mut filer = Filer::new(dir, config);
        filer.display = match lines.next()? {
            "small" => Display::Small,
            _ => Display::Large,
        };
        filer.sort = match lines.next()? {
            "type" => Sort::Type,
            _ => Sort::Name,
        };
        filer.hidden = lines.next()? == "hidden";
        filer.refresh();
        Some(filer)
    }

    /// The directory, the display, the order and whether hidden files
    /// show, a line each.
    fn snapshot_text(&self) -> String {
        let display = match self.display {
            Display::Large => "large",
            Display::Small => "small",
        };
        let sort = match self.sort {
            Sort::Name => "name",
            Sort::Type => "type",
        };
        let hidden = if self.hidden { "hidden" } else { "plain" };
        format!("{}\n{display}\n{sort}\n{hidden}\n", self.dir.display())
    }

    /// The directory shown.
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// The window title: the directory.
    pub fn title(&self) -> String {
        self.dir.display().to_string()
    }

    /// Help text: mouse, keys and every command.
    pub fn help_text(config: &Config) -> String {
        help::text(config)
    }

    /// Shows `msg` in the status line, e.g. a failure of the front end.
    pub fn report(&mut self, msg: impl Into<String>) {
        self.message = Some(msg.into());
    }

    /// Handles one input event.
    pub fn handle(&mut self, input: Input) -> Action {
        let bounds = Rect::new(0, 0, self.furniture.w, self.furniture.h);
        if let Some(action) = self.info.handle(input, bounds, &self.config.font) {
            return action;
        }
        if let Some(action) = self.deleting_input(input) {
            return action;
        }
        match input {
            Input::Resize { w, h } => {
                self.furniture = Layout { w, h };
                self.clamp_scroll();
                Action::Redraw
            }
            Input::Focus(focused) => {
                self.focused = focused;
                if focused && self.drag.is_none() {
                    self.refresh();
                }
                Action::Redraw
            }
            Input::CloseRequest => Action::Close,
            Input::Press { x, y, button } => {
                self.message = None;
                self.press(x, y, button)
            }
            Input::Repeat { x, y, count: 2 } => self.double_click(x, y),
            Input::Repeat { .. } => Action::None,
            Input::Release { .. } => self.release(),
            Input::Motion { x, y } => self.motion(x, y),
            Input::Wheel(lines) => self.scroll_by(lines * WHEEL_PX),
            Input::Key(stroke) => {
                self.message = None;
                self.key(stroke)
            }
            Input::Char(c) => match &mut self.prompt {
                Some(prompt) => {
                    prompt.text.insert(c);
                    Action::Redraw
                }
                None => Action::None,
            },
        }
    }

    fn press(&mut self, x: i32, y: i32, button: Button) -> Action {
        if self.popups.is_open() {
            return self.with_menus(|popups, ctx| popups.press(x, y, button, ctx));
        }
        if let Some(field) = self.prompt_field()
            && button != Button::Menu
        {
            if field.contains(x, y) {
                return self.prompt_click(x, field);
            }
            self.prompt = None;
        }
        if button == Button::Menu {
            return self.with_menus(|popups, ctx| popups.open(WINDOW_MENU, x, y, ctx));
        }
        if self.work_rect().contains(x, y) {
            return self.click(x, y, button);
        }
        let reverse = if button == Button::Adjust { -1 } else { 1 };
        match self.furniture.hit(x, y) {
            Some(Part::Back) => Action::Back,
            Some(Part::Close) => Action::Close,
            Some(Part::Toggle) => Action::ToggleSize,
            Some(Part::Title) => Action::Move,
            Some(Part::Resize) => Action::ResizeDrag,
            Some(Part::Up) => self.scroll_by(-reverse * ARROW_PX),
            Some(Part::Down) => self.scroll_by(reverse * ARROW_PX),
            Some(Part::VWell) => self.well_press(y, reverse),
            _ => Action::None,
        }
    }

    /// Select picks the icon alone, unless it is selected already (it may
    /// be dragged with the others); Adjust adds or takes it away. A
    /// click between icons clears the selection.
    fn click(&mut self, x: i32, y: i32, button: Button) -> Action {
        let Some(i) = self.item_at(x, y) else {
            if button == Button::Select {
                self.selected.fill(false);
            }
            return Action::Redraw;
        };
        match button {
            Button::Adjust => self.selected[i] = !self.selected[i],
            _ if !self.selected[i] => {
                self.selected.fill(false);
                self.selected[i] = true;
            }
            _ => {}
        }
        if self.selected[i] {
            self.pressed = Some(Pressed { x, y });
        }
        Action::Redraw
    }

    /// Opens the icon as [`Filer::open_item`] does.
    fn double_click(&mut self, x: i32, y: i32) -> Action {
        self.pressed = None;
        match self.item_at(x, y) {
            Some(i) => self.open_item(i),
            None => Action::None,
        }
    }

    fn motion(&mut self, x: i32, y: i32) -> Action {
        if self.popups.is_open() {
            return self.with_menus(|popups, ctx| popups.motion(x, y, ctx));
        }
        if let Some(grab) = self.slider {
            let well = self.furniture.rect(Part::VWell);
            let extent = self.extent();
            let offset = furniture::offset_at(well, extent, true, y - grab);
            return self.scroll_by(offset - extent.offset);
        }
        if let Some(drag) = &mut self.drag {
            drag.at = (x, y);
            drag.shift = self.shift;
            return Action::Redraw;
        }
        let Some(p) = self.pressed else {
            return Action::None;
        };
        if (x - p.x).abs().max((y - p.y).abs()) < DRAG_START {
            return Action::None;
        }
        self.pressed = None;
        self.drag = Some(Drag {
            from: (p.x, p.y),
            at: (x, y),
            shift: self.shift,
        });
        Action::Redraw
    }

    /// Ends a drag: let go on a directory icon here, the selection goes
    /// in; let go elsewhere, another window has taken it (see
    /// [`Filer::drop_from`]) or nothing happens.
    fn release(&mut self) -> Action {
        self.slider = None;
        self.pressed = None;
        let Some(drag) = self.drag.take() else {
            return Action::None;
        };
        let (x, y) = drag.at;
        if !self.work_rect().contains(x, y) {
            return Action::Redraw;
        }
        match self.item_at(x, y) {
            Some(i) if self.items[i].dir && !self.selected[i] => {
                let into = self.dir.join(&self.items[i].name);
                let paths = self.selected_paths();
                self.transfer(&paths, &into, drag.shift);
                Action::Redraw
            }
            _ => Action::Redraw,
        }
    }

    /// Icons dragged out of `from`, another Filer window, let go at `x`,
    /// `y` here: into the directory icon there, else into this window's
    /// directory.
    pub fn drop_from(&mut self, from: &mut Filer, x: i32, y: i32) -> Action {
        let Some(drag) = from.drag else {
            return Action::None;
        };
        let into = match self.item_at(x, y) {
            Some(i) if self.items[i].dir => self.dir.join(&self.items[i].name),
            _ => self.dir.clone(),
        };
        let paths = from.selected_paths();
        if paths.iter().all(|p| p.parent() == Some(into.as_path())) {
            return Action::None;
        }
        self.transfer(&paths, &into, drag.shift);
        if drag.shift {
            from.refresh();
        }
        Action::Redraw
    }

    fn key(&mut self, stroke: Stroke) -> Action {
        if self.popups.is_open() && stroke == Stroke::plain(Key::Escape) {
            self.popups.close();
            return Action::Redraw;
        }
        if self.prompt.is_some() {
            return self.prompt_key(stroke);
        }
        if stroke == Stroke::plain(Key::Escape) && self.drag.take().is_some() {
            return Action::Redraw;
        }
        let config = Rc::clone(&self.config);
        match config.keys.get(&stroke) {
            Some(calls) => self.run(calls),
            None => Action::None,
        }
    }

    /// Shift held or let go: a drag moves while it is held.
    pub fn modifiers(&mut self, shift: bool) -> Action {
        self.shift = shift;
        match &mut self.drag {
            Some(drag) if drag.shift != shift => {
                drag.shift = shift;
                Action::Redraw
            }
            _ => Action::None,
        }
    }

    /// Runs the popups with a menu context, then acts on what they report.
    fn with_menus(&mut self, act: impl FnOnce(&mut Popups, &MenuContext) -> MenuEvent) -> Action {
        let mut popups = std::mem::take(&mut self.popups);
        let config = Rc::clone(&self.config);
        let event = act(&mut popups, &self.menu_context(&config));
        let action = match event {
            MenuEvent::None => Action::None,
            MenuEvent::Redraw => Action::Redraw,
            MenuEvent::Run { calls, keep_open } => {
                let action = Action::Redraw.and(self.run(&calls));
                if keep_open {
                    popups.refresh(&self.menu_context(&config));
                }
                action
            }
        };
        self.popups = popups;
        action
    }

    fn menu_context<'a>(&'a self, config: &'a Config) -> MenuContext<'a> {
        MenuContext {
            menus: &config.menus,
            host: self,
            font: &config.font,
            bounds: Rect::new(0, 0, self.furniture.w, self.furniture.h),
        }
    }

    fn say(&mut self, msg: impl Into<String>) -> Action {
        self.message = Some(msg.into());
        self.unlisted = false;
        Action::Redraw
    }

    /// Input while the delete box is open; `None` when it is not.
    fn deleting_input(&mut self, input: Input) -> Option<Action> {
        if matches!(input, Input::Resize { .. } | Input::Focus(_)) {
            return None;
        }
        let dialog = self.deleting.as_mut()?;
        let bounds = Rect::new(0, 0, self.furniture.w, self.furniture.h);
        Some(match dialog.handle(input, bounds, &self.config.font) {
            DialogEvent::None => Action::None,
            DialogEvent::Redraw => Action::Redraw,
            DialogEvent::Chosen(delete) => {
                self.deleting = None;
                if delete {
                    self.delete_selected();
                }
                Action::Redraw
            }
        })
    }

    // Geometry.

    fn status_rect(&self) -> Rect {
        let i = self.furniture.work_inner();
        let h = self.config.font.height + 4;
        Rect::new(i.x, i.bottom() - h, i.w, h)
    }

    /// Where the icons are: the window's work area above the status line.
    fn work_rect(&self) -> Rect {
        let i = self.furniture.work_inner();
        Rect::new(i.x, i.y, i.w, i.h - self.status_rect().h)
    }

    fn grid(&self) -> Grid {
        let font = &self.config.font;
        Grid::new(self.display, self.work_rect().w, font.width, font.height)
    }

    /// The item whose cell has the window point `x`, `y`.
    fn item_at(&self, x: i32, y: i32) -> Option<usize> {
        let r = self.work_rect();
        if !r.contains(x, y) {
            return None;
        }
        self.grid()
            .at(x - r.x, y - r.y + self.scroll, self.items.len())
    }

    // Scrolling.

    fn extent(&self) -> Extent {
        Extent {
            total: self.grid().height(self.items.len()),
            visible: self.work_rect().h,
            offset: self.scroll,
        }
    }

    fn scroll_by(&mut self, dy: i32) -> Action {
        let before = self.scroll;
        self.scroll += dy;
        self.clamp_scroll();
        if self.scroll == before {
            Action::None
        } else {
            Action::Redraw
        }
    }

    fn clamp_scroll(&mut self) {
        let e = self.extent();
        self.scroll = self.scroll.clamp(0, (e.total - e.visible).max(0));
    }

    fn well_press(&mut self, y: i32, reverse: i32) -> Action {
        let well = self.furniture.rect(Part::VWell);
        let s = furniture::slider(well, self.extent(), true);
        if s.contains(s.x, y) {
            self.slider = Some(y - s.y);
            return Action::None;
        }
        let dir = if y < s.y { -1 } else { 1 } * reverse;
        self.scroll_by(dir * self.work_rect().h)
    }

    // Drawing.

    /// Draws the whole window.
    pub fn draw(&self, canvas: &mut Canvas) {
        let config = Rc::clone(&self.config);
        self.draw_items(canvas);
        self.draw_drag(canvas);
        self.draw_status(canvas);
        let title = self.title();
        furniture::draw(
            canvas,
            &self.furniture,
            &config.font,
            &Furniture {
                title: &title,
                focused: self.focused,
                vertical: self.extent(),
                horizontal: Extent {
                    total: 1,
                    visible: 1,
                    offset: 0,
                },
            },
        );
        self.popups.draw(canvas, &config.font);
        let bounds = Rect::new(0, 0, self.furniture.w, self.furniture.h);
        if let Some(dialog) = &self.deleting {
            dialog.draw(canvas, bounds, &config.font);
        }
        self.info.draw(canvas, bounds, &config.font);
    }

    /// The icons in view; what spills over the edges the status line and
    /// the furniture, drawn later, cover.
    fn draw_items(&self, canvas: &mut Canvas) {
        let r = self.work_rect();
        canvas.fill(r, GREY1);
        let font = &self.config.font;
        let grid = self.grid();
        let chars = grid.name_chars(font.width);
        for (i, item) in self.items.iter().enumerate() {
            let cell = grid.cell(i);
            let cell = Rect::new(r.x + cell.x, r.y + cell.y - self.scroll, cell.w, cell.h);
            if cell.bottom() <= r.y || cell.y >= r.bottom() {
                continue;
            }
            let (icon, (nx, ny)) = grid.icon_and_name(cell, font.height);
            icons::draw(canvas, icon, item, font);
            let name = listing::fit(&item.name, chars);
            let width = font.str_width(&name);
            let nx = match self.display {
                Display::Large => nx + (cell.w - width) / 2,
                Display::Small => nx,
            };
            let (fg, bg) = if self.selected[i] {
                (WHITE, Some(BLACK))
            } else {
                (BLACK, None)
            };
            if let Some(bg) = bg {
                canvas.fill(Rect::new(nx - 2, ny, width + 4, font.height), bg);
                canvas.frame(icon.inset(-1), GREY6);
            }
            font.draw_str(canvas, nx, ny, &name, fg);
        }
    }

    /// The selected icons' cells, dashed, where the drag has taken them.
    fn draw_drag(&self, canvas: &mut Canvas) {
        let Some(drag) = self.drag else {
            return;
        };
        let r = self.work_rect();
        let (dx, dy) = (drag.at.0 - drag.from.0, drag.at.1 - drag.from.1);
        let grid = self.grid();
        for i in (0..self.items.len()).filter(|&i| self.selected[i]) {
            let cell = grid.cell(i);
            let (x, y) = (r.x + cell.x + dx, r.y + cell.y - self.scroll + dy);
            let outline = Rect::new(x, y, cell.w, cell.h).intersect(&r);
            if outline.is_empty() {
                continue;
            }
            canvas.dashed_hline(outline.x, outline.y, outline.w, 2, GREY6);
            canvas.dashed_hline(outline.x, outline.bottom() - 1, outline.w, 2, GREY6);
        }
    }

    fn draw_status(&self, canvas: &mut Canvas) {
        let r = self.status_rect();
        canvas.fill(r, GREY1);
        canvas.fill(Rect::new(r.x, r.y, r.w, 1), GREY4);
        let config = Rc::clone(&self.config);
        let font = &config.font;
        let (x, y) = (r.x + 4, r.y + 3);
        if let (Some(p), Some(field)) = (&self.prompt, self.prompt_field()) {
            font.draw_str(canvas, x, y, &p.label(), BLACK);
            p.text.draw(canvas, field, font, true);
            return;
        }
        let text = self
            .popups
            .hover_help(&self.menu_context(&config))
            .or_else(|| self.message.clone())
            .unwrap_or_else(|| self.hint());
        font.draw_str(canvas, x, y, &text, BLACK);
    }

    /// How many objects there are, how many selected, and what a drag
    /// does.
    fn hint(&self) -> String {
        let chosen = self.selected.iter().filter(|s| **s).count();
        match (self.drag, &self.uploading, self.unfinished.first()) {
            (Some(drag), _, _) if drag.shift => format!("Moving {chosen}: let go on a directory"),
            (Some(_), _, _) => format!("Copying {chosen}: let go on a directory, Shift moves"),
            (None, Some((name, done, total)), _) => {
                format!("Uploading {name}: {}", ops::progress(*done, *total))
            }
            (None, None, Some(u)) => format!(
                "{}: {} there; Upload... it again to continue",
                u.name,
                ops::progress(u.uploaded, u.size)
            ),
            (None, None, None) if chosen > 0 => {
                format!("{} objects, {chosen} selected", self.items.len())
            }
            (None, None, None) => format!("{} objects", self.items.len()),
        }
    }
}

/// The Filer as one of the windows [`wimp::frontend::run`] shows.
impl wimp::app::View for Filer {
    fn handle(&mut self, input: Input) -> Action {
        Filer::handle(self, input)
    }

    fn draw(&self, canvas: &mut Canvas) {
        Filer::draw(self, canvas);
    }

    fn title(&self) -> String {
        Filer::title(self)
    }

    fn report(&mut self, message: String) {
        Filer::report(self, message);
    }

    fn modifiers(&mut self, shift: bool, _ctrl: bool) -> Action {
        Filer::modifiers(self, shift)
    }

    /// A window on [`Filer::START`].
    fn new_window(&mut self) -> Option<Filer> {
        Some(Filer::new(
            PathBuf::from(Filer::START),
            Rc::clone(&self.config),
        ))
    }

    /// A directory handed over opens in a new window; files are for other
    /// applications.
    fn open_file(&mut self, path: &Path) -> Action {
        if !wimp::store::is_dir(path) {
            return Action::None;
        }
        Action::Open(Box::new(Filer::new(
            path.to_owned(),
            Rc::clone(&self.config),
        )))
    }

    fn drop_from(&mut self, from: &mut Filer, x: i32, y: i32) -> Action {
        Filer::drop_from(self, from, x, y)
    }

    fn files_arrived(&mut self, dir: &Path) -> Action {
        if dir != self.dir {
            return Action::None;
        }
        self.uploading = None;
        self.refresh();
        Action::Redraw
    }

    fn uploading(&mut self, path: &Path, done: u64, total: u64) -> Action {
        let (Some(dir), Some(name)) = (path.parent(), path.file_name()) else {
            return Action::None;
        };
        if dir != self.dir {
            return Action::None;
        }
        self.uploading = Some((name.to_string_lossy().into_owned(), done, total));
        Action::Redraw
    }

    fn snapshot(&self) -> Option<Vec<u8>> {
        Some(self.snapshot_text().into_bytes())
    }

    /// The other window's directory and display, listed here.
    fn absorb(&mut self, snapshot: &[u8]) -> bool {
        let Some(theirs) = Filer::restore(snapshot, Rc::clone(&self.config)) else {
            return false;
        };
        if theirs.snapshot_text() != self.snapshot_text() {
            *self = Filer {
                furniture: self.furniture,
                focused: self.focused,
                ..theirs
            };
        }
        true
    }
}

#[cfg(test)]
mod tests;
