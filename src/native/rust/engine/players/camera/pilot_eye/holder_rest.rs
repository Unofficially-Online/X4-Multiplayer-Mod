//! X4MP_HUD_HOLDER (default `1`): the HUD's inner holder rests too, wherever player 1 sits or stands.
//!
//! X4 hangs its whole interface (HUD, menus, the map) 0.3 m in front of the eye on two holders, one in the other: the
//! camera's anchor scene, and in it the screen positions (Universe +0x470; +0x478 in a cutscene). Each asks X4's one
//! player where to be. While he sits both are his seat's place. While he stands the outer one takes the camera's own
//! offset and the inner one undoes it: together nothing, on his own PC.
//!
//! In a session he is player 1 on every PC, and the camera is this PC's. `anchor_rest` lays the outer one to rest for
//! players 2 to 8, so the inner one undid an offset nobody had put there: from the moment player 1 got up until he sat
//! again their interface was off by this PC's camera offset, larger, tiny or gone. Here the inner one rests as well,
//! in the same scopes and banks; a holder that rests anyway is not touched.
//!
//! Display only. HEAD_OWN row, on every PC: `hud_holder=on/looks/off/most/lost`, then `hud_holder_at=tick:um,...`:
//! holders looked at, of them away from their rest by a millimetre or more, the farthest in micrometres at the HUD's
//! place, pointers X4 replaced in a scope, and the last steps in which they went away (or came back, 0).
//! `hud_holder_out=looks/off/most`: the same in an outside view, where nothing is changed.
//! History: docs/native/history/pilot_eye.md
use core::ffi::CStr;
use core::sync::atomic::Ordering::Relaxed;

use x4::data::{camera, component, ui_anchor_controller as ui_anchor, universe};
use x4::{Address, AtomicI64, Cell, Flag, Row, float, gate, image, math};

use super::c_api;
use super::pose_compose::identity;
use super::state::{PaddedBlock, ZERO_PADDED};
use super::types::{MOVEMENT, Pose, VIEW_BLOCK};
use crate::perf::switches;

/// The switch.
const SWITCH: &CStr = c"X4MP_HUD_HOLDER";
/// The screen positions, and those of a cutscene.
const HOLDERS: usize = 2;
/// Where X4 lays its menus in front of the eye, in metres.
const HUD_AT: f64 = 0.35;
/// Away from its rest, in micrometres at the HUD's place.
const AWAY: i64 = 1_000;
/// The camera's mode inside a cockpit and on foot.
const INSIDE: i32 = 0;
/// The changes the row keeps.
const EDGES: usize = 6;

/// One entry of a view bank that points to our block: where it is, X4's pointer, ours.
#[derive(Clone, Copy)]
pub(super) struct Held {
    /// The entry; null: untouched.
    at: Address,
    /// X4's own block.
    saved: u64,
    /// Ours.
    written: u64,
}

/// Both holders in one bank.
pub(super) type Both = [Held; HOLDERS];

/// Nothing held.
pub(super) const NONE: Both = [Held { at: Address::NULL, saved: 0, written: 0 }; HOLDERS];

/// A block for each holder in each bank.
pub(super) type Blocks = [[Cell<PaddedBlock>; HOLDERS]; 2];

/// The frame thread's blocks.
static MAIN_BLOCKS: Blocks = [const { [const { Cell::new(ZERO_PADDED) }; HOLDERS] }; 2];
/// The picture helper's.
pub(super) static HELPER_BLOCKS: Blocks = [const { [const { Cell::new(ZERO_PADDED) }; HOLDERS] }; 2];
/// What the open scope of the frame thread holds, by bank.
static MAIN: Cell<[Both; 2]> = Cell::new([NONE; 2]);

/// The switch is on.
static ON: Flag = Flag::new(true);
/// What was found.
struct Seen {
    /// Holders looked at.
    looks: AtomicI64,
    /// Of them away from their rest.
    off: AtomicI64,
    /// The farthest, in micrometres.
    most: AtomicI64,
}

impl Seen {
    /// Nothing yet.
    const NEW: Self = Self { looks: AtomicI64::new(0), off: AtomicI64::new(0), most: AtomicI64::new(0) };

    /// As the row tells them.
    fn all(&self) -> [&AtomicI64; 3] {
        [&self.looks, &self.off, &self.most]
    }
}

/// From the inside.
static WITHIN: Seen = Seen::NEW;
/// In an outside view.
static OUTSIDE: Seen = Seen::NEW;
/// Pointers X4 replaced in a scope: left as X4's.
static LOST: AtomicI64 = AtomicI64::new(0);
/// The frame thread's last scope found one away.
static WAS_OFF: Flag = Flag::new(false);
/// The step and the micrometres of each change, the newest at `EDGE - 1`.
static CHANGES: Cell<[(u64, i64); EDGES]> = Cell::new([(0, 0); EDGES]);
/// Changes so far.
static EDGE: AtomicI64 = AtomicI64::new(0);

