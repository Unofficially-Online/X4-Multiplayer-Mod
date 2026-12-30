//! X4MP_OWN_LOOK (default `1`): whoever gets up or sits down turns his own camera's look back, nobody else's.
//!
//! X4 ends every stand-up and every sit-down with its cockpit key's reset: the look round, the place and distance of an
//! outside view, and the zoom go back to their start. Alone that is the one player's camera. In a session both run on
//! every PC for every player, and the camera there is that PC's: each change of anybody's seat threw everybody's outside
//! view back.
//!
//! Both calls go through `reset`. It is X4's own when the slot whose scope is open (none: slot 1) is this client's; for
//! another player only his own zoom goes to 1, as X4 does it on every PC. The key's call is not touched.
//!
//! Display only. HEAD_OWN row, on every PC: `own_look=on/own/held/why`: resets of this client's own player, resets of
//! others that were held.
//! History: docs/native/history/head_own.md
use core::ffi::CStr;
use core::sync::atomic::Ordering::Relaxed;

use x4::data::{camera, player, universe};
use x4::facts;
use x4::hook::Code;
use x4::patch::{Site, Stub};
use x4::{AtomicI64, CText, Cell, Flag, Row};

use super::c_api;
use super::owners_resolve::own;
use crate::perf::switches;

/// The switch.
const SWITCH: &CStr = c"X4MP_OWN_LOOK";
/// Our jump's bytes.
const PAGE: usize = 4096;
/// X4's two calls: the stand-up's, the sit-down's.
const CALLS: [&facts::Site; 2] = [
    &player::proposed::site::STAND_UP_LOOK_RESET_CALL,
    &player::proposed::site::ENTER_CONTROL_POSITION_LOOK_RESET_CALL,
];
/// X4 takes a zoom this near to 1 for none.
const NO_ZOOM: f32 = 1e-4;

/// X4's reset: nothing in, nothing out.
type Reset = extern "C" fn();

/// The calls, patched.
static SITES: [Site; 2] = [const { Site::new() }; 2];
/// Their jump (kept across sessions).
static STUB: Cell<Option<Stub<PAGE>>> = Cell::new(None);
/// Tried in this session.
static TRIED: Flag = Flag::new(false);
/// Both calls are ours.
static ON: Flag = Flag::new(false);
/// Why X4's calls stay; "-": they are ours.
static WHY: Cell<CText> = Cell::new(CText::of(c"start"));
/// Resets of this client's own player.
static OWN: AtomicI64 = AtomicI64::new(0);
/// Resets of others, held.
static HELD: AtomicI64 = AtomicI64::new(0);

/// Every frame, once a session, at the first tick: other modules look at X4's bytes there when they arm.
pub fn arm() {
    if TRIED.is_set() || c_api::stats_issued() == 0 {
        return;
    }
    TRIED.set(true);
    OWN.store(0, Relaxed);
    HELD.store(0, Relaxed);
    let mut text = [0; 2];
    let is_off = switches::setting(SWITCH, &mut text) == 1 && text[0] == b'0';
    let taken = if is_off { Err(c"switch") } else { take() };
    ON.set(taken.is_ok());
    WHY.set(CText::of(taken.err().unwrap_or(c"-")));
}

/// Both calls go to `reset`, or neither and why.
fn take() -> Result<(), &'static CStr> {
    if !x4::pin_ok(&camera::proposed::function::RESET_LOOK) {
        return Err(c"pins");
    }
    let aim = |code: Option<Code>| {
        for (site, call) in SITES.iter().zip(CALLS) {
            site.aim_call(call, c"own_look", code);
        }
    };
    aim(None);
    let code = Code::of(reset as Reset);
    let all_reach = |start| SITES.iter().all(|site| site.reaches(start));
    let stub = STUB.get().or_else(|| Stub::near(CALLS[0], code, all_reach)).ok_or(c"page")?;
    STUB.set(Some(stub));
    aim(Some(stub.code()));
    if !all_reach(stub.code()) {
        return Err(c"reach");
    }
    if !SITES.iter().all(Site::install) {
        restore();
        return Err(c"site");
    }
    Ok(())
}

/// At the gate's stop: X4's calls back.
pub fn restore() {
    TRIED.set(false);
    ON.set(false);
    for site in SITES.iter().filter(|site| site.installed()) {
        site.restore();
    }
}

/// Whether the change of seat is this client's own player's: that of the slot whose scope is open, none: slot 1. A client
/// that does not know its slot yet keeps X4's way.
fn is_own(scope: u32, own: u32) -> bool {
    own == 0 || own == scope.max(1)
}

/// In place of X4's reset at the end of a stand-up or a sit-down.
extern "C" fn reset() {
    if is_own(c_api::scope_slot(), own()) {
        OWN.fetch_add(1, Relaxed);
        let original: Reset = camera::proposed::function::RESET_LOOK.as_c_fn();
        original();
        return;
    }
    HELD.fetch_add(1, Relaxed);
    let world = c_api::universe_now();
    if world.is_null() {
        return;
    }
    if let Some(who) = world.offset(universe::PLAYER.offset).read::<x4::Address>().filter(|at| !at.is_null())
    {
        let zoom = who.offset(player::proposed::ZOOM.offset);
        if zoom.read::<f32>().is_some_and(|now| (now - 1.0).abs() >= NO_ZOOM) {
            zoom.store_plain(1.0f32);
        }
    }
}

/// The HEAD_OWN row's part.
pub fn status(row: &mut Row) {
    row.i64("own_look", i64::from(ON.is_set()));
    for counter in [&OWN, &HELD] {
        row.append_text("/").append_i64(counter.load(Relaxed));
    }
    row.append_text("/").append_ctext(WHY.get());
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Outside every scope it is player 1 who changes his seat; inside, the slot of the scope.
    #[test]
    fn only_the_own_players_seat_turns_the_look_back() {
        assert!(is_own(0, 1) && is_own(1, 1) && is_own(2, 2) && is_own(8, 8));
        assert!(!is_own(0, 2) && !is_own(1, 3) && !is_own(2, 1) && !is_own(3, 2));
        assert!(is_own(0, 0) && is_own(4, 0));
    }

    /// X4's reset is what both calls call.
    #[test]
    fn both_calls_are_calls_of_the_reset() {
        for call in CALLS {
            assert_eq!(call.target, camera::proposed::function::RESET_LOOK.rva);
        }
    }
}
