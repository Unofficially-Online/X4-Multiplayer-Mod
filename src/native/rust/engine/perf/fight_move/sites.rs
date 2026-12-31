//! X4's functions the batch needs a hand on. Listed for later: Object::CheckZoneChange, Weapon::Move, the bodies a
//! ship's Move gives up or makes, the sign of a ship nobody owns. The others give an answer and run in the order of
//! the walk. Outside a batch each hook is one load and X4's own code (but `turned_hook`: always one thread at a time).
//! A ship that has its turn keeps it to its end. So the sound manager's trees (voices by sound, voices by the object
//! they come from), which X4 changes and walks without a lock, are one ship's at a time from the first of these on: the
//! look-up a sound's start begins with (before it walks both trees), a voice's place in them, its way out.
//! Entry bytes: the same in 9.00 and 634655 (no address in them); the build map gives each image's place.
use core::sync::atomic::{
    AtomicBool, AtomicU32, AtomicU64,
    Ordering::{AcqRel, Acquire, Relaxed, Release},
};

use x4::c::Opaque;
use x4::data::event_source::function::POST_EVENT;
use x4::data::{component, destructible};
use x4::hook::Code;
use x4::patch::{self, CodePage};
use x4::{Address, Cell, Row, gate, image, mem, os, thread};

use super::batch::{Both, in_order, participating, walks};
use super::later::{Kind, TIMED_EVERY, later, timed};
use crate::determinism::attention::attention::refresh_now;
use crate::determinism::navigation::nav::upkeep_now;
use crate::perf::pipe_sound;
use crate::perf::pose_guard;

/// Up to eight integer arguments, handed through (X4's take fewer; a double among them stands on the stack).
type Raw8 = extern "C" fn(usize, usize, usize, usize, usize, usize, usize, usize) -> usize;
/// The voice maker's fifteen, and one to spare.
#[rustfmt::skip]
type Raw16 = extern "C" fn(usize, usize, usize, usize, usize, usize, usize, usize, usize, usize, usize, usize, usize,
    usize, usize, usize) -> usize;
/// ComponentFactory::Create's seventeen.
#[rustfmt::skip]
type Raw17 = extern "C" fn(usize, usize, usize, usize, usize, usize, usize, usize, usize, usize, usize, usize, usize,
    usize, usize, usize, usize) -> usize;
/// A component's Move.
type MoveFn = extern "C" fn(Opaque);
/// The end or the beginning of an object's bodies.
type BodyFn = extern "C" fn(usize);
/// How far a part is turned: the part, its ship's place, the time (third, float register); a float.
type TurnedFn = extern "C" fn(usize, usize, f64) -> f64;
/// The hooks' jumps and X4's first instructions.
type Page = CodePage<4096>;

/// Between two sites on the page.
const STRIDE: u32 = 64;
/// From a site's jump to X4's moved instructions.
const BACK: u32 = 16;

/// One entry.
struct Spec {
    /// Its 9.00 RVA.
    rva: u32,
    /// Whole instructions moved to the page, without a relative operand.
    len: usize,
    /// SHA-256 of its first 16 bytes.
    digest: &'static core::ffi::CStr,
}

/// The entries.
const SITES: usize = 17;
/// Object::CheckZoneChange.
const ZONE: usize = 0;
/// U::Weapon::Move: with perf::fight_guns on, only a gun its list leaves out comes here.
const WEAPON: usize = 1;
/// ComponentFactory::Create.
const CREATE: usize = 2;
/// The voice maker under the sound start.
const VOICE: usize = 3;
/// The voice tree's insert.
const VOICE_TREE: usize = 4;
/// Sector::GetOrCreateZoneAt.
const ZONE_MAKE: usize = 5;
/// The poster of attacked events (an append to the attacker's list).
const ATTACKED: usize = 6;
/// The insert into the first tree of recent objects.
const RECENT: usize = 7;
/// The erase from / insert into the second.
const RECENT_TWO: usize = 8;
/// The look-up of a sound's definition: the start of a sound asks for it first, then it walks the trees.
const SOUND_ASK: usize = 9;
/// A voice that ends leaves the tree of its object.
const VOICE_END: usize = 10;
/// All voices of an object that goes away.
const VOICES_GONE: usize = 11;
/// Destructible::DestroyPhysicsBodies.
const BODY_OFF: usize = 12;
/// Destructible::CreatePhysicsBodies.
const BODY_ON: usize = 13;
/// The sign of a ship nobody owns any more (a signal leak to claim it by), from its own Move near a player: a new
/// object, put where rays through the scene find room.
const CLAIM: usize = 14;
/// How far its ship's flight turns a part (`turned_hook`).
const TURNED: usize = 15;
/// A dock's order for a new walk mesh, into one list for all (only with `stations`).
const MESH: usize = 16;

