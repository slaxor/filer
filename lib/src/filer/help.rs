// SPDX-License-Identifier: GPL-3.0-only
//! Help text for `--help`: the mouse, keys and every command.

use std::fmt::Write;

use super::commands::COMMANDS;
use crate::config::Config;

const MOUSE: &str = "\
Mouse, as in the RISC OS Filer:
  Select      pick an icon alone; between icons, pick none
  Adjust      add an icon to the selection or take it away
  double      open: a directory in this window, a file in its application
  Shift double  open a directory in a new window
  drag        copy the selection into a directory icon or another window
  Shift drag  move it there instead
  Menu        the window menu
Which application opens which file: ~/.config/filer/runs
";

/// The help text for `config`.
pub fn text(config: &Config) -> String {
    let mut out = String::from(MOUSE);
    out.push_str("\nKeys:\n");
    for (stroke, calls) in config.keys.bindings() {
        let calls = wimp::command::render(calls);
        writeln!(out, "  {:<10} {calls}", stroke.to_string()).expect("writing to a String");
    }
    out.push_str("\nCommands (keys and menus files in ~/.config/filer):\n");
    for c in COMMANDS {
        writeln!(out, "  {:<15} {}", c.name, c.help).expect("writing to a String");
    }
    out
}
