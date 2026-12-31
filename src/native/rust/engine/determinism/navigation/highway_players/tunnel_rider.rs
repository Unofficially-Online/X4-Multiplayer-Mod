//! X4 fills the tunnel of a superhighway around its rider with ships of its own. A new one comes 10 km before or behind the
//! rider's spot, by its speed, and ends at once where that is outside the tunnel (READING, 0x5f06b0). Whose spot that is X4 asks
//! with a call that names no highway: what steers its one player's ship along a way (0x9fc6f0), wherever that ship is.
//!
//! So the tunnel of a player 2 to 8 was filled around player 1's spot: with player 1 in no tunnel each ship ended in the step it
//! was made in, with player 1 in another one it came to a place far from the rider, and ended when X4 next looked. That rider
//! saw no ships. And with shared sectors the worlds parted. MEASURED (loop3-0549f-c, 3,134): player 3 rode where every PC works,
//! player 1 in a sector of his own PC's; the same new ship stayed on PC 1 and ended at once on PCs 2 and 3.
//!
//! Here it is what steers the ship of the player of THAT highway (`records_find`, as for the fifteen calls of this module's
//! rules), which is the same on every PC. X4's own answer stays where X4's player is aboard a ship there that is not his own (a
//! passenger, or docked in a bigger one). With nobody there it is nothing, and not player 1's ship as for the fifteen: that would
//! be the same fault again in the steps between the rider's leaving and the tunnel's end. X4 then counts from a fixed spot. A
//! client that cannot put it in ends the session (`stations::refused`).
//!
//! `tu_armed`: 1 ours, 2 refused. All others are each PC's own, for not every PC has every tunnel: `tu_asked`: how often X4 asked;
//! `tu_other`: the answer was another than X4's; `tu_else`: and X4's player rode elsewhere then, so that a ship would have come
//! to his spot. Unlike between two PCs it is what parted that game. `tu_none`: nobody rides in that highway any longer.
//! Not covered: the four other calls of 0x9fc6f0 in a scene (0x5eec7e, 0x5eeedf, 0x5ef0a9, 0x5f2233: the tunnel's look at the
//! rider's speed, and where the scene stands) stay X4's. History: docs/native/history/highway_players.md
use core::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};

use x4::facts::{self, SiteKind};
use x4::hook::Code;
use x4::patch::{Site, Stub};
use x4::{Address, Cell, Row, image};

use super::c_api::out_native;
use super::records_find::find_player;
use super::ships_read::{find_highway, find_navigation, is_in_highway};
use super::state::STATE;
use super::types::kind;

/// X4's question. It takes nothing, but rcx still holds the scene that is filled: 0x5f06b0 has it there from its entry on, reads
/// its highway by it (0x5f0700) and jumps or calls next.
type Steers = extern "C" fn(Address) -> Address;

/// The question: what steers X4's player's ship along a way; null: nothing.
const STEERS: u32 = 0x009f_c6f0;
/// Its call as a scene makes a ship.
static CALL: facts::Site = facts::Site::new(0x005f_070e, &[], None, STEERS, SiteKind::Call, 0);
/// Our jump's bytes.
const PAGE: usize = 4096;

/// 0: not tried in this session; 1: ours; 2: refused, or something was changed since.
static ARMED: AtomicU32 = AtomicU32::new(0);
/// The call, patched.
static SITE: Site = Site::new();
/// Its jump (kept across sessions).
static STUB: Cell<Option<Stub<PAGE>>> = Cell::new(None);

/// The counters' names in the status row.
const NAMES: [&str; 4] = ["tu_asked", "tu_other", "tu_else", "tu_none"];
/// Questions.
const ASKED: usize = 0;
/// Answers that are not X4's,
const OTHER: usize = 1;
/// and X4 had one, too.
const ELSE: usize = 2;
/// Nobody rides there.
const NONE: usize = 3;
/// See `NAMES`.
static COUNTS: [AtomicU64; NAMES.len()] = [const { AtomicU64::new(0) }; NAMES.len()];

/// A step begins (frame thread): the call is ours before the first scene can ask, and still ours later.
pub(crate) fn step_begin() {
    match ARMED.load(Relaxed) {
        0 if STATE.installed.is_set() => {
            COUNTS.iter().for_each(|own| own.store(0, Relaxed));
            ARMED.store(if arm() { 1 } else { 2 }, Relaxed);
        }
        1 if !SITE.owned() => ARMED.store(2, Relaxed),
        _ => {}
    }
}

/// This client could not take the place of X4's answer, or lost it: the others go on with ours.
pub(crate) fn refused() -> bool {
    ARMED.load(Relaxed) == 2
}

/// X4's call goes to `steers` through a jump of ours; or false, and nothing is changed.
fn arm() -> bool {
    if SITE.installed() {
        return true;
    }
    SITE.aim_call(&CALL, c"tunnel_rider", None);
    let code = Code::of::<Steers>(steers);
    let Some(stub) = STUB.get().or_else(|| Stub::near(&CALL, code, |start| SITE.reaches(start))) else {
        return false;
    };
    STUB.set(Some(stub));
    SITE.aim_call(&CALL, c"tunnel_rider", Some(stub.code()));
    SITE.reaches(stub.code()) && SITE.install()
}

