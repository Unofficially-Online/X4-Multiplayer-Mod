//! What is ours in X4's walk: five calls of the scene's own draw (0x779a00) and the entries of the functions that may not
//! run twice at once.
//!
//! Five calls: in its two loops over a level's children the scene asks each one through the vtable to queue itself (slot
//! 693, 694 or 695, four calls); the first call behind both loops, always made, runs the list.
//!
//! `HELD`: of all that the walk runs (December stacks, every implementer of the slots it asks, every call from there to
//! the end), these write what two children can share: the draw queue and its counters, the view's lists, lights
//! and particles, materials and shared caches, the traffic. Outside them the walk only reads the published view bank and
//! fills its own stack. `BESIDE` + `HELD`: the classes a listed child may have; another one is asked at once.
use core::sync::atomic::{
    AtomicU32, AtomicU64, AtomicUsize,
    Ordering::{Acquire, Relaxed, Release},
};

use x4::facts::{Site as Fact, SiteKind};
use x4::hook::Code;
use x4::patch::{self, CodePage, OwnPage, Site};
use x4::{Address, Cell, Row, image};

use super::{fine, helped, list, shrink_active, shrink_effects, turn};

/// A component queues itself: child, view, with its children, detail factor, scale, instance data.
pub(super) type Draw = extern "C" fn(usize, usize, usize, f32, f32, usize) -> usize;
/// Up to nine pointers, numbers and flags; one that takes fewer never looks at the rest.
type Whole = extern "C" fn(usize, usize, usize, usize, usize, usize, usize, usize, usize) -> usize;
/// Two pointers, a time and a flag.
type Timed = extern "C" fn(usize, usize, f64, usize) -> usize;
/// `Component::IsClass(this, class_id)` (vtable offset `0x11e8`).
type IsClass = extern "C" fn(usize, u32) -> u8;

/// Class ID of `Highway` in `IsClass` (`0x74a0dc`).
const CLASS_HIGHWAY: u32 = 0x33;
/// Byte offset of `IsClass` in `Component`'s vtable (`0x74a0e1`).
const IS_CLASS_SLOT: usize = 0x11e8;
/// `RenderQueue_PushPacket` (`611726`: `0xf47360`, `634655`: `0xf47480`), sole caller `0xfb2e56` inside `0xfb2c70`.
const PUSH_PACKET_RVA: u32 = 0xf4_7360;
/// Offset in `0xf47360` of `movsxd rax, dword ptr [rip + d32]` reading the double-buffer flip flag (`0x6b66280`).
const PUSH_PACKET_FLIP_OFFSET: usize = 0x1e;
/// Offset in `0xf47360` of `lea rax, [rip + d32]` pointing at the two-bank draw-packet buffer (`0x3d7cf28`).
const PUSH_PACKET_BASE_OFFSET: usize = 0x52;
/// Byte stride between the two banks of the draw-packet buffer (`imul rbx, rax, 0x16a9af0`).
const QUEUE_BANK_STRIDE: usize = 0x16a_9af0;
/// Size of one draw packet in the vector (`0xf4769d: add rdi, 0x90`).
const PACKET_SIZE: usize = 0x90;
/// Byte offset of the material pass ID inside a draw packet (`0xf8ed08`).
const PACKET_PASS_OFFSET: usize = 0x4c;
/// Byte offset of the fade factor (`f32`) inside a draw packet (`0xf8ed01`).
const PACKET_FADE_OFFSET: usize = 0x50;

/// The owner of our patches.
const OWNER: &core::ffi::CStr = c"pipe_walk";
/// A call through a vtable, six bytes.
const fn through(rva: u32, original: &'static [u8]) -> Fact {
    Fact::new(rva, original, None, 0, SiteKind::CallThrough, 0)
}
/// The vtable offset of the call behind the loops.
pub(super) const BEHIND_SLOT: u32 = 0x1ca0;
/// X4's five calls.
static CALLS: [Fact; 5] = [
    through(0x77_ac78, &[0xff, 0x90, 0xb0, 0x15, 0x00, 0x00]),
    through(0x77_acdb, &[0xff, 0x90, 0xa8, 0x15, 0x00, 0x00]),
    through(0x77_ad00, &[0xff, 0x90, 0xb8, 0x15, 0x00, 0x00]),
    through(0x77_ae1b, &[0xff, 0x90, 0xa8, 0x15, 0x00, 0x00]),
    through(0x77_ae9c, &[0xff, 0x90, 0xa0, 0x1c, 0x00, 0x00]),
];
/// Our patches of them.
static CALL_SITES: [Site; 5] = [const { Site::new() }; 5];
/// The words they call through.
static WORDS: Cell<Option<OwnPage<4096>>> = Cell::new(None);

