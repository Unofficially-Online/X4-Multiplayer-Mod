//! Radar walk: the radar scan's search for its objects, the same answer in less time. Our copy of X4's walk
//! over a zone's published children fetches the next children ahead and asks X4's own filters in the same
//! order. The pins, the own page, the call site's swap, its check and restore are a kept C part (c_kept*.h).
//! C: determinism/scripts/radar/radar_walk.h; card RESHAPE/inventory/port/cards/determinism-scripts-radar-radar_walk.md.
mod bank_read;
mod c_api;
mod children_find;
mod lean;
mod lua_export;
mod scan_find;
mod state;
mod status_write;
mod types;
mod warm;
mod x4_needs;

pub(crate) use lean::pass_begins;
