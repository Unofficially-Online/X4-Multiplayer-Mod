//! WHAT EACH FULL UPDATE OF A SHIP'S FLIGHT ASKED THE WORLD FOR, one by one, beside its mark (`update_marks`, whose word 1 is the
//! sum of them): of what it asked the place, and in which space, by their keys, with a number of the place it got.
//! MEASURED why (row 495, shipped95u): the marks said that four fighters had another way point each, and which ship stood at it took
//! two saves and an evening to find. Here it is the key of whom a pilot flies to, in one line a step.
//!
//! The first `EACH` of an update are kept, for the last `SHIPS` marks, and how many there were, and the way point the ship flies to,
//! word by word as it stood when the update began. Nothing is done about them.
//! When a split's first unlike ships are known, every PC writes into its log what each of them asked, and the ships it asked for, and
//! those these asked for, of the steps around it, each line behind the mark of the same update
//! (`gate.path_parallel_status('whole', KEYS, FROM, TO[, BEHIND])`): `UPDATE_ASKS tick= key= many= asks=`, then for each the number
//! of X4's place that asked (`path_transforms`), what was asked for, `>`, in which space, `:`, and the place; then `point=`, its words
//! as the marks take them; then `hit=`, what the look ahead has hit last and where, for each of X4's two banks, which may
//! stand crosswise on another PC: a key (1: a thing without one, 0: nothing), `:`, and the three numbers of the point.
//! The same on every PC. Why (MEASURED, r60on-dayB-0595w10-1, 12,674, row 560): a fighter was alike in all a mark has but
//! in what its look ahead had found (word 11), and nothing said which thing the ray had met.
//! They are there as long as the marks are (`X4MP_UPDATE_MARKS`).
use core::sync::atomic::{AtomicUsize, Ordering::Relaxed};

use x4::data::navigation_agent;
use x4::{Address, Row, os};

use super::{look_rays, update_marks};
use crate::determinism::creation::world_identity;

/// Marks whose asks are kept: some hundred steps of a fight, 23 MB.
const SHIPS: usize = 1 << 16;
/// Asks kept of one.
const EACH: usize = 12;
/// An ask: who asked; what for and in which space, by their runtime IDs here; the number of the place.
type Ask = [u32; 4];
/// The words of a way point.
type Point = [u64; 0x90 / 8];
/// What the look ahead has hit last, in an Agent: the runtime IDs of both banks, then the points, 16 bytes each (`anew::sees`),
type Hit = [u64; 6];
/// and where.
const HIT_IN_AGENT: usize = navigation_agent::proposed::PROBE + 0x3b0;
/// Bytes of a mark's asks: whose they are and how many it had, then these, then the way point, then the hit.
const BYTES: usize = HIT + size_of::<Hit>();
/// See `BYTES`.
const HIT: usize = POINT + size_of::<Point>();
/// See `BYTES`.
const HEAD: usize = 8;
/// See `BYTES`.
const POINT: usize = HEAD + EACH * size_of::<Ask>();
/// The most bytes of a line.
pub(super) const LINE: usize = 112 + EACH * 52 + size_of::<Point>() / 8 * 17 + 2 * 46 + look_rays::LINE;

/// The memory, 0: none.
static KEPT: AtomicUsize = AtomicUsize::new(0);

/// The arm of the marks. The memory is kept for the process's life, as theirs is.
pub(super) fn arm() {
    if KEPT.load(Relaxed) == 0 {
        KEPT.store(os::alloc(SHIPS * BYTES).map_or(0, Address::value), Relaxed);
    }
}

/// Their restore.
pub(super) fn restore() {
    let kept = KEPT.swap(0, Relaxed);
    if kept != 0 {
        let _ = os::release(kept as *mut u8);
    }
}

/// Where the asks of mark `number` are; None: there is no memory.
fn of(number: u64) -> Option<Address> {
    let kept = KEPT.load(Relaxed);
    (kept != 0).then(|| Address::new(kept).offset(number as usize % SHIPS * BYTES))
}

/// A worker: mark `number` begins, of the ship of `agent` that flies to the way point at `point` (null: to none).
#[inline]
pub(super) fn begin(number: u64, agent: Address, point: Address) {
    if let Some(at) = of(number) {
        at.store_plain::<[u32; 2]>([number as u32, 0]);
        let point = if point.is_null() { Point::default() } else { point.load_plain::<Point>() };
        at.offset(POINT).store_plain(point);
        at.offset(HIT).store_plain(agent.offset(HIT_IN_AGENT).load_plain::<Hit>());
    }
}