/// Which arguments a held function takes.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Shape {
    /// `Draw`, or its first two.
    Draw,
    /// `Whole`.
    Whole,
    /// `Timed`.
    Timed,
    /// `0x74a000` (`Positional::RenderParticles`): highway-only turn when `X4MP_PIPE_WALK_SHRINK >= 1`.
    Particles,
    /// `0xfb2c70` (`RenderQueue_Push`): takes a turn and counts out-of-order draw-packet pushes.
    QueuePush,
}

/// In which modes a function takes turns.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Set {
    /// In all.
    Both,
    /// 1 and 2: an object's whole draw is one turn.
    Coarse,
    /// 3 and 4: what that draw calls.
    Fine,
    /// 3 and 4, dropped when `X4MP_PIPE_WALK_SHRINK >= 1` moves the lock down to `0xfb2c70`.
    FineFull,
    /// Only when `X4MP_PIPE_WALK_SHRINK >= 1` in fine mode: inner particle/mesh queue endpoints.
    Shrink,
    /// Always taken except when `X4MP_PIPE_WALK_SHRINK >= 2` in fine mode (`0xd79d40`; `0xd79e60` stays in `Fine`).
    EffectOuter,
}

/// A function that takes a turn.
struct Held {
    /// Its entry.
    rva: u32,
    /// Its arguments.
    shape: Shape,
    /// Its modes.
    set: Set,
    /// The whole instructions our jump replaces, bytes.
    length: usize,
    /// Its first 16 bytes, the same in both builds (no address in them).
    head: [u8; 16],
}

/// Sixteen bytes written as hex.
const fn hex(text: &[u8; 32]) -> [u8; 16] {
    const fn digit(c: u8) -> u8 {
        if c <= b'9' { c - b'0' } else { c - b'a' + 10 }
    }
    let mut out = [0; 16];
    let mut i = 0;
    while i < 16 {
        out[i] = digit(text[2 * i]) << 4 | digit(text[2 * i + 1]);
        i += 1;
    }
    out
}

/// One of them.
const fn held(rva: u32, shape: Shape, length: usize, head: &[u8; 32]) -> Held {
    Held { rva, shape, set: Set::Both, length, head: hex(head) }
}
/// One of the finer lock's.
const fn below(rva: u32, shape: Shape, length: usize, head: &[u8; 32]) -> Held {
    Held { rva, shape, set: Set::Fine, length, head: hex(head) }
}
/// One of the finer lock's, dropped when `X4MP_PIPE_WALK_SHRINK >= 1` moves the lock down to `0xfb2c70`.
const fn below_full(rva: u32, shape: Shape, length: usize, head: &[u8; 32]) -> Held {
    Held { rva, shape, set: Set::FineFull, length, head: hex(head) }
}
/// Only taken when `X4MP_PIPE_WALK_SHRINK >= 1` in fine mode.
const fn shrunk(rva: u32, shape: Shape, length: usize, head: &[u8; 32]) -> Held {
    Held { rva, shape, set: Set::Shrink, length, head: hex(head) }
}

