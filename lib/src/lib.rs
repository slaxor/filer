// SPDX-License-Identifier: GPL-3.0-only
//! rsfiler: a file manager with icons and spatial windows, on wimp. A
//! [`filer::Filer`] window shows a directory as icons; [`runs`] says
//! which application opens which file.

pub mod config;
pub mod filer;
pub mod listing;
pub mod runs;
