//! WHAT THE RAYS OF A SHIP'S LOOK AHEAD MET, for tests alone (`X4MP_LOOK_RAYS=1`, each PC's own; else X4's calls stay X4's).
//! Every one to two seconds a ship's autopilot casts 18 rays from its hull through the physics of the PC itself, and each that
//! meets something pushes it away (READING, 0xea77f0): the first cast of a ray meets all but the first bodies of ships (filter
//! 31 of 0xc6fa0), and where that met nothing ahead a second one meets what is of group 14 alone.
//! MEASURED why (rows 560 and 421; r60on-dayB-0595w10-1, 12,674, and fightin1-0595w11-2, 2,430): a ship that was alike in all its
//! mark has (`update_marks`) looked in the same step on both PCs, was pushed otherwise, and the game parted. `hit=` was empty
//! on both, for X4 keeps the thing for a ray ahead that meets a ship alone.
//!
//! In the line `UPDATE_ASKS` of the step that looked: `rays=`, how many casts, `/`, how many of them met something, `:`, then for
//! each that did its number among the casts, `/`, the key of what it met (0: a thing without one), `/`, where the table of its
//! class lies in X4, `/`, how far along the ray (the bits). Two PCs' logs name by it the thing that one of them met alone, or
//! that stood elsewhere. Reads only. The last `LOOKS` looks are kept, 1.8 MB.
//!
//! AND EACH LOOK IS A LINE OF THE CLIENT'S NOTE FILE (`x4lan-debug.txt`), whether the game parts or not: `look step=`, the step, the
//! ship, then the same. For a game seldom parts by a look: MEASURED, of the first six with this witness none did, four held, and
//! they said nothing; the guns' rays, which are all in that file (`fight_guns/aim_trace`), named their thing in the first game,
//! one of 1,749. `upd_looks` in the marks' row: looks so far, 'I stand': 0 in a game with ships near a player is a fault of this.
//! MEASURED (yardmaimed-0595w15-1): it was 0 in 9,058 steps, for until 0595w15 a cast was put to the mark of the update its thread
//! filled, and ships look ahead in the upkeep of their navigation (0xea77f0), outside of it: all was thrown away. Now each cast says
//! itself whose it is, by the ship that it leaves out. Ships that every PC works out by itself alone are told (`everybodys`).
use core::ffi::CStr;
use core::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::data::navigation_controller::proposed::site::{LOOK_AHEAD_CAST, LOOK_AHEAD_CAST_FAR};
use x4::data::{component, physics};
use x4::facts::Site as Fact;
use x4::hook::Code;
use x4::patch::{Site, Stub};
use x4::tls::ThreadLocal;
use x4::{Address, Cell, Row, gate, image, os};

use super::switches;
use crate::determinism::creation::world_identity;
use crate::diagnostics::crash_note::note_aside;
use crate::perf::sector_owner::everybodys;

/// The switch.
const SWITCH: &CStr = c"X4MP_LOOK_RAYS";
/// Looks kept: those of some hundred steps of a fight.
const LOOKS: usize = 1 << 12;
/// Rays of one look that can meet something.
const RAYS: usize = 18;
/// What a ray met: its key, asked for at once, for a step later it may be gone; the ray's number and where the class's table
/// lies; how far.
type Met = [u64; 3];
/// Bytes of a look: where the ship is in memory, its key, the step; how many casts, how many met something; then these.
const BYTES: usize = MET + RAYS * size_of::<Met>();
/// See `BYTES`.
const CASTS: usize = 24;
/// See `BYTES`.
const MET: usize = 32;
/// The most bytes in a line.
pub(super) const LINE: usize = 32 + RAYS * 40;
/// In X4's result: how far along the ray, below 0: nothing met,
const FRACTION: usize = 0x20;
/// and the thing.
const THING: usize = 0x28;

/// X4's cast of a ray for the nearest hit: the physics, the result, from where, along what, and eleven words of the stack.
type Cast = extern "C" fn(usize, usize, usize, usize, u64, u64, u64, u64, u64, u64, u64, u64, u64, u64, u64);
/// X4's two calls of it,
static CALLS: [&Fact; 2] = [&LOOK_AHEAD_CAST, &LOOK_AHEAD_CAST_FAR];
/// our patches of them,
static SITES: [Site; 2] = [const { Site::new() }; 2];
/// and the jumps to `casts` (kept across sessions).
static STUBS: [Cell<Option<Stub<4096>>>; 2] = [const { Cell::new(None) }; 2];
/// The memory, 0: none.
static KEPT: AtomicUsize = AtomicUsize::new(0);
/// Looks begun.
static BEGUN: AtomicU64 = AtomicU64::new(0);
/// Those of them that are in the log.
static GIVEN: AtomicU64 = AtomicU64::new(0);
/// The look this thread fills, counted from 1.
static MINE: ThreadLocal<u64> = ThreadLocal::new(0);