/// Their number.
const COUNT: usize = 43;
/// The functions that take turns.
static HELD: [Held; COUNT] = [
    // Positional: its meshes, lights and materials; its shadow and reflection parts; its particles.
    Held {
        rva: 0x74_ff70,
        shape: Shape::Draw,
        set: Set::Coarse,
        length: 8,
        head: hex(b"488bc4f30f1158204c89401848895010"),
    },
    held(0x74_9340, Shape::Whole, 7, b"488bc4488958184c8948204889501055"),
    held(0x74_a000, Shape::Particles, 7, b"488bc4488958184c8948204889501055"),
    // Weapon: aim dots (the camera's own cache).
    held(0x81_b900, Shape::Draw, 5, b"48895c24084889742410574883ec4048"),
    held(0x81_b960, Shape::Draw, 7, b"488bc448896818565741564881eca000"),
    // Zone: its traffic. CelestialBody, Scene (rooms, cockpits), DockingBay (a flag of the queue), Highway.
    held(0x84_29a0, Shape::Draw, 7, b"488bc448895808488970104889782044"),
    held(0xd5_5b80, Shape::Draw, 5, b"48895c240848896c2410488974241857"),
    held(0x77_b780, Shape::Draw, 5, b"4c8bdc4155415641574883ec504c8bf2"),
    held(0x53_5630, Shape::Draw, 7, b"488bc448895810448840185556574154"),
    held(0x53_5cc0, Shape::Draw, 5, b"40555641564881ec400100004c8b8950"),
    held(0x5f_e110, Shape::Draw, 7, b"488bc448895808488970104889781855"),
    // Player (693, 695), NPC: bodies.
    held(0x70_99c0, Shape::Draw, 7, b"488bc448895810f30f11582055565741"),
    held(0x70_a490, Shape::Draw, 5, b"48895c24084889742410574883ec400f"),
    held(0x6b_ec90, Shape::Draw, 7, b"488bc448895808448840184889501055"),
    // Cockpit and Scene: is it seen (live poses, once-only caches). Cockpit's other question, 0x3c9370, only reads, and
    // its entry is `pres_hooks`'.
    held(0x3c_92e0, Shape::Draw, 5, b"4889742410574883ec3083b9ec010000"),
    held(0x35_1910, Shape::Draw, 7, b"4883ec28488b01488b9290000000ff90"),
    // Cluster, MiningNode, ProcessingModule, TextDisplay, Room.
    held(0x3b_b900, Shape::Draw, 7, b"488bc448895808488970184889782055"),
    held(0x36_c3e0, Shape::Draw, 7, b"488bc448895808488970104889781855"),
    held(0x57_9490, Shape::Draw, 5, b"48895c24084889742410574883ec400f"),
    held(0x80_ac80, Shape::Draw, 7, b"488bc448895810f30f11582055565741"),
    held(0x77_4b10, Shape::Draw, 5, b"48895c24084889742410574883ec400f"),
    // EffectObject::Draw (outer wrapper: read-only 0x153980, 0xd7b280, +0x1af0=0xd7a230, then 0x751770).
    // Its engine's live pose and bullet default live in slot 838 (0xd79e60), which stays in Set::Fine below.
    Held {
        rva: 0xd7_9d40,
        shape: Shape::Draw,
        set: Set::EffectOuter,
        length: 5,
        head: hex(b"48895c240848896c2410488974241857"),
    },
    // What 0x74ff70 calls: the object's record, its shadow, lights and reflection, its meshes, its materials' values.
    below(0x75_41c0, Shape::Whole, 5, b"48895c241048896c2418565741544156"),
    below_full(0xfb_36d0, Shape::Whole, 10, b"488bc44881ecc8000000410f10184c8b"),
    below(0x74_db30, Shape::Whole, 5, b"48895c2410488974241848897c242041"),
    below(0x74_af30, Shape::Whole, 7, b"488bc448895808488968104889701857"),
    below_full(0xfb_3840, Shape::Whole, 7, b"488bc44c8948204c8940184889501053"),
    below(0x69_dde0, Shape::Timed, 5, b"48895c242055574154415541574881ec"),
    below(0x7c_0770, Shape::Whole, 5, b"48896c241856415641574883ec204883"),
    below(0x116_ba40, Shape::Timed, 6, b"488bc456415541564881ec4001000048"),
    // Every class's own part in it: slots 832, 834, 835 and 838 (836, Ship's 0x7d4d40, only counts references, interlocked,
    // and `pilot_native` checks its bytes).
    below(0x77_4e30, Shape::Timed, 5, b"48895c2410574883ec60488b01488bfa"),
    below(0x52_5d50, Shape::Timed, 5, b"48895c2410574883ec50488b01488bfa"),
    below(0x6e_2dc0, Shape::Whole, 5, b"48895c2408574883ec20488bd9488bfa"),
    below(0x52_5e50, Shape::Whole, 5, b"48895c2408574883ec20488bd9488bfa"),
    below(0x5b_f5d0, Shape::Whole, 11, b"4883ec28488b89e0020000e880be7800"),
    below(0x6e_2d70, Shape::Whole, 5, b"48895c2408574883ec30488b01488bfa"),
    below(0x36_f390, Shape::Whole, 5, b"48895c2410574883ec50488b01488bfa"),
    below(0x57_6020, Shape::Whole, 5, b"48895c2410574883ec30488b01488bfa"),
    below(0xd7_9e60, Shape::Whole, 6, b"405553574156488d6c24c14881eca800"),
    // Under X4MP_PIPE_WALK_SHRINK >= 1: inner trail ID allocator and render-queue push (0xfb2c70).
    shrunk(0xf9_a2d0, Shape::Whole, 5, b"48895c2410574883ec60488bda488bf9"),
    shrunk(0xfb_2c70, Shape::QueuePush, 5, b"48895c2408488974241048897c241841"),
    // Slot 822, how hard an object thrusts along a direction: 0x74a000 asks it (through slot 820) for a trail whose
    // strength is the thrust. Object's keeps the last object's values in ONE global memo (key 0x6cf22c0, time 0x31c1fb8,
    // values 0x6d14d90), which the engines' glow uses too; both take live poses, and an animation's first use builds
    // lists that every object of its kind shares.
    shrunk(0x6d_d750, Shape::Whole, 7, b"488bc448895808555657415441554156"),
    shrunk(0x75_64b0, Shape::Whole, 5, b"48895c240848896c2410488974241848"),
];
/// The classes' own functions that run beside each other: Positional and Component (693), Zone and Station (694), Ship,
/// Positional, Defensible and WalkableModule (695).
const BESIDE: [u32; 8] =
    [0x75_1770, 0x3e_6af0, 0x84_2420, 0x7f_f7f0, 0x7d_4ab0, 0x75_1dc0, 0x4d_50f0, 0x80_e440];

