//! X4's functions the batch needs a hand on. Two are listed for later (Object::CheckZoneChange, Weapon::Move), the
//! others give an answer and run in the order of the walk. Outside a batch each hook is one load and X4's own code.
//! A ship that has its turn keeps it to its end. So the sound manager's trees (voices by sound, voices by the object
//! they come from), which X4 changes and walks without a lock, are one ship's at a time from the first of these on: the
//! look-up a sound's start begins with (before it walks both trees), a voice's place in them, its way out.
//! Entry bytes: the same in 9.00 and 634655 (no address in them); the build map gives each image's place.
use core::sync::atomic::{
    AtomicU32, AtomicU64,
    Ordering::{AcqRel, Acquire, Relaxed, Release},
};

use x4::c::Opaque;
use x4::data::component;
use x4::data::event_source::function::POST_EVENT;
use x4::hook::Code;
use x4::patch::{self, CodePage};
use x4::{Address, Cell, Row, image, mem, os, thread};

use super::batch::{in_order, participating};
use super::later::{Kind, later};
use crate::determinism::attention::attention::refresh_now;
use crate::determinism::navigation::nav::upkeep_now;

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
const SITES: usize = 12;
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
/// The entries that hold our jump.
static INSTALLED: AtomicU32 = AtomicU32::new(0);
/// The entry (1-based) that was not X4's when it was needed; 0 none.
static REFUSED: AtomicU32 = AtomicU32::new(0);
/// Zone checks inside a batch with other arguments than the Move's (they run in order).
static ODD_ZONE: AtomicU64 = AtomicU64::new(0);
/// Calls that ran in order, by entry.
static ORDERED: [AtomicU64; SITES] = [const { AtomicU64::new(0) }; SITES];

/// X4MP_FIGHT_MOVE_SOUND_TEST (tests): each change of the sound trees takes a millisecond longer; 1 with the turn, 2 as
/// before it (only a new voice's place waits: r2e's crash).
static SOUND_TEST: Cell<u32> = Cell::new(0);
/// `SOUND_TEST`: the ends and the look-ups without the turn.
const OLD_WAY: u32 = 2;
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
}

/// The test's switch, before the entries are ours.
pub(super) fn set_sound_test(mode: u32) {
    SOUND_TEST.set(mode);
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
        _ => Code::of::<Raw8>(voices_gone_hook),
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

/// X4's own code of entry `i`.
fn original(i: usize) -> Address {
    let (page, _) = HOOKS.get().expect("fight_move page");
    page.address_at(i as u32 * STRIDE + BACK).expect("fight_move trampoline")
}

/// X4's eight-argument function of entry `i`, in the order of the walk inside a batch.
fn ordered8(i: usize, a: [usize; 8]) -> usize {
    let call = original(i).as_c_fn::<Raw8>().expect("entry");
    if participating() {
        ORDERED[i].fetch_add(1, Relaxed);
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
        ODD_ZONE.fetch_add(1, Relaxed);
        return ordered8(ZONE, [a, b, c, d, e, f, g, h]);
    }
    original(ZONE).as_c_fn::<Raw8>().expect("zone check")(a, b, c, d, e, f, g, h)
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
        ORDERED[CREATE].fetch_add(1, Relaxed);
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
        ORDERED[VOICE].fetch_add(1, Relaxed);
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
}

/// A change of the sound trees (or the look-up before a walk through them) in the order of the walk.
fn sound(i: usize, a: [usize; 8]) -> usize {
    let call = original(i).as_c_fn::<Raw8>().expect("entry");
    let call = || call(a[0], a[1], a[2], a[3], a[4], a[5], a[6], a[7]);
    if !participating() {
        return call();
    }
    ORDERED[i].fetch_add(1, Relaxed);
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
        Kind::Npc | Kind::Leak | Kind::Weapon => move_of(object),
    }
}

/// Fields fm_*.
pub(super) fn fields(row: &mut Row<'_>) {
    row.uint("fm_sites", INSTALLED.load(Relaxed));
    row.uint("fm_site_bad", REFUSED.load(Relaxed));
    row.u64("fm_odd_zone", ODD_ZONE.load(Relaxed));
    row.u64("fm_o_create", ORDERED[CREATE].load(Relaxed));
    row.u64("fm_o_voice", ORDERED[VOICE].load(Relaxed) + ORDERED[VOICE_TREE].load(Relaxed));
    row.u64("fm_o_voice_ask", ORDERED[SOUND_ASK].load(Relaxed));
    row.u64("fm_o_voice_end", ORDERED[VOICE_END].load(Relaxed));
    row.u64("fm_o_voices_gone", ORDERED[VOICES_GONE].load(Relaxed));
    row.u64("fm_sound_two", TREES.two.load(Relaxed));
    if SOUND_TEST.get() != 0 {
        row.uint("fm_sound_test", SOUND_TEST.get());
    }
    row.u64("fm_o_zone", ORDERED[ZONE_MAKE].load(Relaxed));
    row.u64("fm_o_attacked", ORDERED[ATTACKED].load(Relaxed));
    row.u64("fm_o_recent", ORDERED[RECENT].load(Relaxed) + ORDERED[RECENT_TWO].load(Relaxed));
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
