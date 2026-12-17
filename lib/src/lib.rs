// SPDX-License-Identifier: GPL-3.0-only
//! filer: a file manager in the manner of the RISC OS Filer, on wimp. A
//! [`filer::Filer`] window shows a directory as icons; [`runs`] says
//! which application opens which file.

pub mod config;
pub mod filer;
pub mod icons;
pub mod listing;
pub mod runs;
