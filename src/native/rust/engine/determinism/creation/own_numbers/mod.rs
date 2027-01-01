//! X4MP_LOOK_NUMBERS (default `1`, `perf::stations`): what a page or the picture makes takes no number that all PCs share.
//!
//! X4 numbers its orders, trade offers, building tasks and boardings from one list (and its accounts from another one of
//! the same kind): a queue of free numbers, the first of which is given out, and to whose end a number goes back. The
//! simulation orders by these numbers: a script's table with offers as keys stands in their order, and a trader whose
//! home lacks two wares alike takes the one with the lower number first. The page 'Exchange wares' between two own ships
//! made its offers from the same list, on the PC of the player who opened it alone. From then on every new order and
//! offer had another number there, and 300,000 steps later a trader bought something else.
//!
//! Two things, both at X4's own doors (`doors`):
//! - A number wanted by a page or the picture (`doors::is_look`) comes from this PC's own bank of the same list (`bank`),
//!   whoever asks, and goes back to it, whoever gives it back: the number says whose it is.
//! - X4 keeps ONE list of exchange offers for ONE pair of ships, until another pair is asked for. The page asks it, and
//!   so does the apply of a confirmed exchange, on every PC. So a page has a list of its own (`exchange`): the one of the
//!   applies is made by applies only, the same on every PC. It is in no save: who joins a running session begins with an
//!   empty one, where the others can still have the last pair's, unless `evened` ends those.
//!
//! And when somebody joins a running session, the list of orders is made the same on every PC (`evened`, `filed`).
//!
//! The same doors ask whether an owned sector's work wants the number (`perf::sector_owner::numbers`): it takes from the
//! same bank, and what is given back while sectors have owners is laid aside there until every PC has told it.
//!
//! What stays shared and is still taken or given back by a look is counted and named (`watch`): nobody should. The value
//! `0` leaves X4's way and counts all the same. The same value on every PC; one that cannot put it in ends the session
//! (`stations::refused`).
//! History: docs/native/history/own_numbers.md
pub(crate) mod bank;
pub(crate) mod doors;
mod evened;
mod exchange;
mod filed;
#[cfg(test)]
mod filed_tests;
#[cfg(test)]
mod tests;
mod watch;

use core::ffi::CStr;
use core::sync::atomic::{AtomicU32, Ordering::Relaxed};

use x4::Row;
use x4::lua::Lua;

use crate::perf::{sector_owner, switches};

/// The switch.
const SWITCH: &CStr = c"X4MP_LOOK_NUMBERS";
/// The switch not read yet.
const UNREAD: u32 = u32::MAX;
/// Room for a row: the words of two lists, and twelve who took or gave back.
const STATUS_BYTES: usize = 3072;

/// The switch, read once.
static SWITCHED: AtomicU32 = AtomicU32::new(UNREAD);
/// 0: not tried in this session; 1: the doors are ours; 2: refused.
static ARMED: AtomicU32 = AtomicU32::new(0);

/// Looks take own numbers; else they are counted only.
fn is_on() -> bool {
    let known = SWITCHED.load(Relaxed);
    if known != UNREAD {
        return known != 0;
    }
    let mut text = [0; 8];
    let length = switches::setting(SWITCH, &mut text) as usize;
    let on = text.get(..length) == Some(&b"1"[..]);
    SWITCHED.store(on.into(), Relaxed);
    on
}

/// Without the doors this PC would part from the others: looks take own numbers, or owned sectors do.
fn is_wanted() -> bool {
    is_on() || sector_owner::requested()
}

/// X4's code is as known and our page is there: asked at the session's arm.
pub(crate) fn prepared() -> bool {
    !is_wanted() || doors::prepared()
}

/// A step begins (frame thread): before the first one X4's doors become ours.
pub(crate) fn step_begin() {
    if ARMED.load(Relaxed) == 0 {
        watch::forget();
        super::named_numbers::forget();
        let taken = doors::prepared() && doors::put_in(true);
        ARMED.store(if taken { 1 } else { 2 }, Relaxed);
    }
}

/// This PC could not take the doors: its pages would part it from the others without a word.
pub(crate) fn refused() -> bool {
    is_wanted() && ARMED.load(Relaxed) == 2
}

/// At the gate's stop: X4's code as it was, and nothing of ours in its lists.
pub(crate) fn restore() -> bool {
    let ok = evened::restore();
    if ARMED.swap(0, Relaxed) != 1 {
        return ok;
    }
    doors::leave();
    doors::put_in(false) && ok
}

/// What the check of every step has of the shared lists while sectors have owners: `/` and the next free number, for each. One
/// number more on one PC parts all that is made behind it, and nothing said so before a record about it was refused. MEASURED in
/// the games of kits 0495 to 0512, by the row IDMAPS every 60 steps: hl12-loop parted at 12,197 and heard of it at 12,225;
/// near11-calloff had 29 numbers more on one PC at 4,220 and heard nothing before its Resync at 4,274. In the games in step the
/// two were alike in every row, behind late joins too. With sector loading alone they are not (ss-load-10: from step 500 on), so there it has no say.
pub(crate) fn step_word(row: &mut Row<'_>) {
    if sector_owner::requested() {
        for head in watch::heads() {
            row.append_text("/").append_hex(head);
        }
    }
}

/// The row NUMBER_STORE (`gate.created_identities_status(1)`).
pub(crate) fn lua_status(lua: &mut Lua) -> i32 {
    let mut out = [0u8; STATUS_BYTES];
    lua.push_status_text(c"number_store_status", &mut out, |row| {
        fields(row);
        row.end()
    });
    1
}

/// `on` 1: looks take own numbers, 0: they are counted; `armed` 1: the doors are ours.
fn fields(row: &mut Row<'_>) {
    row.uint("on", is_on().into()).uint("armed", ARMED.load(Relaxed));
    doors::fields(row);
    watch::fields(row);
    super::named_numbers::fields(row);
    super::dead_objects::fields(row);
    crate::determinism::flight::rope_state::fields(row);
}