/// Where Ship::Move goes on when it has given its bodies up, and when it has made them (9.00 RVAs).
const MOVE_GAVE_UP: u32 = 0x7cc905;
/// See `MOVE_GAVE_UP`.
const MOVE_MADE: u32 = 0x7cc8f2;
/// The two calls in front of them, through the slots of the entries `BODY_OFF` and `BODY_ON`.
const MOVE_CALLS: [(u32, [u8; 6]); 2] =
    [(MOVE_GAVE_UP - 6, [0xff, 0x90, 0x48, 0x1c, 0, 0]), (MOVE_MADE - 6, [0xff, 0x90, 0x40, 0x1c, 0, 0])];
/// In the function of `TURNED`: `cmp [rip + d], rax`, whether the flight numbers X4 keeps are this ship's.
const KEPT_ASKED: (u32, [u8; 3]) = (0x757865, [0x48, 0x39, 0x05]);
/// There too: `mov [rip + d], rax`, whose they are from now on.
const KEPT_WRITTEN: (u32, [u8; 3]) = (0x75788b, [0x48, 0x89, 0x05]);
/// Object::WantsPhysicsBody in a vtable: what Ship::Move asks before either call.
const WANTS_BODY: usize = 1019 * 8;

/// In the order of the constants above.
#[rustfmt::skip]
const SPECS: [Spec; SITES] = [
    Spec { rva: 0x6d2870, len: 5, digest: c"912e38325ea44e3446b14ccd8842a8da95013323c5e537d433d6b436aa52f3f4" },
    Spec { rva: 0x8132d0, len: 7, digest: c"1cf08f4dadefbd2e98e9c1e961041f511a40b69bc3870a6efb08b8233c6d2558" },
    Spec { rva: 0x8e0250, len: 5, digest: c"c7aac4f2213af2f3a9b2c10e768a804d20e24c60637edf2ddb08e679e705a920" },
    Spec { rva: 0x14eed60, len: 7, digest: c"ce6d697642cf3c8f1c53668108aac07b488f39535de75b13a2def632d8e683d8" },
    Spec { rva: 0x14f60a0, len: 5, digest: c"dc040ae741d1f2424277b5602b20a4ee8990a2a26b133d3bd74f19bcd3062508" },
    Spec { rva: 0x7861f0, len: 5, digest: c"160d38dd8359f780e86f2280907ad9417d46361a72ddd043e19b5d27aff892de" },
    Spec { rva: 0x51ff10, len: 5, digest: c"cf098b463a32418b64d4a7ed019882f7d7c281e2f4e9a905592e001303cc7605" },
    Spec { rva: 0x8403d0, len: 7, digest: c"43841b795960115dce13b4677be284f8df7cbb6e29714a2e251c47f13bd87655" },
    Spec { rva: 0x840660, len: 5, digest: c"e13ff462307d259c7160b763a0fc4f175add7aec3c36c972b013d0ea39ac7cb7" },
    Spec { rva: 0x14ee980, len: 5, digest: c"46f1e3ed0f8794d2b9f2468ff6428b7b97974c96bb117f0794077f8c59726442" },
    Spec { rva: 0x14f75c0, len: 5, digest: c"58c3bbe9fdcff50a0386a1db4718d13d4cf344e351ef1381e1215300338104c8" },
    Spec { rva: 0x14f6c50, len: 5, digest: c"e83d15388f5f71ff5c0995d50c753902e03e272b3240210e2708dff37d120657" },
    Spec { rva: 0x51bc80, len: 5, digest: c"cc42c0bc351fedeea108f928801f827376f07b4839781d742e1666b043fdbed9" },
    Spec { rva: 0x51bb90, len: 6, digest: c"474759d103acf7f8bfedc1d5690777185528fba2cad9b78673f00fdd5e70ca0d" },
    Spec { rva: 0x7d6b50, len: 7, digest: c"34cb47ad58f1641f10a96d8604aad9be4d71f0273ccd943ec1879b064b35e38e" },
    Spec { rva: 0x757620, len: 7, digest: c"5cfc5dfb43cd01dc7f4e7903eaed7a44b133334716b77e33228bbd5c0a9fd734" },
    Spec { rva: 0x75b440, len: 7, digest: c"c6893df26a5559e985323bb1135a7c280e5e1bc09b45a797de3dda7d273353ad" },
];

/// One prepared entry.
#[derive(Clone, Copy)]
struct Site {
    /// Where it is in the running image.
    at: Address,
    /// X4's bytes (the first `len` of the spec).
    original: [u8; 8],
    /// Our jump, filled up to `len`.
    jump: [u8; 8],
}

/// Prepared once; the page is never written again after a call can reach it.
static HOOKS: Cell<Option<(Page, [Option<Site>; SITES])>> = Cell::new(None);
/// `HOOKS` is there for any thread: `overlaps` and `unpatch_copy` ask this first.
static PREPARED: AtomicBool = AtomicBool::new(false);
/// The entries that hold our jump.
static INSTALLED: AtomicU32 = AtomicU32::new(0);
/// The entry (1-based) that was not X4's when it was needed; 0 none.
static REFUSED: AtomicU32 = AtomicU32::new(0);
/// Zone checks inside a batch with other arguments than the Move's (they run in order).
static ODD_ZONE: Both = Both::new();
/// Calls that ran in order, by entry.
static ORDERED: [Both; SITES] = [const { Both::new() }; SITES];