/// At the gate's stop.
pub(crate) fn restore() -> bool {
    ARMED.store(0, Relaxed);
    !SITE.installed() || SITE.restore()
}

/// X4 makes a ship for the tunnel of `scene`, and asks what steers the rider it is to come to.
extern "C" fn steers(scene: Address) -> Address {
    let x4s = image::address(STEERS).as_c_fn::<Steers>().map_or(Address::NULL, |x4s| x4s(scene));
    if !STATE.installed.is_set() {
        return x4s;
    }
    let aboard = x4s_ship();
    let (own, did) =
        answer(x4s, find_highway(scene), find_player, |at| is_in_highway(aboard, at), find_navigation);
    for (count, _) in COUNTS.iter().zip(did).filter(|&(_, is)| is) {
        count.fetch_add(1, Relaxed);
    }
    own
}

/// The outermost ship X4's player is aboard; null: none.
fn x4s_ship() -> Address {
    let mut own = Address::NULL;
    out_native(kind::SHIP, Address::NULL, Address::new(&raw mut own as usize));
    own
}

/// The answer in place of `x4s` for a scene of `highway`, and which of the counters go up: what `steers` the `rider` of that
/// highway; without one X4's own if X4's player `is_aboard` a ship there; else nothing.
fn answer(
    x4s: Address,
    highway: Option<Address>,
    rider: impl Fn(Address) -> Address,
    is_aboard: impl Fn(Address) -> bool,
    steers: impl Fn(Address) -> Address,
) -> (Address, [bool; NAMES.len()]) {
    let theirs = highway.map_or(Address::NULL, rider);
    let is_x4s = theirs.is_null() && highway.is_some_and(is_aboard);
    let own = match (is_x4s, theirs.is_null()) {
        (true, _) => x4s,
        (false, true) => Address::NULL,
        (false, false) => steers(theirs),
    };
    let is_other = own != x4s;
    let mut did = [false; NAMES.len()];
    did[ASKED] = true;
    did[OTHER] = is_other;
    did[ELSE] = is_other && !x4s.is_null();
    did[NONE] = theirs.is_null() && !is_x4s;
    (own, did)
}

/// The status row's fields.
pub(crate) fn fields(row: &mut Row<'_>) {
    row.uint("tu_armed", ARMED.load(Relaxed));
    for (name, own) in NAMES.iter().zip(&COUNTS) {
        row.u64(name, own.load(Relaxed));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The highway, player 1's ship and player 3's.
    const HIGHWAY: Address = Address::new(0x100);
    const FIRST: Address = Address::new(0x1000);
    const THIRD: Address = Address::new(0x3000);

    /// What steers a ship, in this world.
    fn own(ship: Address) -> Address {
        Address::new(ship.value() + 1)
    }

    /// The red of loop3-0549f-c: player 3 rides here, player 1 rides elsewhere on one PC and nowhere on another. Both have
    /// what steers player 3.
    #[test]
    fn every_pc_has_the_rider_of_that_highway() {
        let on = |x4s| answer(x4s, Some(HIGHWAY), |_| THIRD, |_| false, own);
        assert_eq!(on(own(FIRST)), (own(THIRD), [true, true, true, false]));
        assert_eq!(on(Address::NULL), (own(THIRD), [true, true, false, false]));
    }

    #[test]
    fn player_one_in_their_own_tunnel_has_x4s_answer() {
        let all = answer(own(FIRST), Some(HIGHWAY), |_| FIRST, |_| true, own);
        assert_eq!(all, (own(FIRST), [true, false, false, false]));
    }

    /// The rider has left it, and the scene is not down yet; or nobody knows whose scene it is. Player 1 is elsewhere on one PC
    /// and in no tunnel on another: nothing, on both.
    #[test]
    fn a_tunnel_without_a_rider_has_nobody() {
        let nobody = |_| Address::NULL;
        for highway in [Some(HIGHWAY), None] {
            let on = |x4s| answer(x4s, highway, nobody, |_| false, own);
            assert_eq!(on(own(FIRST)), (Address::NULL, [true, true, true, true]));
            assert_eq!(on(Address::NULL), (Address::NULL, [true, false, false, true]));
        }
        assert_eq!(answer(FIRST, None, |_| THIRD, |_| true, own).0, Address::NULL);
    }

    /// Player 1 is a passenger there, or in a ship docked in a bigger one: none of our riders, but X4 knows him.
    #[test]
    fn a_passenger_keeps_his_tunnel() {
        let all = answer(own(FIRST), Some(HIGHWAY), |_| Address::NULL, |at| at == HIGHWAY, own);
        assert_eq!(all, (own(FIRST), [true, false, false, false]));
    }
}