/// Bytes of our page for one entry: the jump to ours, then X4's first instructions and the way back.
const STRIDE: u32 = 64;
/// X4's instructions in there.
const BACK: u32 = 16;
/// Our entries.
type Page = CodePage<4096>;
/// The bytes our jump replaces.
type Head = [u8; 16];
/// The longest of them.
const LONGEST: usize = 12;
/// The page, kept across sessions.
static PAGE: Cell<Option<Page>> = Cell::new(None);
/// Each function's time under the lock and its turns, in modes 1 and 4.
static SPENT: [(AtomicU64, AtomicU64); COUNT] = [const { (AtomicU64::new(0), AtomicU64::new(0)) }; COUNT];
/// The entries that are ours, a bit each.
static TAKEN: AtomicU64 = AtomicU64::new(0);
/// Decoded address of X4's draw-queue double-buffer flip flag (`0x6b66280`).
static QUEUE_FLIP: AtomicUsize = AtomicUsize::new(0);
/// Decoded base address of X4's two-bank draw-packet buffer (`0x3d7cf28`).
static QUEUE_BASE: AtomicUsize = AtomicUsize::new(0);
/// Highest walk-item index that has pushed an opaque packet in the current list.
static LAST_ITEM_OPAQUE: AtomicU32 = AtomicU32::new(0);
/// Highest walk-item index that has pushed a transparent packet in the current list.
static LAST_ITEM_TRANSPARENT: AtomicU32 = AtomicU32::new(0);
/// Total opaque draw packets pushed during lists under `X4MP_PIPE_WALK_SHRINK`.
static TOTAL_OPAQUE: AtomicU64 = AtomicU64::new(0);
/// Opaque draw packets pushed out of X4's walk-item order.
static OOO_OPAQUE: AtomicU64 = AtomicU64::new(0);
/// Total transparent draw packets pushed during lists under `X4MP_PIPE_WALK_SHRINK`.
static TOTAL_TRANSPARENT: AtomicU64 = AtomicU64::new(0);
/// Transparent draw packets pushed out of X4's walk-item order.
static OOO_TRANSPARENT: AtomicU64 = AtomicU64::new(0);
/// `0x74a000` calls that took `TURN` because the view's space is a Highway.
static HIGHWAY_PARTICLES: AtomicU64 = AtomicU64::new(0);

/// X4's entry number `I` with a turn while a list runs, and as it is otherwise.
extern "C" fn drawn<const I: usize>(a: usize, b: usize, c: usize, d: f32, e: f32, f: usize) -> usize {
    let Some(run) = original::<Draw>(I) else { return 0 };
    turned(I, || run(a, b, c, d, e, f))
}

/// The same for `Whole`.
#[allow(clippy::too_many_arguments)]
extern "C" fn whole<const I: usize>(
    a: usize,
    b: usize,
    c: usize,
    d: usize,
    e: usize,
    f: usize,
    g: usize,
    h: usize,
    i: usize,
) -> usize {
    let Some(run) = original::<Whole>(I) else { return 0 };
    turned(I, || run(a, b, c, d, e, f, g, h, i))
}

/// The same for `Timed`.
extern "C" fn at_time<const I: usize>(a: usize, b: usize, time: f64, d: usize) -> usize {
    let Some(run) = original::<Timed>(I) else { return 0 };
    turned(I, || run(a, b, time, d))
}