/// Bodies given up and made after a batch.
static BODIES: [Both; 2] = [const { Both::new() }; 2];
/// Listed ships that needed neither when their turn came (a call before it had seen to them).
static BODY_SAME: Both = Both::new();

/// X4MP_FIGHT_MOVE_SOUND_TEST (tests): each change of the sound trees takes a millisecond longer; 1 with the turn, 2 as
/// before it (only a new voice's place waits: r2e's crash).
static SOUND_TEST: Cell<u32> = Cell::new(0);
/// `SOUND_TEST`: the ends and the look-ups without the turn.
const OLD_WAY: u32 = 2;
/// X4MP_FIGHT_MOVE_BODY_TEST (tests): a body given up or made inside a batch waits up to a millisecond for a second
/// thread that does the same; 1 with the cure (nobody can come), 2 as before it (gate row 204's crash).
static BODY_TEST: Cell<u32> = Cell::new(0);
/// The longer change of a test.
const HOLD_NS: u64 = 1_000_000;

/// Who changes the sound trees.
struct Trees {
    /// Threads inside a change.
    inside: AtomicU32,
    /// Changes that found another thread inside one (the turn's proof: 0).
    two: AtomicU64,
}
/// The sound manager's.
static TREES: Trees = Trees { inside: AtomicU32::new(0), two: AtomicU64::new(0) };
/// The scene's contacts and bodies, changed by a body given up or made.
static SCENE: Trees = Trees { inside: AtomicU32::new(0), two: AtomicU64::new(0) };

impl Trees {
    /// One change; `long` holds it for a test.
    fn change<T>(&self, long: bool, body: impl FnOnce() -> T) -> T {
        self.two.fetch_add(u64::from(self.inside.fetch_add(1, AcqRel) != 0), Relaxed);
        if long {
            let end = os::now_ns() + HOLD_NS;
            while os::now_ns() < end {
                thread::yield_processor();
            }
        }
        let out = body();
        self.inside.fetch_sub(1, AcqRel);
        out
    }

    /// One change that waits for a second thread inside, at most `HOLD_NS`, so that both begin at once (a test).
    fn meet<T>(&self, body: impl FnOnce() -> T) -> T {
        self.two.fetch_add(u64::from(self.inside.fetch_add(1, AcqRel) != 0), Relaxed);
        let end = os::now_ns() + HOLD_NS;
        while self.inside.load(Acquire) < 2 && os::now_ns() < end {
            thread::yield_processor();
        }
        let out = body();
        self.inside.fetch_sub(1, AcqRel);
        out
    }
}

/// The tests' switches, before the entries are ours.
pub(super) fn set_tests(sound: u32, body: u32) {
    SOUND_TEST.set(sound);
    BODY_TEST.set(body);
}

/// Where X4 keeps the number of the ship asked last (`turned_hook`), as its own code names it in the running image.
static KEPT: Cell<usize> = Cell::new(0);
/// Time in `turned_hook` inside walks and batches, the wait for the lock with it, from every timed walk.
static TURNED_NS: AtomicU64 = AtomicU64::new(0);

/// What the seven bytes at `at` name, if they begin as expected: `at`, the instruction's length, its distance.
fn named(at: usize, bytes: [u8; 7], begin: [u8; 3]) -> Option<usize> {
    let [a, b, c, distance @ ..] = bytes;
    ([a, b, c] == begin)
        .then(|| (at + bytes.len()).wrapping_add_signed(i32::from_le_bytes(distance) as isize))
}

/// `KEPT` from X4's code: the two instructions name the same place.
fn kept() -> Option<usize> {
    let [asked, written] = [KEPT_ASKED, KEPT_WRITTEN].map(|(rva, begin)| {
        let at = image::address(rva);
        let bytes = at.read::<[u8; 7]>().filter(|_| image::mapped(rva))?;
        named(at.value(), bytes, begin)
    });
    asked.filter(|_| asked == written)
}

/// The next question works the numbers out anew. Who asked last hangs on the clock while a batch runs, so a ship found
/// numbers from before its flight changed on one PC and took new ones on another. Under the lock of `turned_hook`.
fn forget_kept() {
    Address::new(KEPT.get()).store_plain(0_u64);
}

/// Frame thread, before the walk's batch and behind it: what is asked from here on hangs on no thread's clock.
pub(super) fn forget_turned() {
    if KEPT.get() != 0 {
        pose_guard::locked(forget_kept);
    }
}