/// At the marks' arm, before any pass: with the switch on X4's calls are ours.
pub(super) fn arm() {
    let mut value = [0; 4];
    if switches::setting(SWITCH, &mut value) != 1 || value[0] != b'1' || KEPT.load(Relaxed) != 0 {
        return;
    }
    BEGUN.store(0, Relaxed);
    GIVEN.store(0, Relaxed);
    KEPT.store(os::alloc(LOOKS * BYTES).map_or(0, Address::value), Relaxed);
    if KEPT.load(Relaxed) == 0 || !(0..CALLS.len()).all(take_over) {
        let _ = restore();
    }
}

/// X4's call `n` goes to `casts`; false: it was not X4's.
fn take_over(n: usize) -> bool {
    let (call, site, kept) = (CALLS[n], &SITES[n], &STUBS[n]);
    if !image::mapped(call.rva) || !image::mapped(physics::proposed::function::CAST_RAY_CLOSEST.rva) {
        return false;
    }
    site.aim_call(call, c"look_rays", None);
    let near = || Stub::near(call, Code::of::<Cast>(casts), |code| site.reaches(code));
    let Some(stub) = kept.get().or_else(near) else { return false };
    kept.set(Some(stub));
    site.aim_call(call, c"look_rays", Some(stub.code()));
    site.reaches(stub.code()) && site.install()
}

/// The marks' restore, behind the last pass: X4's calls are X4's again; false when one is not ours any more.
pub(super) fn restore() -> bool {
    step_begin();
    let back = SITES.iter().fold(true, |back, site| (!site.installed() || site.restore()) && back);
    let kept = KEPT.swap(0, Relaxed);
    if kept != 0 {
        let _ = os::release(kept as *mut u8);
    }
    back
}

/// X4's cast, and what it met is kept (see `Cast`; on the thread that flies the ship).
#[rustfmt::skip]
#[allow(clippy::too_many_arguments)]
extern "C" fn casts(
    system: usize, out: usize, from: usize, along: usize,
    a: u64, b: u64, c: u64, d: u64, e: u64, f: u64, g: u64, h: u64, i: u64, j: u64, k: u64,
) {
    if let Some(run) = physics_cast().as_c_fn::<Cast>() {
        run(system, out, from, along, a, b, c, d, e, f, g, h, i, j, k);
    }
    let ship = Address::new(f as usize); // what the ray leaves out: 0xea7f8d, 0xea80b0
    if KEPT.load(Relaxed) != 0 && !ship.is_null() && everybodys::has(ship) {
        let key = key_of(ship);
        met([f, key, gate::tick()], Address::new(out), |table| image::rva900_of(table) as u32);
    }
}

/// X4's own cast.
fn physics_cast() -> Address {
    image::address(physics::proposed::function::CAST_RAY_CLOSEST.rva)
}

/// The key of a live thing.
fn key_of(thing: Address) -> u64 {
    world_identity::portable_key(thing.offset(component::RUNTIME_ID.offset).load_plain::<u64>())
}

/// A cast of `whose`, the ship in memory, its key and the step, gave the result `out`; `place_of`: where a class's table lies.
fn met(whose: [u64; 3], out: Address, place_of: impl Fn(Address) -> u32) {
    let kept = KEPT.load(Relaxed);
    if kept == 0 {
        return;
    }
    let place = |look: u64| Address::new(kept).offset(look as usize % LOOKS * BYTES);
    let mut at = place(MINE.get());
    if MINE.get() == 0 || at.load_plain::<[u64; 3]>() != whose {
        MINE.set(BEGUN.fetch_add(1, Relaxed) + 1);
        at = place(MINE.get());
        at.store_plain(whose);
        at.offset(CASTS).store_plain([0_u32; 2]);
    }
    let [casts, many] = at.offset(CASTS).load_plain::<[u32; 2]>();
    let fraction = out.offset(FRACTION).load_plain::<f32>();
    let thing = out.offset(THING).load_plain::<Address>();
    let has_met = fraction >= 0.0 && !thing.is_null() && (many as usize) < RAYS;
    if has_met {
        let class = place_of(thing.load_plain::<Address>());
        let key = key_of(thing);
        let to = at.offset(MET + many as usize * size_of::<Met>());
        to.store_plain::<Met>([key, u64::from(casts) << 32 | u64::from(class), fraction.to_bits().into()]);
    }
    at.offset(CASTS).store_plain([casts + 1, many + u32::from(has_met)]);
}

/// The witness stands.
pub(super) fn stands() -> bool {
    KEPT.load(Relaxed) != 0
}