/// `0x74a000` (`Positional::RenderParticles`): under `X4MP_PIPE_WALK_SHRINK >= 1`, only takes a turn when `view`'s
/// space (`[view + 8]`) is a Highway (class `0x33`, where X4 writes global scratch matrices `0x6d15060..0x6d15110`).
#[allow(clippy::too_many_arguments)]
extern "C" fn particles<const I: usize>(
    a: usize,
    b: usize,
    c: usize,
    d: usize,
    e: usize,
    f: usize,
    g: usize,
    h: usize,
    i: usize,
) -> usize {
    let Some(run) = original::<Whole>(I) else { return 0 };
    if shrink_active() {
        if !view_in_highway(b) {
            return run(a, b, c, d, e, f, g, h, i);
        }
        if (list::is_open() || list::is_alone()) && list::takes_part() {
            HIGHWAY_PARTICLES.fetch_add(1, Relaxed);
        }
    }
    turned(I, || run(a, b, c, d, e, f, g, h, i))
}

/// `0xfb2c70` (`RenderQueue_Push`): takes a turn and counts draw packets pushed out of X4's walk-item order, split
/// by opaque vs transparent pass.
#[allow(clippy::too_many_arguments)]
extern "C" fn queue_push<const I: usize>(
    a: usize,
    b: usize,
    c: usize,
    d: usize,
    e: usize,
    f: usize,
    g: usize,
    h: usize,
    i: usize,
) -> usize {
    let Some(run) = original::<Whole>(I) else { return 0 };
    turned(I, || {
        let Some(item) = list::current_item() else { return run(a, b, c, d, e, f, g, h, i) };
        let before = active_packet_vec();
        let out = run(a, b, c, d, e, f, g, h, i);
        if let Some((vec_addr, start)) = before {
            record_pushed_packets(vec_addr, start, item);
        }
        out
    })
}

/// True when `view`'s space (`[view + 8]`) is a Highway (or unreadable: fail safe to taking the turn).
fn view_in_highway(view: usize) -> bool {
    if view == 0 {
        return false;
    }
    let view = Address::new(view);
    let Some(space) = view.offset(size_of::<usize>()).read::<Address>() else { return true };
    if space.is_null() {
        return false;
    }
    let Some(vtable) = space.read::<Address>() else { return true };
    let is_class = vtable.offset(IS_CLASS_SLOT).read::<Address>().and_then(Address::as_c_fn::<IsClass>);
    let Some(is_class) = is_class else { return true };
    is_class(space.value(), CLASS_HIGHWAY) != 0
}

/// Decode a 7-byte RIP-relative instruction (`prefix` + `i32` displacement) at `code + offset`.
fn decode_rip_rel(code: Address, offset: usize, prefix: [u8; 3]) -> Option<usize> {
    let bytes = code.offset(offset).read::<[u8; 7]>()?;
    if bytes[..3] != prefix {
        return None;
    }
    let disp = i32::from_le_bytes([bytes[3], bytes[4], bytes[5], bytes[6]]);
    Some(code.offset(offset + 7).value().wrapping_add_signed(disp as isize))
}

/// Decode the draw-queue flip flag and double-buffer base from `0xf47360` (`634655`: `0xf47480`).
fn decode_queue_globals() {
    if QUEUE_FLIP.load(Relaxed) != 0 || !image::mapped(PUSH_PACKET_RVA) {
        return;
    }
    let code = image::address(PUSH_PACKET_RVA);
    let flip = decode_rip_rel(code, PUSH_PACKET_FLIP_OFFSET, [0x48, 0x63, 0x05]);
    let base = decode_rip_rel(code, PUSH_PACKET_BASE_OFFSET, [0x48, 0x8d, 0x05]);
    if let (Some(flip), Some(base)) = (flip, base) {
        QUEUE_FLIP.store(flip, Relaxed);
        QUEUE_BASE.store(base, Relaxed);
    }
}

/// Active write-bank `std::vector<DrawPacket>` address and its current packet count.
fn active_packet_vec() -> Option<(Address, usize)> {
    let flip_addr = QUEUE_FLIP.load(Relaxed);
    let base_addr = QUEUE_BASE.load(Relaxed);
    if flip_addr == 0 || base_addr == 0 {
        return None;
    }
    let bank = (Address::new(flip_addr).read::<u32>()? ^ 1) as usize;
    if bank > 1 {
        return None;
    }
    let vec_addr = Address::new(base_addr).offset(bank * QUEUE_BANK_STRIDE);
    let begin = vec_addr.read::<usize>()?;
    let end = vec_addr.offset(size_of::<usize>()).read::<usize>()?;
    Some((vec_addr, end.saturating_sub(begin) / PACKET_SIZE))
}