/// The hook of entry `i`.
fn wrapper(i: usize) -> Code {
    match i {
        ZONE => Code::of::<Raw8>(zone_hook),
        WEAPON => Code::of::<MoveFn>(weapon_hook),
        CREATE => Code::of::<Raw17>(create_hook),
        VOICE => Code::of::<Raw16>(voice_hook),
        VOICE_TREE => Code::of::<Raw8>(voice_tree_hook),
        ZONE_MAKE => Code::of::<Raw8>(zone_make_hook),
        ATTACKED => Code::of::<Raw8>(attacked_hook),
        RECENT => Code::of::<Raw8>(recent_hook),
        RECENT_TWO => Code::of::<Raw8>(recent_two_hook),
        SOUND_ASK => Code::of::<Raw8>(sound_ask_hook),
        VOICE_END => Code::of::<Raw8>(voice_end_hook),
        VOICES_GONE => Code::of::<Raw8>(voices_gone_hook),
        BODY_OFF => Code::of::<unsafe extern "C" fn()>(x4fm_body_off),
        BODY_ON => Code::of::<unsafe extern "C" fn()>(x4fm_body_on),
        CLAIM => Code::of::<Raw8>(claim_hook),
        TURNED => Code::of::<TurnedFn>(turned_hook),
        _ => Code::of::<Raw8>(mesh_hook),
    }
}

/// The jump of entry `i`, when the page is near enough.
fn jump(at: Address, page: Page, i: usize, len: usize) -> Option<[u8; 8]> {
    let rel = patch::rel32(at, page.address_at(i as u32 * STRIDE)?);
    i32::try_from(rel).ok()?;
    let mut out = [0xcc; 8];
    out[..5].copy_from_slice(&patch::jump_bytes(rel));
    out[len..].fill(0);
    Some(out)
}

/// X4's bytes at every entry, the page and the jumps. An entry held by somebody else: None (a gun that is not listed
/// would aim and fire inside the batch).
fn prepare() -> Option<(Page, [Option<Site>; SITES])> {
    let mut found = [None; SITES];
    for (i, spec) in SPECS.iter().enumerate() {
        if i == MESH && !super::stations::requested() {
            continue;
        }
        let at = image::address(spec.rva);
        let bytes = at.read::<[u8; 16]>().filter(|b| image::mapped(spec.rva) && mem::hash_ok(b, spec.digest));
        if bytes.is_none() {
            REFUSED.store(i as u32 + 1, Relaxed);
            return None;
        }
        found[i] = bytes.map(|b| {
            let mut original = [0; 8];
            original[..spec.len].copy_from_slice(&b[..spec.len]);
            (at, original)
        });
    }
    let Some(place) = kept() else {
        REFUSED.store(SITES as u32 + 1, Relaxed);
        return None;
    };
    KEPT.set(place);
    let page = Page::near(&POST_EVENT, |page| {
        found
            .iter()
            .enumerate()
            .all(|(i, f)| f.is_none_or(|(at, _)| jump(at, page, i, SPECS[i].len).is_some()))
    })?;
    let mut sites = [None; SITES];
    for (i, f) in found.iter().enumerate() {
        let Some((at, original)) = *f else { continue };
        sites[i] = Some(Site { at, original, jump: jump(at, page, i, SPECS[i].len)? });
    }
    let written = page.write(|w| {
        sites.iter().enumerate().all(|(i, site)| {
            let (offset, len) = (i as u32 * STRIDE, SPECS[i].len);
            site.is_none_or(|s: Site| {
                w.jump(offset, wrapper(i))
                    && w.trampoline(offset + BACK, &s.original[..len], s.at.offset(len))
            })
        })
    });
    written.then_some((page, sites))
}

/// Put our jump in (or X4's bytes back) at entry `i`.
fn exchange(site: Site, i: usize, install: bool) -> bool {
    let (bit, len) = (1 << i, SPECS[i].len);
    let mask = INSTALLED.load(Acquire);
    if (mask & bit != 0) == install {
        return true;
    }
    let (old, new) = if install { (site.original, site.jump) } else { (site.jump, site.original) };
    let base = Address::new(image::base() as usize);
    if !patch::swap_block(base, SPECS[i].rva, &old[..len], &new[..len]) {
        return false;
    }
    INSTALLED.store(mask ^ bit, Release);
    true
}

/// Frame thread, between two steps: all entries or none.
pub(super) fn install() -> bool {
    let Some(hooks) = HOOKS.get().or_else(prepare) else { return false };
    HOOKS.set(Some(hooks));
    PREPARED.store(true, Release);
    let Some(frozen) = patch::freeze() else { return false };
    let mut ok = true;
    for (i, site) in hooks.1.iter().enumerate() {
        ok = ok && site.is_none_or(|s| exchange(s, i, true));
    }
    frozen.thaw();
    ok
}

/// X4's bytes back, in reverse order.
pub(super) fn restore() -> bool {
    if INSTALLED.load(Acquire) == 0 {
        return true;
    }
    let Some(hooks) = HOOKS.get() else { return false };
    let Some(frozen) = patch::freeze() else { return false };
    let mut ok = true;
    for (i, site) in hooks.1.iter().enumerate().rev() {
        ok = site.is_none_or(|s| exchange(s, i, false)) && ok;
    }
    frozen.thaw();
    ok
}