/// The same worker: an ask of it.
#[inline]
pub(super) fn add(number: u64, ask: Ask) {
    let Some(at) = of(number) else { return };
    let many = at.offset(4).load_plain::<u32>();
    if (many as usize) < EACH {
        at.offset(HEAD + many as usize * size_of::<Ask>()).store_plain(ask);
    }
    at.offset(4).store_plain(many + 1);
}

/// `row`'s line with the asks of mark `number`, which the ship `key` had in step `tick`; false: they are gone.
pub(super) fn line(row: &mut Row<'_>, number: u64, tick: u32, key: u64) -> bool {
    let Some(at) = of(number).filter(|at| at.load_plain::<u32>() == number as u32) else { return false };
    let many = at.offset(4).load_plain::<u32>();
    if !row.is_empty() {
        row.append_char(b'\n');
    }
    row.append_text("UPDATE_ASKS tick=").append_uint(tick).append_text(" key=").append_hex_u64(key);
    row.append_text(" many=").append_uint(many).append_text(" asks=");
    for n in 0..EACH.min(many as usize) {
        let [site, what, space, place] = at.offset(HEAD + n * size_of::<Ask>()).load_plain::<Ask>();
        let [what, space] = [what, space].map(|own| world_identity::portable_key(own.into()));
        row.append_text(if n == 0 { "" } else { "," })
            .append_uint(site)
            .append_text("/")
            .append_hex_u64(what);
        row.append_text(">").append_hex_u64(space).append_text(":").append_hex(place);
    }
    row.append_text(" point=");
    for (n, word) in at.offset(POINT).load_plain::<Point>().into_iter().enumerate() {
        let word = update_marks::said(word, world_identity::portable_key);
        row.append_text(if n == 0 { "" } else { "." }).append_hex_u64(word);
    }
    let hit = at.offset(HIT).load_plain::<Hit>();
    for (bank, &runtime) in hit[..2].iter().enumerate() {
        let key = if runtime == 0 { 0 } else { world_identity::portable_key(runtime).max(1) };
        let [xy, z] = [hit[2 + 2 * bank], hit[3 + 2 * bank]];
        row.append_text(if bank == 0 { " hit=" } else { "," }).append_hex_u64(key).append_text(":");
        row.append_hex(xy as u32).append_text(".").append_hex((xy >> 32) as u32);
        row.append_text(".").append_hex(z as u32);
    }
    look_rays::append(row, tick, key);
    row.append_text(" at=").append_u64(number);
    true
}

#[cfg(test)]
mod tests {
    extern crate std;
    use std::string::String;

    use super::*;

    /// An update with more asks than are kept says how many there were; the next one in its place has none of them.
    #[test]
    fn the_asks_of_an_update() {
        arm();
        let text = |number: u64| {
            let mut out = [0u8; 2048];
            let length = {
                let mut row = Row::begin(&mut out);
                if !line(&mut row, number, 7, 80) {
                    return None;
                }
                row.end() as usize
            };
            Some(String::from_utf8(out[..length].to_vec()).unwrap())
        };
        let point: Point = core::array::from_fn(|n| n as u64);
        let mut agent = [0_u64; (HIT_IN_AGENT + size_of::<Hit>()) / 8];
        agent[HIT_IN_AGENT / 8 + 2..].copy_from_slice(&[0x2_0000_0001, 0x77_0000_0003, 0, 4]);
        let agent = Address::new(agent.as_ptr().expose_provenance());
        begin(5, agent, Address::new((&raw const point).expose_provenance()));
        for n in 0..EACH as u32 + 3 {
            add(5, [n, 0, 0, 0xab]);
        }
        let own = text(5).unwrap();
        assert!(own.starts_with("UPDATE_ASKS tick=7 key=50 many=15 asks=0/0>0:ab,1/0>0:ab,"));
        assert!(
            own.ends_with(",11/0>0:ab point=0.1.2.3.4.5.6.7.8.9.a.b.c.d.e.f.10.11 hit=0:1.2.3,0:0.0.4 at=5")
                && own.len() < LINE
        );
        begin(5 + SHIPS as u64, agent, Address::NULL);
        assert_eq!(text(5), None);
        assert!(text(5 + SHIPS as u64).unwrap().contains(" many=0 asks= point=0.0."));
        restore();
        assert_eq!(text(5), None);
    }
}