/// Classify a draw packet's material pass (`[pkt + 0x4c]`) and fade (`[pkt + 0x50]`) per `0xf8ed01` + `0xf76120`:
/// opaque passes are `{3, 4, 5, 6, 7, 0x2e}`, except `fade < 1.0` promotes `{3, 7, 0x2e}` to transparent (`0xa`/`0xb`).
fn is_opaque_packet(pass: u32, fade: f32) -> bool {
    let effective = if fade < 1.0 && matches!(pass, 3 | 7 | 0x2e) { 0xa } else { pass };
    matches!(effective, 3 | 4 | 5 | 6 | 7 | 0x2e)
}

/// Returns true when `item` arrives behind the highest walk-item index seen so far (`last`), else updates `last`.
fn check_order(last: &AtomicU32, item: u32) -> bool {
    let prev = last.load(Relaxed);
    if item < prev {
        true
    } else {
        last.store(item, Relaxed);
        false
    }
}

/// Inspect every `0x90`-byte draw packet appended since `start` and record opaque/transparent arrival order.
fn record_pushed_packets(vec_addr: Address, start: usize, item: u32) {
    let Some(begin) = vec_addr.read::<usize>() else { return };
    let Some(end) = vec_addr.offset(size_of::<usize>()).read::<usize>() else { return };
    let after = end.saturating_sub(begin) / PACKET_SIZE;
    if after <= start || begin == 0 {
        return;
    }
    for idx in start..after {
        let pkt = Address::new(begin).offset(idx * PACKET_SIZE);
        let (Some(pass), Some(fade)) =
            (pkt.offset(PACKET_PASS_OFFSET).read::<u32>(), pkt.offset(PACKET_FADE_OFFSET).read::<f32>())
        else {
            break;
        };
        let (total, ooo, last) = if is_opaque_packet(pass, fade) {
            (&TOTAL_OPAQUE, &OOO_OPAQUE, &LAST_ITEM_OPAQUE)
        } else {
            (&TOTAL_TRANSPARENT, &OOO_TRANSPARENT, &LAST_ITEM_TRANSPARENT)
        };
        total.fetch_add(1, Relaxed);
        if check_order(last, item) {
            ooo.fetch_add(1, Relaxed);
        }
    }
}

/// Reset per-list draw-order watermarks at the start of a scene level's list.
pub(super) fn list_begin() {
    LAST_ITEM_OPAQUE.store(0, Relaxed);
    LAST_ITEM_TRANSPARENT.store(0, Relaxed);
}

/// `body` with a turn on the threads of a running list; modes 1 and 4 measure it.
#[inline]
fn turned(i: usize, body: impl FnOnce() -> usize) -> usize {
    if list::is_open() && list::takes_part() {
        turn::with(body)
    } else if list::is_alone() && !helped() && list::takes_part() {
        let (out, spent) = turn::timed(body);
        if let Some(ns) = spent {
            SPENT[i].0.fetch_add(ns, Relaxed);
            SPENT[i].1.fetch_add(1, Relaxed);
        }
        out
    } else {
        body()
    }
}

/// X4's own function behind entry `i`.
fn original<F: x4::facts::CFn>(i: usize) -> Option<F> {
    PAGE.get()?.address_at(i as u32 * STRIDE + BACK)?.as_c_fn::<F>()
}

/// Our function for entry `i`.
fn ours(i: usize) -> Option<Code> {
    macro_rules! table {
        ($($n:literal)*) => {
            match (i, HELD.get(i)?.shape) {
                $(($n, Shape::Draw) => Some(Code::of::<Draw>(drawn::<$n>)),
                  ($n, Shape::Whole) => Some(Code::of::<Whole>(whole::<$n>)),
                  ($n, Shape::Timed) => Some(Code::of::<Timed>(at_time::<$n>)),
                  ($n, Shape::Particles) => Some(Code::of::<Whole>(particles::<$n>)),
                  ($n, Shape::QueuePush) => Some(Code::of::<Whole>(queue_push::<$n>)),)*
                _ => None,
            }
        };
    }
    table!(
        0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19
        20 21 22 23 24 25 26 27 28 29 30 31 32 33 34 35 36 37 38 39 40 41 42
    )
}