/// A new session.
pub(super) fn reset() {
    let mut text = [0; 2];
    ON.set(!(switches::setting(SWITCH, &mut text) == 1 && text[0] == b'0'));
    for counter in WITHIN.all().into_iter().chain(OUTSIDE.all()).chain([&LOST, &EDGE]) {
        counter.store(0, Relaxed);
    }
    WAS_OFF.set(false);
    CHANGES.set([(0, 0); EDGES]);
}

/// How far a point at the HUD's place is moved by `pose`, in micrometres.
fn moved(pose: &Pose) -> i64 {
    let to = |i: usize| f64::from(pose[i]) + HUD_AT * f64::from(pose[12 + i]);
    let (x, y, z) = (to(0), to(1), to(2) - HUD_AT);
    float::to_i64_c(math::sqrt(x * x + y * y + z * z) * 1e6)
}

/// The holders that hang in `scene` and ask X4's player.
fn holders(scene: Address) -> [Address; HOLDERS] {
    let world = image::address(universe::global::INSTANCE.rva).read::<Address>().filter(|at| !at.is_null());
    let one = |i: usize| {
        let holder = world?.offset(universe::proposed::UI_ANCHOR + 8 * i).read::<Address>()?;
        if holder.is_null() || holder.offset(component::PARENT.offset).read::<Address>()? != scene {
            return None;
        }
        let mover = holder.offset(MOVEMENT).read::<Address>().filter(|at| !at.is_null())?;
        let table = image::address_in(c_api::pnat_base(), ui_anchor::global::VTABLE.rva);
        (mover.read::<Address>()? == table).then_some(holder)
    };
    [one(0).unwrap_or(Address::NULL), one(1).unwrap_or(Address::NULL)]
}

/// Lay `holders` to rest in `bank` (`on`; else they are only looked at); the farthest that one was away, in micrometres.
fn lay(holders: [Address; HOLDERS], bank: u32, blocks: &Blocks, on: bool, seen: &Seen) -> (Both, i64) {
    let mut both = NONE;
    let mut most = 0;
    for (i, holder) in holders.into_iter().enumerate().filter(|(_, holder)| !holder.is_null()) {
        let at =
            holder.offset(component::VIEW_CACHE + bank as usize * component::VIEW_CACHE_STRIDE + VIEW_BLOCK);
        let Some(saved) = at.read::<u64>().filter(|&saved| saved != 0) else {
            continue; // none: at rest
        };
        let Some(pose) = Address::new(saved as usize).read::<Pose>() else {
            continue;
        };
        let away = moved(&pose);
        seen.looks.fetch_add(1, Relaxed);
        most = most.max(away);
        if away >= AWAY {
            seen.off.fetch_add(1, Relaxed);
        }
        if !on || away == 0 {
            continue;
        }
        let mut block = ZERO_PADDED;
        block.0[..16].copy_from_slice(&identity());
        for lane in 0..4 {
            block.0[4 * lane + 3] = pose[4 * lane + 3];
        }
        let ours = &blocks[bank as usize][i];
        ours.set(block);
        let written = ours.as_ptr() as usize as u64;
        if at.compare_exchange_u64(saved, written) == saved {
            both[i] = Held { at, saved, written };
        }
    }
    seen.most.fetch_max(most, Relaxed);
    (both, most)
}

/// X4's own pointers back where they still are ours.
pub(super) fn back(both: Both) {
    for held in both.into_iter().rev().filter(|held| !held.at.is_null()) {
        if held.at.compare_exchange_u64(held.written, held.saved) != held.written {
            LOST.fetch_add(1, Relaxed);
        }
    }
}

/// Whether the picture is one from the inside: an outside view is the camera's own business.
fn inside(camera: Address) -> bool {
    camera.offset(camera::MODE).read::<i32>() == Some(INSIDE)
}

/// The holders of the anchor `scene` of `camera`, for the thread that owns `blocks`.
pub(super) fn rest(scene: Address, camera: Address, bank: u32, blocks: &Blocks) -> (Both, i64) {
    if bank > 1 {
        return (NONE, 0);
    }
    if !inside(camera) {
        lay(holders(scene), bank, blocks, false, &OUTSIDE);
        return (NONE, 0);
    }
    lay(holders(scene), bank, blocks, ON.is_set(), &WITHIN)
}

