//! X4MP_COURSE_STAYS (default `2`, `stations`): a player's ship on autopilot keeps its way to another ship as long as
//! that one is in the sector the way was laid to.
//!
//! X4 keeps with a way to a ship where that ship was as the way was laid. In each full update of a pilot it asks how
//! far the way's end is from there now. Over 50 km, and the pilot over 50 km from it too, and the whole way is thrown
//! away; the script hears that its target is no good, and the autopilot of a player's ship switches itself off when
//! it hears that twice within a second. For a very large ship the script lays the way to a place up to 100 km beside
//! the target, a place that turns with it. So the target has only to turn, or to fly on for a while, and the
//! autopilot is off, far from where it was sent.
//!
//! Here X4 is not asked about that distance while the target is in the sector the way was laid to: the way ends at
//! the target, wherever that one is. All else X4 looks at stays its own: whether the target is there still, and the
//! distance once the target is in another sector. Only a ship with a player at the controls is meant (any player's,
//! on every client): a pilot of X4's has a new way from its script in the next moment.
//!
//! Not where sectors have owners: there the owners' own rule stands at this place, for every ship
//! (`perf::sector_owner::lead_on`). Which of the two is decided by the session's settings alone, never by the step.
//!
//! 0: X4's own; 1: X4's own, and what it did is counted; 2: ours. The same value on every client. A client that
//! cannot put it in ends the session (`stations::refused`).
//! History: docs/native/history/course_stays.md
mod look;

use core::ffi::CStr;
use core::sync::atomic::{AtomicU32, Ordering::Relaxed};

use x4::data::navigation_agent;
use x4::facts::{self, SiteKind};
use x4::hook::Code;
use x4::patch::{self, CodePage, Site};
use x4::{Cell, Row, gate, image};

use crate::perf::{sector_owner, switches};

/// The switch.
const SWITCH: &CStr = c"X4MP_COURSE_STAYS";
/// The switch not read yet.
const UNREAD: u32 = u32::MAX;
/// X4's look, counted.
const COUNT: u32 = 1;
/// Ours.
const ON: u32 = 2;

/// What X4's look at a way's points begins with (`mov [rsp+10h], rdx`).
const HEAD: [u8; 5] = [0x48, 0x89, 0x54, 0x24, 0x10];
/// Where it begins. The call in the update of an agent is none of ours: the world hash sums that function's bytes.
static ENTRY: facts::Site =
    facts::Site::new(navigation_agent::function::CHECK_PATH_TARGETS.rva, &HEAD, None, 0, SiteKind::Entry, 0);

/// A jump to ours and the way back into X4's.
type Page = CodePage<4096>;
/// The way back's place in it.
const BACK: u32 = 64;

/// The switch, read once.
static SWITCHED: AtomicU32 = AtomicU32::new(UNREAD);
/// 0: not tried in this session; 1: ours; 2: refused, or something was changed since.
static ARMED: AtomicU32 = AtomicU32::new(0);
/// The entry in X4's code.
static SITE: Site = Site::new();
/// The page, made once a game.
static PAGE: Cell<Option<Page>> = Cell::new(None);
/// X4's own look, behind our jump.
static X4S_OWN: Cell<Option<look::Look>> = Cell::new(None);

/// The switch's value for its text; unset (no build of ours: the native Linux X4) is X4's own.
fn read(text: &[u8]) -> u32 {
    match text {
        b"1" => COUNT,
        b"2" => ON,
        _ => 0,
    }
}

/// What stands here: the switch's value, or nothing of ours where the owners' rule stands.
fn stands(switch: u32, are_owned: bool) -> u32 {
    if are_owned { 0 } else { switch }
}

/// What stands here in this session.
fn mode() -> u32 {
    stands(switched(), sector_owner::requested())
}

/// The switch.
fn switched() -> u32 {
    let known = SWITCHED.load(Relaxed);
    if known != UNREAD {
        return known;
    }
    let mut text = [0; 8];
    let length = switches::setting(SWITCH, &mut text) as usize;
    let value = read(text.get(..length).unwrap_or(&[]));
    SWITCHED.store(value, Relaxed);
    value
}

/// A session runs. Everywhere else X4's look is X4's.
fn in_step() -> bool {
    gate::active() && gate::boot_phase() == 3 && gate::tick() != 0
}

/// A step begins (frame thread, no pathing pass runs): X4's look is ours before the first way can be looked at, and
/// still ours later.
pub(crate) fn step_begin() {
    match ARMED.load(Relaxed) {
        0 if mode() != 0 => {
            look::forget();
            ARMED.store(if arm() { 1 } else { 2 }, Relaxed);
        }
        1 if !SITE.owned() => ARMED.store(2, Relaxed),
        _ => {}
    }
}

/// This client could not take the place of X4's look, or lost it: the others go on with ours.
pub(crate) fn refused() -> bool {
    mode() == ON && ARMED.load(Relaxed) == 2
}

/// The page is written, and the entry points at it.
fn prepare() -> Option<Page> {
    if !image::mapped(ENTRY.rva) || !look::ready() {
        return None;
    }
    let aim = |page: Page| {
        SITE.aim_entry(&ENTRY, c"course_stays", page.address_at(0));
        SITE.aimed()
    };
    let page = PAGE.get().or_else(|| Page::near(&ENTRY, aim))?;
    PAGE.set(Some(page));
    let back = image::address(ENTRY.rva).offset(HEAD.len());
    let code = Code::of(look::on_look as look::Look);
    let written = page.write(|writer| writer.jump(0, code) && writer.trampoline(BACK, &HEAD, back));
    X4S_OWN.set(page.address_at(BACK).and_then(|own| own.as_c_fn::<look::Look>()));
    (written && X4S_OWN.get().is_some() && aim(page)).then_some(page)
}

/// The entry ours, or X4's again, with every other thread standing still.
fn swap(on: bool) -> bool {
    if SITE.installed() == on {
        return true;
    }
    let Some(frozen) = patch::freeze() else { return false };
    let done = if on { SITE.install() } else { SITE.restore() };
    frozen.thaw();
    done
}

/// The entry is ours; or false, and it is X4's.
fn arm() -> bool {
    SITE.installed() || (prepare().is_some() && swap(true))
}

/// At the gate's stop.
pub(crate) fn restore() -> bool {
    ARMED.store(0, Relaxed);
    swap(false)
}

/// The status row's fields: `cs_armed` 1 ours, 2 refused; then `look`'s.
pub(crate) fn fields(row: &mut Row<'_>) {
    if mode() == 0 {
        return;
    }
    row.uint("cs_mode", mode()).uint("cs_armed", ARMED.load(Relaxed));
    look::fields(row);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Its three values, and nothing for any other text.
    #[test]
    fn the_switch_has_three_values() {
        assert_eq!([&b""[..], b"0", b"1", b"2", b"3", b"22"].map(read), [0, 0, COUNT, ON, 0, 0]);
    }

    /// One place in X4, two rules: never both.
    #[test]
    fn the_owners_rule_and_this_one_are_never_both_in() {
        assert_eq!([0, COUNT, ON].map(|switch| stands(switch, false)), [0, COUNT, ON]);
        assert_eq!([0, COUNT, ON].map(|switch| stands(switch, true)), [0, 0, 0]);
    }
}