/// The jump from entry `i` to its place in `page`.
fn jump(page: Page, i: usize) -> Option<Head> {
    let held = HELD.get(i)?;
    let distance = patch::rel32(image::address(held.rva), page.address_at(i as u32 * STRIDE)?);
    i32::try_from(distance).ok()?;
    let mut out = [0xcc; 16];
    out[..5].copy_from_slice(&patch::jump_bytes(distance));
    Some(out)
}

/// Every entry is X4's own and has its place in a page near by.
fn prepare() -> Option<Page> {
    if shrink_active() {
        decode_queue_globals();
    }
    for held in &HELD {
        let fits = held.rva & 15 == 0 && (5..=LONGEST).contains(&held.length) && image::mapped(held.rva);
        if !fits || image::address(held.rva).read::<[u8; 16]>()? != held.head {
            return None;
        }
    }
    if let Some(page) = PAGE.get() {
        return Some(page);
    }
    let page = Page::near(&CALLS[0], |page| (0..COUNT).all(|i| jump(page, i).is_some()))?;
    let written = page.write(|w| {
        HELD.iter().enumerate().all(|(i, held)| {
            let at = i as u32 * STRIDE;
            ours(i).is_some_and(|code| w.jump(at, code))
                && w.trampoline(
                    at + BACK,
                    &held.head[..held.length],
                    image::address(held.rva).offset(held.length),
                )
        })
    });
    written.then_some(page)
}

/// Entry `i` becomes ours or X4's.
fn exchange(page: Page, i: usize, install: bool) -> bool {
    let bit = 1u64 << i;
    let taken = TAKEN.load(Acquire);
    if (taken & bit != 0) == install {
        return true;
    }
    let Some(jump) = jump(page, i) else { return false };
    let held = &HELD[i];
    let (x4, mine) = (&held.head[..held.length], &jump[..held.length]);
    let (old, new) = if install { (x4, mine) } else { (mine, x4) };
    if !patch::swap_block(Address::new(image::base() as usize), held.rva, old, new) {
        return false;
    }
    TAKEN.store(taken ^ bit, Release);
    true
}

/// X4's calls go to `list`.
fn take_calls() -> bool {
    let codes = [
        Code::of(list::listed::<0x15b0> as Listed),
        Code::of(list::listed::<0x15a8> as Listed),
        Code::of(list::listed::<0x15b8> as Listed),
        Code::of(list::listed::<0x15a8> as Listed),
        Code::of(list::behind as extern "C" fn(usize) -> usize),
    ];
    if !CALLS.iter().all(|fact| image::mapped(fact.rva)) {
        return false;
    }
    CALL_SITES[0].aim_call_through(&CALLS[0], OWNER, None);
    let near = || OwnPage::<4096>::near(&CALLS[0], |page| CALL_SITES[0].reaches(page.word::<0>()));
    let Some(page) = WORDS.get().or_else(near) else { return false };
    WORDS.set(Some(page));
    let words = [page.word::<0>(), page.word::<8>(), page.word::<16>(), page.word::<24>(), page.word::<32>()];
    CALL_SITES.iter().zip(&CALLS).zip(words).zip(codes).all(|(((site, fact), word), code)| {
        word.store_code(code);
        site.aim_call_through(fact, OWNER, Some(word));
        site.installed() || site.reaches(word) && site.install()
    })
}
/// `list::listed`.
type Listed = extern "C" fn(usize, usize, usize, f32, f32, usize);

/// Function `i` takes turns in this mode.
fn wanted(i: usize) -> bool {
    match HELD[i].set {
        Set::Both => true,
        Set::Coarse => !fine(),
        Set::Fine => fine(),
        Set::FineFull => fine() && !shrink_active(),
        Set::Shrink => shrink_active(),
        Set::EffectOuter => !shrink_effects(),
    }
}

/// All of this mode's become ours, or none. Between two steps, nothing is drawn; X4's other threads stand still.
pub(super) fn install() -> bool {
    let Some(page) = prepare() else { return false };
    PAGE.set(Some(page));
    let Some(frozen) = patch::freeze() else { return false };
    let taken = (0..COUNT).filter(|i| wanted(*i)).all(|i| exchange(page, i, true));
    frozen.thaw();
    taken && take_calls() || {
        let _ = restore();
        false
    }
}

