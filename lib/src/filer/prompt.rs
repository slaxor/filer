// SPDX-License-Identifier: GPL-3.0-only
//! The status line as a prompt: names for a new directory, a rename or
//! a copy, typed into a text field after the question.

use wimp::canvas::Rect;
use wimp::field::TextField;
use wimp::keymap::{Key, Stroke};

use super::{Action, Filer};

/// What the prompt asks for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Ask {
    NewDir,
    /// A new name for this item.
    Rename(usize),
    /// The name of a copy of this item.
    Copy(usize),
    /// The selected files' new type.
    SetType,
}

/// A question in the status line and the answer typed so far.
pub(super) struct Prompt {
    ask: Ask,
    pub(super) text: TextField,
}

impl Prompt {
    pub(super) fn label(&self) -> String {
        match self.ask {
            Ask::NewDir => "New directory: ".into(),
            Ask::Rename(_) => "Rename to: ".into(),
            Ask::Copy(_) => "Copy as: ".into(),
            Ask::SetType => "Type (Text, DrawFile, &xxx...): ".into(),
        }
    }
}

impl Filer {
    pub(super) fn ask(&mut self, ask: Ask, initial: &str) -> Action {
        self.prompt = Some(Prompt {
            ask,
            text: TextField::new(initial),
        });
        Action::Redraw
    }

    pub(super) fn prompt_key(&mut self, stroke: Stroke) -> Action {
        let Some(prompt) = &mut self.prompt else {
            return Action::None;
        };
        match stroke.key {
            Key::Escape => self.prompt = None,
            Key::Return => {
                let Prompt { ask, text } = self.prompt.take().expect("checked above");
                return self.answer(ask, text.text());
            }
            _ if prompt.text.key(stroke) => {}
            _ => return Action::None,
        }
        Action::Redraw
    }

    /// Where the prompt's text field is in the status line, when there
    /// is a prompt.
    pub(super) fn prompt_field(&self) -> Option<Rect> {
        let prompt = self.prompt.as_ref()?;
        let r = self.status_rect();
        let x = r.x + 4 + self.config.font.str_width(&prompt.label());
        Some(Rect::new(x, r.y + 1, (r.right() - x - 4).max(0), r.h - 1))
    }

    pub(super) fn prompt_click(&mut self, x: i32, field: Rect) -> Action {
        let font = &self.config.font;
        if let Some(prompt) = &mut self.prompt {
            prompt.text.click(x, field, font);
        }
        Action::Redraw
    }

    fn answer(&mut self, ask: Ask, text: &str) -> Action {
        match ask {
            Ask::NewDir => self.new_dir(text),
            Ask::Rename(i) => self.rename(i, text),
            Ask::Copy(i) => self.copy_as(i, text),
            Ask::SetType => self.set_type(text),
        }
    }
}
