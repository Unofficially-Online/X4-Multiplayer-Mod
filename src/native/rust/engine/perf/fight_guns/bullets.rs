//! The bullets, after the guns of the same step. The walk only lists a bullet; then
//! 1. parallel: each runs X4's own flight test (its ray through the physics world, which nothing writes meanwhile) on a
//!    worker. A ray that hits, a beam, a piercing or attached bullet is due for part 2 and has done nothing;
//! 2. serial, in the order of the keys, main thread: a due bullet runs X4's whole Move through its usual entry, so hits, damage,
//!    ricochets and kills happen there, one after the other; a bullet that hit nothing only gets our own bookkeeping
//!    (hit claims, the shot list of the picture).
use core::sync::atomic::{
    AtomicU32, AtomicU64,
    Ordering::{Relaxed, Release},
};

use x4::c::Opaque;
use x4::data::bullet;
use x4::hook::Code;
use x4::{Address, Cell, Row, image, patch, registry};

use crate::determinism::physics::bullet as entry;
use crate::perf::fight_move;
use crate::perf::sector_owner::shots;

use super::batch::{self, Batch, CAP, Part};
use super::escape::{self, Page};
use super::guns::{game, run_move};
use super::{hooks, x4_needs as n};

/// GetBulletDefaults.
type Defaults = extern "C" fn(usize) -> usize;
/// OnHit.
type OnHit = extern "C" fn(usize, usize, usize, usize, f64);

/// C's hitn_claims(bullet, system, origin, ray, the cast's eleven trailing arguments).
type Claims = extern "C" fn(usize, usize, *const f32, *const f32, *const usize);

/// A ray that hit nothing, cast on a worker, with what the main thread needs for the hit claims.
#[derive(Clone, Copy)]
struct Kept {
    /// The physics system.
    system: usize,
    /// The ray's start.
    origin: [f32; 4],
    /// Its direction and extent.
    ray: [f32; 4],
    /// The cast's trailing arguments (objects of the world and numbers, nothing of the caller's frame).
    tail: [usize; 11],
}

/// Seed domain of a bullet's Move.
const DOMAIN: u64 = 0x4647_5f42_554c_4c31;
/// Its ray was cast in part 1 (KEPT holds it).
const CAST: u32 = 2;

/// Why a bullet is due in part 2.
#[derive(Clone, Copy)]
#[repr(usize)]
enum Why {
    /// Its ray hit something.
    Hit = 0,
    /// A beam.
    Beam = 1,
    /// It can hit several times.
    Pierce = 2,
    /// Damage over time on what it hit.
    Attached = 3,
    /// The same bullet twice in the list.
    Twice = 4,
    /// A joining client holds every bullet.
    Held = 5,
    /// An effect of an object it asks is over (guns.rs `prune`).
    Prune = 6,
}

/// Field names of the reasons.
const REASONS: [&str; 7] =
    ["fb_w_hit", "fb_w_beam", "fb_w_pierce", "fb_w_attached", "fb_w_twice", "fb_w_held", "fb_w_prune"];

/// The step's bullets.
static BULLETS: Batch = Batch::new(DOMAIN, key);
/// Rays cast in part 1.
static KEPT: Cell<[Kept; CAP]> =
    Cell::new([Kept { system: 0, origin: [0.0; 4], ray: [0.0; 4], tail: [0; 11] }; CAP]);
/// 1 while bullets are ours.
static ON: AtomicU32 = AtomicU32::new(0);
/// The re-routed sites (bits).
static ROUTED: Cell<u32> = Cell::new(0);
/// The Move entry is ours.
static ENTRY: Cell<bool> = Cell::new(false);
/// Rays cast in part 1.
static RAYS: AtomicU64 = AtomicU64::new(0);

/// A bullet has no name of its own in the session: its gun and the time it was shot say which it is, and its runtime
/// ID which of several of one shot. A gun that is gone counts as none: a save cannot name it to a joining client.
pub(in crate::perf) fn key(shot: Address) -> u64 {
    let gun = shot.offset(bullet::SOURCE_WEAPON).load_plain::<Address>();
    let lives =
        |id| registry::map().is_some_and(|map| registry::find_in(map, id, batch::FIND_MODE).is_some());
    let gun = if !gun.is_null() && lives(batch::runtime(gun)) { batch::portable(gun) } else { 0 };
    batch::mix(gun ^ shot.offset(bullet::START_TIME).load_plain::<u64>().rotate_left(32)) | 1
}