/// Where our `length` bytes from `at` on and the `bytes` from `source` on meet: the first one's place in ours and in
/// the range, their number.
fn meet(at: usize, length: usize, source: usize, bytes: usize) -> Option<(usize, usize, usize)> {
    let (low, high) = (at.max(source), at.saturating_add(length).min(source.saturating_add(bytes)));
    (low < high).then(|| (low - at, low - source, high - low))
}

/// The prepared entries, each with its length.
fn prepared() -> impl Iterator<Item = (Site, usize)> {
    let hooks = if PREPARED.load(Acquire) { HOOKS.get() } else { None };
    hooks.into_iter().flat_map(|(_, sites)| {
        sites.into_iter().zip(&SPECS).filter_map(|(site, spec)| site.map(|site| (site, spec.len)))
    })
}

/// One of our jumps stands inside `[source, source + bytes)`. For the gate's view of X4's own bytes
/// (core/gate/view.h, `core::gate::originals_restore`): a pin over a function we enter, compared after the first
/// step (a join, a resync), reads X4's bytes there (`pilot_attack` 0x51ff10, `pilot_fire` 0x8132d0, `virtual_players`
/// 0x8e0250).
pub fn overlaps(source: Address, bytes: usize) -> bool {
    prepared().any(|(site, len)| {
        meet(site.at.value(), len, source.value(), bytes).is_some()
            && site.at.load_plain::<[u8; 8]>()[..len] == site.jump[..len]
    })
}

/// Our jumps undone in `copy`, the bytes read at `source`. Only the exact bytes of our jump: a write of anybody else
/// stays visible.
pub fn unpatch_copy(source: Address, copy: &mut [u8]) {
    for (site, len) in prepared() {
        let Some((from, to, n)) = meet(site.at.value(), len, source.value(), copy.len()) else { continue };
        if copy[to..to + n] == site.jump[from..from + n] {
            copy[to..to + n].copy_from_slice(&site.original[from..from + n]);
        }
    }
}

/// The image test (a private copy of X4's image): `on` puts every entry in, else every entry back. 0 when all holds,
/// else the number of the first thing that did not.
pub fn image_test(on: bool) -> u32 {
    if !on {
        let back = restore()
            && prepared().all(|(site, len)| {
                site.at.load_plain::<[u8; 8]>()[..len] == site.original[..len] && !overlaps(site.at, len)
            });
        PREPARED.store(false, Release);
        let page = HOOKS.get().map(|(page, _)| page);
        HOOKS.set(None);
        page.inspect(|page| page.free()); // left there it moves the next copy, and the stack tables' rooms run out
        return if back { 0 } else { 4 };
    }
    if INSTALLED.load(Acquire) != 0 || HOOKS.get().is_some() {
        return 1;
    }
    if !install() || prepared().count() + 1 < SITES {
        return 2;
    }
    if !MOVE_CALLS.iter().all(|(rva, bytes)| image::mapped(*rva) && image::bytes_are(*rva, bytes)) {
        return 3;
    }
    for (i, (site, len)) in prepared().enumerate() {
        let mut copy = site.at.load_plain::<[u8; 8]>();
        if copy[..len] != site.jump[..len] || !overlaps(site.at, 1) || overlaps(site.at.offset(len), 1) {
            return 10 + i as u32;
        }
        unpatch_copy(site.at, &mut copy);
        if copy[..len] != site.original[..len] {
            return 30 + i as u32;
        }
    }
    0
}

/// The two entries a sound's start and an object's end come by hold our jump (`pipe_sound::turn` asks in them).
pub(super) fn hold_voices() -> bool {
    let both = (1 << SOUND_ASK) | (1 << VOICES_GONE);
    INSTALLED.load(Acquire) & both == both
}

/// X4's own code of entry `i`.
fn original(i: usize) -> Address {
    let (page, _) = HOOKS.get().expect("fight_move page");
    page.address_at(i as u32 * STRIDE + BACK).expect("fight_move trampoline")
}

/// X4's eight-argument function of entry `i`, in the order of the walk inside a batch.
fn ordered8(i: usize, a: [usize; 8]) -> usize {
    let call = original(i).as_c_fn::<Raw8>().expect("entry");
    if participating() {
        ORDERED[i].add(1);
    }
    in_order(|| call(a[0], a[1], a[2], a[3], a[4], a[5], a[6], a[7]))
}

/// The ship's zone: the Move's own check (0, 0) is listed, its answer is not read there.
#[rustfmt::skip]
extern "C" fn zone_hook(a: usize, b: usize, c: usize, d: usize, e: usize, f: usize, g: usize, h: usize) -> usize {
    if participating() {
        if b as u8 == 0 && c as u8 == 0 && later(Kind::Zone, a, 0) {
            return 0;
        }
        ODD_ZONE.add(1);
        return ordered8(ZONE, [a, b, c, d, e, f, g, h]);
    }
    original(ZONE).as_c_fn::<Raw8>().expect("zone check")(a, b, c, d, e, f, g, h)
}