/// Looks so far.
pub(super) fn begun() -> u64 {
    BEGUN.load(Relaxed)
}

/// Frame thread, a step begins and no ship flies: the looks since the last one go to the note file, written beside the step.
pub(crate) fn step_begin() {
    let kept = KEPT.load(Relaxed);
    if kept == 0 {
        return;
    }
    let last = BEGUN.load(Relaxed);
    let first = GIVEN.swap(last, Relaxed).max(last.saturating_sub(LOOKS as u64)) + 1;
    for look in first..=last {
        let mut text = [0; LINE + 64];
        let mut row = Row::begin(&mut text);
        logged(&mut row, Address::new(kept).offset(look as usize % LOOKS * BYTES));
        let length = usize::try_from(row.end()).unwrap_or(0);
        note_aside::write(&text[..length]);
    }
}

/// The log's line of the look at `at` into `row`.
fn logged(row: &mut Row<'_>, at: Address) {
    let [_, ship, tick] = at.load_plain::<[u64; 3]>();
    row.append_text("look step=").append_u64(tick).append_text(" ").append_hex_u64(ship);
    tell(row, at);
    row.append_text("\n");
}

/// Into `row`'s line: what the look of the ship `key` in step `tick` met; nothing when it did not look.
pub(super) fn append(row: &mut Row<'_>, tick: u32, key: u64) {
    let kept = KEPT.load(Relaxed);
    if kept == 0 {
        return;
    }
    let mut looks = (0..LOOKS).map(|look| Address::new(kept).offset(look * BYTES));
    let its = |at: &Address| at.load_plain::<[u64; 3]>()[1..] == [key, u64::from(tick)];
    if let Some(at) = looks.find(its) {
        tell(row, at);
    }
}

/// Into `row`'s line: what the look at `at` met.
fn tell(row: &mut Row<'_>, at: Address) {
    let [casts, many] = at.offset(CASTS).load_plain::<[u32; 2]>();
    row.append_text(" rays=").append_uint(casts).append_text("/").append_uint(many);
    for n in 0..RAYS.min(many as usize) {
        let [key, kind, far] = at.offset(MET + n * size_of::<Met>()).load_plain::<Met>();
        row.append_text(if n == 0 { ":" } else { "," }).append_u64(kind >> 32).append_text("/");
        row.append_hex_u64(key).append_text("/");
        row.append_hex(kind as u32).append_text("/").append_hex(far as u32);
    }
}

#[cfg(test)]
mod tests {
    extern crate std;
    use std::string::String;

    use super::*;

    /// Two looks: the rays that met something are told by their number, and a look has its own alone.
    #[test]
    fn the_rays_of_a_look() {
        KEPT.store(os::alloc(LOOKS * BYTES).map_or(0, Address::value), Relaxed);
        let mut thing = [0_u64; 0x40];
        thing[0] = 0x2b8;
        let mut out = [0_u32; 14];
        let cast = |ship: u64, out: &[u32; 14]| {
            met([ship, ship + 0x50, 9], Address::new(out.as_ptr().expose_provenance()), |table| {
                table.value() as u32
            });
        };
        out[FRACTION / 4] = (-1.0_f32).to_bits();
        cast(7, &out);
        out[FRACTION / 4] = 0.5_f32.to_bits();
        let at = (thing.as_ptr().expose_provenance() as u64).to_le_bytes();
        out[THING / 4] = u32::from_le_bytes([at[0], at[1], at[2], at[3]]);
        out[THING / 4 + 1] = u32::from_le_bytes([at[4], at[5], at[6], at[7]]);
        cast(7, &out);
        cast(8, &out);
        let text = |ship: u64| {
            let mut held = [0_u8; 1024];
            let length = {
                let mut row = Row::begin(&mut held);
                append(&mut row, 9, ship + 0x50);
                row.end() as usize
            };
            String::from_utf8(held[..length].to_vec()).unwrap()
        };
        let [first, second] = [text(7), text(8)];
        assert!(first == " rays=2/1:1/0/2b8/3f000000", "{first}");
        assert!(second == " rays=1/1:0/0/2b8/3f000000" && first.len() < LINE, "{second}");
        assert_eq!(text(9), "");
        let mut held = [0_u8; 1024];
        let mut row = Row::begin(&mut held);
        logged(&mut row, Address::new(KEPT.load(Relaxed)).offset(BYTES));
        let length = row.end() as usize;
        let log = String::from_utf8(held[..length].to_vec()).unwrap();
        assert_eq!(log, std::format!("look step=9 57{first}\n"));
        assert_eq!(begun(), 2);
        assert!(restore());
        assert_eq!(text(7), "");
    }
}