/// A bullet's Move was called (any thread): true when it is only listed now.
pub(crate) fn list(object: Opaque) -> bool {
    shots::moves(Address::new(object.value()));
    BULLETS.list(object) || fight_move::bullets::list(object)
}

/// The Move entry when we hold it ourselves.
extern "C" fn bullet_move(object: Opaque) {
    if !list(object) {
        bullet::function::MOVE.as_c_fn::<extern "C" fn(Opaque)>()(object);
    }
}

/// C's bullet hook asks first.
extern "C" fn listed(object: Opaque) -> i32 {
    i32::from(list(object))
}

/// fight-move, between two steps: C's bullet hook asks us (or, taken back, nobody) although the bullets are not ours.
pub(crate) fn ask(on: bool) {
    if ON.load(Relaxed) == 0 {
        hooks::set(hooks::BULLET, if on { listed as *const () as usize } else { 0 });
    }
}

/// This thread flies a bullet of part 1.
pub(super) fn casting() -> bool {
    BULLETS.mine(Part::Parallel).is_some()
}

/// The same for C's cast hook (hit_native), which then takes only the ray and leaves the rest for the main thread.
extern "C" fn c_casting() -> i32 {
    i32::from(casting())
}

/// The ray of a part 1 bullet: a hit is due (does not return), a miss is kept.
extern "C" fn cast(system: usize, origin: *const f32, ray: *const f32, tail: *const usize, hit: i32) {
    let Some(i) = BULLETS.mine(Part::Parallel) else { return };
    if hit != 0 {
        BULLETS.abandon(i, Why::Hit as usize);
    }
    let kept = Kept {
        system,
        origin: Address::new(origin as usize).load_plain(),
        ray: Address::new(ray as usize).load_plain(),
        tail: Address::new(tail as usize).load_plain(),
    };
    KEPT.set_at(i, kept);
    BULLETS.note(i, CAST);
}

/// A part 1 bullet meets an effect that is over: due.
pub(super) fn leave_prune() {
    if let Some(i) = BULLETS.mine(Part::Parallel) {
        BULLETS.abandon(i, Why::Prune as usize);
    }
}

/// OnHit's call sites: nothing hits in part 1 (when hit_native's hook does not see the cast).
extern "C" fn on_hit(shot: usize, target: usize, pose: usize, normal: usize, now: f64) {
    if let Some(i) = BULLETS.mine(Part::Parallel) {
        BULLETS.abandon(i, Why::Hit as usize);
    }
    game::<OnHit>(n::ON_HIT)(shot, target, pose, normal, now);
}

/// The stub of both sites.
pub(super) fn stub() -> Code {
    Code::of::<OnHit>(on_hit)
}

/// Why a bullet cannot fly on a worker at all.
fn refused(shot: Address, i: usize) -> Option<Why> {
    if BULLETS.twice(i) {
        return Some(Why::Twice);
    }
    if entry::c_api::on_hold() != 0 {
        return Some(Why::Held);
    }
    let data = Address::new(game::<Defaults>(n::DEFAULTS_OF)(shot.offset(n::MACRO).load_plain::<usize>()));
    if data.offset(n::OVER_TIME).load_plain::<f64>() > -0.9999 {
        return Some(Why::Attached);
    }
    if data.offset(n::BEAM).load_plain::<u8>() != 0 {
        return Some(Why::Beam);
    }
    let left = data
        .offset(n::MAX_HITS)
        .load_plain::<u32>()
        .wrapping_sub(shot.offset(bullet::HITS).load_plain::<u32>());
    let ricochets = data.offset(n::RICOCHET).load_plain::<f32>().abs() >= 0.0001;
    (!ricochets && left > 1).then_some(Why::Pierce)
}

/// Part 1's jobs.
fn jobs(k: usize, first: usize, end: usize) {
    for i in first..end {
        let object = BULLETS.item(i).object;
        BULLETS.clear(i);
        if let Some(why) = refused(Address::new(object), i) {
            BULLETS.due(i, why as usize);
            continue;
        }
        BULLETS.turn(i, || {
            if escape::run(k, bullet::function::MOVE.entry(), object, 0) {
                BULLETS.note(i, batch::QUIET);
            }
        });
    }
}