/// The bodies of `object`, given up or made (entry `i`). X4 gives a body up by taking its contacts out of the scene's
/// tree, without a lock, before it asks for the scene's: two ships that did so at once ended X4 (gate row 204), and
/// bodies made at once got their numbers in another order on each PC. What Ship::Move asks for (it goes on at `after`)
/// waits for the end of the batch. Any other caller needs it done when it goes on (an object that goes away or gets
/// another place, a suit that sets its new body up at once): in the order of the walk.
fn body(i: usize, object: usize, back: Address, after: u32) {
    let test = BODY_TEST.get();
    if participating() {
        if test == OLD_WAY {
            return body_change(i, object, true);
        }
        if image::rva900_of(back) == after as usize && later(Kind::Body, object, 0) {
            return;
        }
        ORDERED[i].add(1);
        return in_order(|| body_change(i, object, test != 0));
    }
    body_change(i, object, false);
}

/// X4's own work of entry `i`, `meet` for the test.
fn body_change(i: usize, object: usize, meet: bool) {
    let call = original(i).as_c_fn::<BodyFn>().expect("body");
    if meet { SCENE.meet(|| call(object)) } else { SCENE.change(false, || call(object)) }
}

/// An object gives its bodies up.
extern "C" fn body_off(object: usize, back: Address) {
    body(BODY_OFF, object, back, MOVE_GAVE_UP);
}
x4::return_address_hook!(x4fm_body_off, body_off, 1);

/// An object makes its bodies.
extern "C" fn body_on(object: usize, back: Address) {
    body(BODY_ON, object, back, MOVE_MADE);
}
x4::return_address_hook!(x4fm_body_on, body_on, 1);

/// What a ship that `wants` bodies (or does not) and `has` them (or does not) is due: the entry, if any.
fn due(wants: bool, has: bool) -> Option<usize> {
    match (wants, has) {
        (false, true) => Some(BODY_OFF),
        (true, false) => Some(BODY_ON),
        _ => None,
    }
}

/// Frame thread, after the batch: Ship::Move's own question about its bodies once more (a call listed before this one
/// may have changed the answer, as in X4's walk), and what follows from it.
fn body_now(object: usize) {
    let ship = Address::new(object);
    let slot = ship.load_plain::<Address>().offset(WANTS_BODY);
    let wants = slot.load_plain::<Address>().as_c_fn::<extern "C" fn(usize) -> u8>().expect("wants a body");
    let has = ship.offset(destructible::PHYSICS_RECORDS).load_plain::<usize>() != 0;
    let Some(i) = due(wants(object) != 0, has) else {
        BODY_SAME.add(1);
        return;
    };
    BODIES[i - BODY_OFF].add(1);
    body_change(i, object, BODY_TEST.get() != 0);
}

/// The sign of a ship nobody owns: after the batch. Ship::Move does not read an answer.
#[rustfmt::skip]
extern "C" fn claim_hook(a: usize, b: usize, c: usize, d: usize, e: usize, f: usize, g: usize, h: usize) -> usize {
    if later(Kind::Claim, a, 0) {
        return 0;
    }
    ordered8(CLAIM, [a, b, c, d, e, f, g, h])
}

/// How far its ship's flight turns a part (an engine, mostly). X4 works it out of the numbers of ONE ship and time,
/// kept for the whole game, and out of a block per model, made at its first use and freed if there is one by then: two
/// threads at once take each other's ship, or a block that is gone. One thread at a time, batch or not. The lock is
/// the one of the players' poses: this asks for poses inside, so a lock of its own could close a ring with that one.
/// Inside a batch every question works the ship's numbers out anew (`forget_kept`). In the walk before it too: some
/// ships move there (a player aboard, leaving a dock), and whose numbers they find is not the same on every PC.
extern "C" fn turned_hook(part: usize, place: usize, time: f64) -> f64 {
    let call = original(TURNED).as_c_fn::<TurnedFn>().expect("turned part");
    if participating() {
        ORDERED[TURNED].add(1);
    } else if !(walks() && gate::on_frame_thread()) {
        return pose_guard::locked(|| call(part, place, time));
    }
    let start = if timed() { os::now_ns() } else { 0 };
    let turned = pose_guard::locked(|| {
        forget_kept();
        call(part, place, time)
    });
    if start != 0 {
        TURNED_NS.fetch_add(os::now_ns().saturating_sub(start) * TIMED_EVERY, Relaxed);
    }
    turned
}

/// A gun aims and fires after the batch, when every ship stands where this step puts it.
extern "C" fn weapon_hook(this: Opaque) {
    if !later(Kind::Weapon, this.value(), 0) {
        original(WEAPON).as_c_fn::<MoveFn>().expect("weapon move")(this);
    }
}

/// A new object: its IDs and its place in its parent's list.
#[rustfmt::skip]
#[allow(clippy::too_many_arguments)]
extern "C" fn create_hook(a: usize, b: usize, c: usize, d: usize, e: usize, f: usize, g: usize, h: usize, i: usize,
    j: usize, k: usize, l: usize, m: usize, n: usize, o: usize, p: usize, q: usize) -> usize {
    let create = original(CREATE).as_c_fn::<Raw17>().expect("create");
    if participating() {
        ORDERED[CREATE].add(1);
    }
    in_order(|| create(a, b, c, d, e, f, g, h, i, j, k, l, m, n, o, p, q))
}