/// X4's bytes back; false when one is not ours any more.
pub(super) fn restore() -> bool {
    let calls = CALL_SITES.iter().fold(true, |back, site| (!site.installed() || site.restore()) && back);
    let Some(page) = PAGE.get() else { return calls };
    if TAKEN.load(Acquire) == 0 {
        return calls;
    }
    let Some(frozen) = patch::freeze() else { return false };
    let entries = (0..COUNT).fold(true, |back, i| exchange(page, i, false) && back);
    frozen.thaw();
    calls && entries
}

/// `run`, a child's own function, is one the reading covers.
pub(super) fn known(run: usize) -> bool {
    let is = |rva: u32| image::address(rva).value() == run;
    BESIDE.iter().any(|rva| is(*rva)) || HELD.iter().any(|held| is(held.rva))
}

/// Where the time under the lock went: `plx_<entry>=<microseconds>/<turns>`, in modes 1 and 4.
pub(super) fn fields(row: &mut Row<'_>) {
    for (held, (ns, turns)) in HELD.iter().zip(&SPENT) {
        let turns = turns.load(Relaxed);
        if turns != 0 {
            row.word("plx_").append_hex(held.rva).append_char(b'=');
            row.append_u64(ns.load(Relaxed) / 1000).append_char(b'/').append_u64(turns);
        }
    }
}

/// Draw-order and highway counters emitted when `X4MP_PIPE_WALK_SHRINK` is on.
pub(super) fn shrink_fields(row: &mut Row<'_>) {
    row.u64("plw_hwy", HIGHWAY_PARTICLES.load(Relaxed));
    row.u64("plw_ooo_op", OOO_OPAQUE.load(Relaxed));
    row.u64("plw_tot_op", TOTAL_OPAQUE.load(Relaxed));
    row.u64("plw_ooo_tr", OOO_TRANSPARENT.load(Relaxed));
    row.u64("plw_tot_tr", TOTAL_TRANSPARENT.load(Relaxed));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The table is whole: every entry has our function, its bytes start a function and no entry is named twice.
    #[test]
    fn every_entry_has_its_function() {
        for (i, held) in HELD.iter().enumerate() {
            assert!(ours(i).is_some() && held.rva & 15 == 0 && (5..=LONGEST).contains(&held.length));
            assert!(HELD[..i].iter().all(|other| other.rva != held.rva) && !BESIDE.contains(&held.rva));
        }
        assert!(ours(COUNT).is_none());
        assert_eq!(HELD[0].head[..4], [0x48, 0x8b, 0xc4, 0xf3]);
        let count = |set: Set| HELD.iter().filter(|held| held.set == set).count();
        assert_eq!(
            (count(Set::Coarse), count(Set::Fine), count(Set::FineFull), count(Set::Both)),
            (1, 15, 2, 20)
        );
        assert_eq!((count(Set::Shrink), count(Set::EffectOuter)), (4, 1));
        const { assert!(COUNT <= 64 && COUNT * STRIDE as usize <= 4096) };
        const { assert!(BACK as usize + LONGEST + 14 <= STRIDE as usize) };
    }

    /// Opaque vs transparent pass classification matches `0xf8ed01` fade promotion and `0xf76120` buckets.
    #[test]
    fn opaque_and_transparent_classification() {
        assert!(is_opaque_packet(3, 1.0));
        assert!(!is_opaque_packet(3, 0.5));
        assert!(is_opaque_packet(7, 1.0));
        assert!(!is_opaque_packet(7, 0.99));
        assert!(is_opaque_packet(0x2e, 1.0));
        assert!(!is_opaque_packet(0x2e, 0.25));
        assert!(is_opaque_packet(4, 1.0));
        assert!(is_opaque_packet(5, 0.5));
        assert!(is_opaque_packet(6, 1.0));
        assert!(!is_opaque_packet(0xa, 1.0));
        assert!(!is_opaque_packet(0xb, 1.0));
        assert!(!is_opaque_packet(0xc, 1.0));
        assert!(!is_opaque_packet(0x2f, 1.0));
    }

    /// Out-of-order tracking flags items arriving behind a higher walk-item index and ignores repeat pushes.
    #[test]
    fn out_of_order_watermark_behaves_monotonically() {
        let last = AtomicU32::new(0);
        assert!(!check_order(&last, 0));
        assert!(!check_order(&last, 5));
        assert!(!check_order(&last, 5));
        assert!(check_order(&last, 2));
        assert!(check_order(&last, 0));
        assert_eq!(last.load(Relaxed), 5);
        assert!(!check_order(&last, 6));
        assert_eq!(last.load(Relaxed), 6);
    }
}
