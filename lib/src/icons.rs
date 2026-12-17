// SPDX-License-Identifier: GPL-3.0-only
//! The icons, drawn rather than loaded: a folder for a directory, a page
//! for a file, its band coloured by kind and, large, the kind written on.

use wimp::canvas::{Canvas, Rect};
use wimp::font::Font;
use wimp::palette::{BLACK, CREAM, GREEN, GREY3, GREY6, LIGHT_BLUE, ORANGE, RED, WHITE, YELLOW};

use crate::listing::Item;

/// Band colours by kind; other files get grey.
const BANDS: [(&str, u32); 8] = [
    ("aff", LIGHT_BLUE),
    ("ly", GREEN),
    ("fff", WHITE),
    ("txt", WHITE),
    ("pdf", RED),
    ("svg", ORANGE),
    ("png", ORANGE),
    ("810", YELLOW),
];

/// The colour of a file's band.
pub fn band(kind: &str) -> u32 {
    BANDS
        .iter()
        .find(|(k, _)| *k == kind)
        .map_or(GREY3, |(_, colour)| *colour)
}

/// Draws `item`'s icon in the square `r`; the kind is written on large
/// ones, in `font`.
pub fn draw(canvas: &mut Canvas, r: Rect, item: &Item, font: &Font) {
    if item.dir {
        folder(canvas, r);
    } else {
        page(canvas, r, &item.kind(), font);
    }
}

fn folder(canvas: &mut Canvas, r: Rect) {
    let tab = Rect::new(r.x + 1, r.y + r.h / 6, r.w / 2, r.h / 6 + 1);
    let body = Rect::new(
        r.x + 1,
        tab.bottom() - 1,
        r.w - 2,
        r.h - tab.bottom() + r.y - r.h / 8,
    );
    canvas.fill(tab, CREAM);
    canvas.frame(tab, GREY6);
    canvas.fill(body, ORANGE);
    canvas.frame(body, GREY6);
}

fn page(canvas: &mut Canvas, r: Rect, kind: &str, font: &Font) {
    let w = r.w * 3 / 4;
    let sheet = Rect::new(r.x + (r.w - w) / 2, r.y, w, r.h);
    canvas.fill(sheet, WHITE);
    let band_h = (r.h / 3).max(3);
    let strip = Rect::new(sheet.x, sheet.bottom() - band_h, sheet.w, band_h);
    canvas.fill(strip, band(kind));
    canvas.frame(sheet, BLACK);
    let label: String = kind.chars().take(3).collect();
    let label_w = font.str_width(&label);
    if !label.is_empty() && label_w + 2 <= sheet.w && font.height + 2 <= sheet.h - band_h {
        let x = sheet.x + (sheet.w - label_w) / 2;
        font.draw_str(canvas, x, sheet.y + 3, &label, BLACK);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn drawn(item: &Item, size: i32) -> Vec<u32> {
        let side = u32::try_from(size).expect("positive");
        let mut px = vec![0x123456; (side * side) as usize];
        let mut canvas = Canvas::new(&mut px, side, side);
        draw(
            &mut canvas,
            Rect::new(0, 0, size, size),
            item,
            &Font::spleen(),
        );
        px
    }

    #[test]
    fn directories_and_files_look_different() {
        let cases = [
            ("Music", true, ORANGE),
            ("logo,aff", false, LIGHT_BLUE),
            ("ode.ly", false, GREEN),
            ("photo.jpeg", false, GREY3),
        ];
        for (name, dir, colour) in cases {
            let item = Item {
                name: name.into(),
                dir,
            };
            for size in [16, 32] {
                assert!(drawn(&item, size).contains(&colour), "{name} at {size}");
            }
        }
    }
}