/// A new voice.
#[rustfmt::skip]
#[allow(clippy::too_many_arguments)]
extern "C" fn voice_hook(a: usize, b: usize, c: usize, d: usize, e: usize, f: usize, g: usize, h: usize, i: usize,
    j: usize, k: usize, l: usize, m: usize, n: usize, o: usize, p: usize) -> usize {
    let make = original(VOICE).as_c_fn::<Raw16>().expect("voice");
    if participating() {
        ORDERED[VOICE].add(1);
    }
    in_order(|| make(a, b, c, d, e, f, g, h, i, j, k, l, m, n, o, p))
}

/// The hooks that only put X4's function in order.
macro_rules! ordered_hook {
    ($($(#[$doc:meta])* $name:ident = $site:ident;)*) => {$(
        $(#[$doc])*
        #[rustfmt::skip]
        #[allow(clippy::too_many_arguments)]
        extern "C" fn $name(a: usize, b: usize, c: usize, d: usize, e: usize, f: usize, g: usize, h: usize) -> usize {
            ordered8($site, [a, b, c, d, e, f, g, h])
        }
    )*};
}
ordered_hook! {
    /// A temporary zone.
    zone_make_hook = ZONE_MAKE;
    /// Who attacked whom.
    attacked_hook = ATTACKED;
    /// The first tree of recent objects.
    recent_hook = RECENT;
    /// The second.
    recent_two_hook = RECENT_TWO;
    /// The mesh order.
    mesh_hook = MESH;
}

/// A change of the sound trees (or the look-up before a walk through them) in the order of the walk.
fn sound(i: usize, a: [usize; 8]) -> usize {
    if i == SOUND_ASK || i == VOICES_GONE {
        pipe_sound::turn::touch(); // X4's UI move on its helper, beside the sound update
    }
    let call = original(i).as_c_fn::<Raw8>().expect("entry");
    let call = || call(a[0], a[1], a[2], a[3], a[4], a[5], a[6], a[7]);
    if !participating() {
        return call();
    }
    ORDERED[i].add(1);
    let test = SOUND_TEST.get();
    // The object's end calls its voices' ends one by one: those are the changes.
    let change = || match i {
        VOICE_TREE | VOICE_END => TREES.change(test != 0, call),
        _ => call(),
    };
    if test == OLD_WAY && i != VOICE_TREE {
        return change();
    }
    in_order(change)
}

/// The sound hooks.
macro_rules! sound_hook {
    ($($(#[$doc:meta])* $name:ident = $site:ident;)*) => {$(
        $(#[$doc])*
        #[rustfmt::skip]
        #[allow(clippy::too_many_arguments)]
        extern "C" fn $name(a: usize, b: usize, c: usize, d: usize, e: usize, f: usize, g: usize, h: usize) -> usize {
            sound($site, [a, b, c, d, e, f, g, h])
        }
    )*};
}
sound_hook! {
    /// The voice's place in the trees.
    voice_tree_hook = VOICE_TREE;
    /// The start of a sound.
    sound_ask_hook = SOUND_ASK;
    /// The end of a voice.
    voice_end_hook = VOICE_END;
    /// The end of an object's voices.
    voices_gone_hook = VOICES_GONE;
}

/// The object's Move through its own vtable, as its parent's walk calls it (all our hooks in that entry included).
pub(super) fn move_of(object: usize) {
    let at = Address::new(object).load_plain::<usize>();
    let entry = Address::new(at).offset(component::slot::MOVE.offset()).load_plain::<Address>();
    if let Some(go) = entry.as_c_fn::<MoveFn>() {
        go(Opaque::of_value(object));
    }
}

/// Frame thread, after the batch: a listed call as X4 would have made it, through every hook of ours.
pub(super) fn run(kind: Kind, object: usize, extra: u64) {
    match kind {
        Kind::Zone => {
            original(ZONE).as_c_fn::<Raw8>().expect("zone check")(object, 0, 0, 0, 0, 0, 0, 0);
        }
        Kind::Attention => refresh_now(Address::new(object)),
        Kind::Flight => upkeep_now(Opaque::of_value(object), f64::from_bits(extra)),
        Kind::Npc | Kind::Leak | Kind::Weapon | Kind::Bay | Kind::Ship | Kind::Detector => move_of(object),
        Kind::Module => super::stations::module_attention(object),
        Kind::Body => body_now(object),
        Kind::Claim => {
            original(CLAIM).as_c_fn::<Raw8>().expect("claim sign")(object, 0, 0, 0, 0, 0, 0, 0);
        }
    }
}

/// Fields fm_*.
pub(super) fn fields(row: &mut Row<'_>) {
    row.uint("fm_sites", INSTALLED.load(Relaxed));
    row.uint("fm_site_bad", REFUSED.load(Relaxed));
    row.u64("fm_odd_zone", ODD_ZONE.common());
    row.u64("fm_o_create", ORDERED[CREATE].common());
    row.u64("fm_o_voice", ORDERED[VOICE].common() + ORDERED[VOICE_TREE].common());
    row.u64("fm_o_voice_ask", ORDERED[SOUND_ASK].common());
    row.u64("fm_o_voice_end", ORDERED[VOICE_END].common());
    row.u64("fm_o_voices_gone", ORDERED[VOICES_GONE].common());
    row.u64("fm_sound_two", TREES.two.load(Relaxed));
    if SOUND_TEST.get() != 0 {
        row.uint("fm_sound_test", SOUND_TEST.get());
    }
    row.u64("fm_o_zone", ORDERED[ZONE_MAKE].common());
    row.u64("fm_o_attacked", ORDERED[ATTACKED].common());
    row.u64("fm_o_recent", ORDERED[RECENT].common() + ORDERED[RECENT_TWO].common());
    row.u64("fm_body_off", BODIES[0].common());
    row.u64("fm_body_on", BODIES[1].common());
    row.u64("fm_body_same", BODY_SAME.common());
    row.u64("fm_o_body", ORDERED[BODY_OFF].common() + ORDERED[BODY_ON].common());
    row.u64("fm_body_two", SCENE.two.load(Relaxed));
    if BODY_TEST.get() != 0 {
        row.uint("fm_body_test", BODY_TEST.get());
    }
    row.u64("fm_turned", ORDERED[TURNED].common());
    row.u64("fm_turned_ns", TURNED_NS.load(Relaxed));
    if super::stations::requested() {
        row.u64("fm_o_mesh", ORDERED[MESH].common());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every entry has its own place in X4 and on the page.
    #[test]
    fn every_entry_is_its_own() {
        for (i, spec) in SPECS.iter().enumerate() {
            assert!((5..=8).contains(&spec.len) && spec.digest.to_bytes().len() == 64);
            assert!(SPECS[i + 1..].iter().all(|other| spec.rva != other.rva && spec.digest != other.digest));
        }
        assert!(SITES as u32 * STRIDE <= 4096 && SITES < 32);
        assert_eq!(
            [SOUND_ASK, VOICE_END, VOICES_GONE].map(|i| SPECS[i].rva),
            [0x14ee980, 0x14f75c0, 0x14f6c50]
        );
        assert_eq!(
            [BODY_OFF, BODY_ON, CLAIM, TURNED, MESH].map(|i| SPECS[i].rva),
            [0x51bc80, 0x51bb90, 0x7d6b50, 0x757620, 0x75b440]
        );
    }

    /// A body is given up when it is not wanted any more and made when it is missing, else nothing; the calls in
    /// Ship::Move stand right in front of where it goes on.
    #[test]
    fn x4s_code_names_the_kept_number() {
        let asked = [0x48, 0x39, 0x05, 0x3c, 0xaa, 0x59, 0x06];
        assert_eq!(named(0x757865, asked, KEPT_ASKED.1), Some(0x6cf22a8));
        assert_eq!(named(0x757865, asked, KEPT_WRITTEN.1), None);
        let written = [0x48, 0x89, 0x05, 0xf6, 0xff, 0xff, 0xff];
        assert_eq!(named(0x1000, written, KEPT_WRITTEN.1), Some(0x0ffd));
    }

    #[test]
    fn a_ship_gets_the_body_it_wants() {
        assert_eq!([due(false, true), due(true, false)], [Some(BODY_OFF), Some(BODY_ON)]);
        assert_eq!([due(true, true), due(false, false)], [None; 2]);
        assert_eq!(MOVE_CALLS.map(|(rva, bytes)| rva + bytes.len() as u32), [MOVE_GAVE_UP, MOVE_MADE]);
    }

    /// A range takes exactly its part of an entry, from either side.
    #[test]
    fn a_range_meets_its_part_of_an_entry() {
        let part = |from, bytes| meet(0x14_1000, 7, from, bytes);
        assert_eq!(part(0x14_0ff0, 0x262), Some((0, 0x10, 7)));
        assert_eq!(part(0x14_1003, 16), Some((3, 0, 4)));
        assert_eq!(part(0x14_0ffe, 4), Some((0, 2, 2)));
        assert_eq!([part(0x14_0ff0, 0x10), part(0x14_1007, 4), part(0x14_1000, 0)], [None; 3]);
    }

    /// Two changes one after the other are not two at once; one inside another is.
    #[test]
    fn two_changes_at_once_are_counted() {
        let trees = Trees { inside: AtomicU32::new(0), two: AtomicU64::new(0) };
        assert_eq!((trees.change(false, || 5), trees.change(true, || 6)), (5, 6));
        assert_eq!((trees.inside.load(Relaxed), trees.two.load(Relaxed)), (0, 0));
        trees.change(false, || trees.change(false, || ()));
        assert_eq!((trees.inside.load(Relaxed), trees.two.load(Relaxed)), (0, 1));
    }
}