/// Part 2 for one bullet; true: it hit nothing.
fn finish(i: usize) -> bool {
    let object = BULLETS.item(i).object;
    let state = BULLETS.state(i);
    if state & batch::QUIET == 0 {
        BULLETS.turn(i, || run_move(object));
        return false;
    }
    entry::c_api::note(Opaque::of_value(object));
    if state & CAST != 0 {
        RAYS.fetch_add(1, Relaxed);
        let kept = KEPT.at(i);
        if let Some(claims) = hooks::get(hooks::CLAIMS).as_c_fn::<Claims>() {
            claims(object, kept.system, kept.origin.as_ptr(), kept.ray.as_ptr(), kept.tail.as_ptr());
        }
    }
    true
}

/// Before the walk: bullets list themselves.
pub(super) fn before() {
    if ON.load(Relaxed) != 0 {
        BULLETS.open();
    }
}

/// After the walk: what is to be done.
pub(super) const SIDE: batch::Side =
    batch::Side { batch: &BULLETS, jobs, joined: || (), over: |_| false, told: |state| state, finish };

/// The bytes of site `s`: X4's and ours (`jump` = the page's jump number).
fn bytes(page: Page, s: usize, jump: usize) -> Option<([u8; 5], [u8; 5])> {
    let at = image::address(n::HIT_SITES[s]);
    let of = |to: Address| {
        let rel = patch::rel32(at, to);
        i32::try_from(rel).ok().map(|_| patch::call_bytes(rel))
    };
    Some((of(image::address(n::ON_HIT))?, of(escape::jump_at(page, jump)?)?))
}

/// Our Move's address.
fn hook() -> Address {
    Address::new(bullet_move as *const () as usize)
}

/// Frame thread, between two steps, the page ready: both sites or none; `jump` = the first one's jump number.
pub(super) fn install(page: Page, jump: usize) -> bool {
    let intact = (0..n::HIT_SITES.len()).all(|s| {
        image::mapped(n::HIT_SITES[s])
            && bytes(page, s, jump + s)
                .is_some_and(|(x4, _)| image::address(n::HIT_SITES[s]).read::<[u8; 5]>() == Some(x4))
    });
    if !intact || !image::mapped(n::BULLET_ENTRY) {
        return false;
    }
    let (at, x4) = (image::address(n::BULLET_ENTRY), bullet::function::MOVE.entry());
    let mut ok = swap(page, jump, true);
    if ok && at.read::<Address>() == Some(x4) {
        ok = patch::swap_entry(at, x4, hook());
        ENTRY.set(ok);
    }
    if ok {
        ON.store(1, Release);
        hooks::set(hooks::BULLET, listed as *const () as usize);
        hooks::set(hooks::RAY, cast as *const () as usize);
        hooks::set(hooks::CASTING, c_casting as *const () as usize);
    } else {
        restore(page, jump);
    }
    ok
}

/// Swap both sites to ours (`on`) or back.
fn swap(page: Page, jump: usize, on: bool) -> bool {
    let Some(held) = patch::freeze() else { return false };
    let mut ok = true;
    for (s, &site) in n::HIT_SITES.iter().enumerate() {
        let bit = 1 << s;
        if (ROUTED.get() & bit != 0) == on {
            continue;
        }
        let done = bytes(page, s, jump + s).is_some_and(|(x4, ours)| {
            let (from, to) = if on { (x4, ours) } else { (ours, x4) };
            patch::cas_bytes(site, &from, &to)
        });
        if done {
            ROUTED.set(ROUTED.get() ^ bit);
        }
        ok &= done;
    }
    held.thaw();
    ok
}

/// The gate's stop (or a failed install): X4's calls back.
pub(super) fn restore(page: Page, jump: usize) -> bool {
    ON.store(0, Release);
    hooks::set(hooks::BULLET, 0);
    hooks::set(hooks::CASTING, 0);
    let entry = image::address(n::BULLET_ENTRY);
    if ENTRY.get() && patch::swap_entry(entry, hook(), bullet::function::MOVE.entry()) {
        ENTRY.set(false);
    }
    (ROUTED.get() == 0 || swap(page, jump, false)) && !ENTRY.get()
}

/// Fields fb_* of the bullets.
pub(super) fn fields(row: &mut Row<'_>) {
    const NAMES: [&str; 12] = [
        "fb_steps",
        "fb_shots",
        "fb_quiet",
        "fb_gone",
        "fb_full",
        "fb_digest",
        "fb_ns_sort",
        "fb_ns_par",
        "fb_ns_ser",
        "fb_ns_due",
        "fb_no_key",
        "fb_alike",
    ];
    BULLETS.fields(row, NAMES, &REASONS);
    row.u64("fb_rays", RAYS.load(Relaxed));
}