/// In the frame thread's scope, before the anchor scene: `banks` has a bit for each bank the scope covers.
pub(super) fn enter(scene: Address, camera: Address, banks: u32) {
    let mut all = [NONE; 2];
    let mut most = 0;
    for bank in (0..2u32).filter(|bank| banks >> bank & 1 != 0) {
        let (both, away) = rest(scene, camera, bank, &MAIN_BLOCKS);
        all[bank as usize] = both;
        most = most.max(away);
    }
    MAIN.set(all);
    let is_off = most >= AWAY;
    if is_off != WAS_OFF.is_set() {
        WAS_OFF.set(is_off);
        let n = EDGE.fetch_add(1, Relaxed) as usize;
        let mut changes = CHANGES.get();
        changes[n % EDGES] = (gate::tick(), if is_off { most } else { 0 });
        CHANGES.set(changes);
    }
}

/// At the scope's exit, before the anchor scene goes back.
pub(super) fn leave() {
    let held = MAIN.get();
    MAIN.set([NONE; 2]);
    for both in held {
        back(both);
    }
}

/// The HEAD_OWN row's part.
pub fn status(row: &mut Row) {
    row.i64("hud_holder", i64::from(ON.is_set()));
    for counter in WITHIN.all().into_iter().chain([&LOST]) {
        row.append_text("/").append_i64(counter.load(Relaxed));
    }
    row.i64("hud_holder_out", OUTSIDE.looks.load(Relaxed));
    for counter in [&OUTSIDE.off, &OUTSIDE.most] {
        row.append_text("/").append_i64(counter.load(Relaxed));
    }
    let n = EDGE.load(Relaxed) as usize;
    let changes = CHANGES.get();
    for (i, edge) in (n.saturating_sub(EDGES)..n).enumerate() {
        let (tick, away) = changes[edge % EDGES];
        if i == 0 {
            row.key("hud_holder_at");
        } else {
            row.append_text(",");
        }
        row.append_u64(tick).append_text(":").append_i64(away);
    }
}

#[cfg(test)]
mod tests {
    use super::super::pose_compose::compose;
    use super::*;

    /// A view bank's entry inside a component made of words.
    const ENTRY: usize = (component::VIEW_CACHE + VIEW_BLOCK) / 8;
    /// Words of a component, both banks in it.
    const WORDS: usize = ENTRY + 2 * component::VIEW_CACHE_STRIDE / 8;

    /// The camera's offset of an outside view, and what undoes it.
    fn offset_and_undone() -> (Pose, Pose) {
        let (mut there, mut undone) = (identity(), identity());
        (there[1], there[2]) = (3.0, -40.0);
        (undone[1], undone[2]) = (-3.0, 40.0);
        (there, undone)
    }

    /// On player 1's own PC the two holders make nothing together; with the outer one at rest the inner one is off by the
    /// camera's whole offset, and at rest itself it is where the HUD belongs.
    #[test]
    fn the_inner_holder_is_off_only_where_the_outer_one_rests() {
        let (there, undone) = offset_and_undone();
        assert_eq!(moved(&compose(&undone, &there)), 0);
        assert!(moved(&compose(&undone, &identity())) > 40_000_000);
        assert_eq!(moved(&compose(&identity(), &identity())), 0);
    }

    /// The entry points to a block at rest with X4's own w lanes, and X4's pointer comes back; a bank at rest and one
    /// without a block are not touched, and with the switch off a holder that is away is only counted.
    #[test]
    fn a_holder_away_from_its_rest_is_laid_to_rest_and_given_back() {
        let blocks: Blocks = [const { [const { Cell::new(ZERO_PADDED) }; HOLDERS] }; 2];
        let (_, mut undone) = offset_and_undone();
        undone[3] = 0.5;
        let quiet = identity();
        let mut words = [0u64; WORDS];
        words[ENTRY] = undone.as_ptr() as usize as u64;
        words[ENTRY + component::VIEW_CACHE_STRIDE / 8] = quiet.as_ptr() as usize as u64;
        let holder = Address::new(words.as_mut_ptr() as usize);
        let entry = |bank: usize| {
            holder.offset(8 * ENTRY + bank * component::VIEW_CACHE_STRIDE).read::<u64>().expect("entry")
        };
        let (x4s, resting) = (entry(0), entry(1));
        let seen = Seen::NEW;

        let (off, away) = lay([holder, Address::NULL], 0, &blocks, false, &seen);
        assert!(away > 40_000_000 && off[0].at.is_null() && entry(0) == x4s);

        let (both, _) = lay([holder, Address::NULL], 0, &blocks, true, &seen);
        let shown = Address::new(entry(0) as usize).read::<Pose>().expect("our block");
        assert_ne!(entry(0), x4s);
        assert_eq!((moved(&shown), shown[3]), (0, 0.5));
        back(both);
        assert_eq!(entry(0), x4s);

        let (still, _) = lay([Address::NULL, holder], 1, &blocks, true, &seen);
        assert!(still[1].at.is_null() && entry(1) == resting);
        assert_eq!([&seen.looks, &seen.off].map(|counter| counter.load(Relaxed)), [3, 2]);
    }
}
