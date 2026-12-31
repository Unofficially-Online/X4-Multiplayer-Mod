//! The two places of this module in X4, and X4's functions it calls. `CheckInterruptHandlers` (the conditions of one
//! handler against one event) is entered through a page of ours; the contact count's check is one
//! entry of its condition's virtual table. All first bytes are the same on 9.00 and 634655.
use core::ffi::CStr;
use core::sync::atomic::{
    AtomicU32,
    Ordering::{Acquire, Relaxed, Release},
};

use x4::data::event_source::function::POST_EVENT;
use x4::hook::Code;
use x4::patch::{self, CodePage};
use x4::{Address, Cell, image, mem, os};

use super::super::m3_bypasses::sites::{LTCG_STUB_LEN, build_ltcg_stub};
use super::{COMPARED, CUT, guard, kinds, now};

/// CheckInterruptHandlers (conditions, event record, frame, context): 1 when all are true.
const HANDLERS: u32 = 0x1075280;
/// CountGravidarContactsCondition's check.
const COUNT: u32 = 0xc4f820;
/// Its entry in the condition's virtual table.
const COUNT_ENTRY: u32 = 0x2c09c40;
/// A script value worked out into another (value, out, context).
const WORK_OUT: u32 = 0xcc6c90;
/// The runtime ID of a value's object (value, context, 0).
const RUNTIME_ID: u32 = 0xcc6da0;
/// A counted value given back.
const GIVE_BACK: u32 = 0xcccaa0;

/// The first 16 bytes of the functions, SHA-256.
const PINS: [(u32, &CStr); 5] = [
    (HANDLERS, c"b61327d3edc3b2b7a9ad3ea5da2a362fb254938aa58bb0eaeb23affa2d9fdc6d"),
    (COUNT, c"910387d611f5f9c79f433b80b3e779542995d6b5cc399da69b3b45f860bce871"),
    (WORK_OUT, c"12393f117d9845cb250ba50325d31cb5c0160f112fe65dd11e3d56660ecfed90"),
    (RUNTIME_ID, c"92fb065ab7bb4273940a630748250be752644646ea8e0ccab154e5ac9f367482"),
    (GIVE_BACK, c"051a8bb0ea3413b0a7bae68904da369bf382d2e88c05fc585e2fc356af6e89e2"),
];
/// Stolen bytes of `HANDLERS`: three pushes.
const STOLEN: usize = 6;

/// Four integer registers in, one out.
type Four = extern "C" fn(usize, usize, usize, usize) -> usize;
/// The count's check.
type Check = extern "C" fn(usize, usize, usize, usize) -> u8;
/// Three registers in, one out.
type Three = extern "C" fn(usize, usize, usize) -> u64;
/// One register in.
type One = extern "C" fn(usize);

/// The wrapper, then the trampoline.
type Page = CodePage<4096>;
/// Where the trampoline stands on the page.
const BACK: u32 = 256;

/// The page and the entry's two states.
#[derive(Clone, Copy)]
struct Hook {
    /// Near X4's code, never rewritten.
    page: Page,
    /// X4's bytes.
    original: [u8; STOLEN],
    /// The jump to the page.
    jump: [u8; STOLEN],
}

/// Made once.
static HOOK: Cell<Option<Hook>> = Cell::new(None);
/// Bit 1: the handlers' entry; bit 2: the table's entry.
static INSTALLED: AtomicU32 = AtomicU32::new(0);
/// Refused installations: after the first one nothing is tried again.
static REFUSED: AtomicU32 = AtomicU32::new(0);

/// Which places are in.
pub(super) fn installed() -> u32 {
    INSTALLED.load(Relaxed)
}

/// Refusals.
pub(super) fn refused() -> u32 {
    REFUSED.load(Relaxed)
}

/// The function at `rva`.
fn function<F: x4::facts::CFn>(rva: u32) -> F {
    image::address(rva).as_c_fn::<F>().expect("a function of X4")
}

/// `at`'s value worked out into `out`.
pub(super) fn work_out(at: usize, out: usize, context: usize) {
    function::<Three>(WORK_OUT)(at, out, context);
}

/// The runtime ID of the object `at` names, 0 for none.
pub(super) fn runtime_id(at: usize, context: usize) -> u64 {
    function::<Three>(RUNTIME_ID)(at, context, 0)
}

/// The counted value at `at` given back.
pub(super) fn give_back(at: usize) {
    function::<One>(GIVE_BACK)(at);
}

/// X4's check of a contact count.
pub(super) fn native_check(condition: usize, record: usize, frame: usize, context: usize) -> u8 {
    function::<Check>(COUNT)(condition, record, frame, context)
}

/// CheckInterruptHandlers under the clock; a radar scan's is asked of the guard first.
extern "C" fn handlers(conditions: usize, record: usize, frame: usize, context: usize) -> usize {
    let hook = HOOK.get().expect("v3_events page");
    let native = hook.page.address_at(BACK).and_then(Address::as_c_fn::<Four>).expect("v3_events trampoline");
    if now() == 0 || !x4::gate::on_frame_thread() {
        return native(conditions, record, frame, context);
    }
    let word = Address::new(record).load_plain::<u32>();
    let began = os::timestamp_counter();
    let asked = word == kinds::SCANNED && matches!(now(), CUT | COMPARED);
    let no = asked && guard::rejects(Address::new(conditions), context);
    let answer = if no && now() == CUT { 0 } else { native(conditions, record, frame, context) };
    if asked {
        guard::handler_ends();
    }
    if no && answer & 0xff != 0 {
        guard::contradicted();
    }
    kinds::checked(word, answer & 0xff != 0, os::timestamp_counter().wrapping_sub(began));
    answer
}

/// The entry's jump to `page`, a break behind it.
fn jump_to(entry: Address, page: Page) -> Option<[u8; STOLEN]> {
    let distance = patch::rel32(entry, page.address_at(0)?);
    i32::try_from(distance).ok()?;
    let mut jump = [0xcc; STOLEN];
    jump[..5].copy_from_slice(&patch::jump_bytes(distance));
    Some(jump)
}

/// The page made, X4's functions checked by their first bytes and the table's entry by what it holds.
fn prepare() -> Option<Hook> {
    let known = |&(rva, digest): &(u32, &CStr)| {
        image::mapped(rva)
            && image::address(rva).read::<[u8; 16]>().is_some_and(|bytes| mem::hash_ok(&bytes, digest))
    };
    if !PINS.iter().all(known)
        || image::address(COUNT_ENTRY).read::<usize>() != Some(image::address(COUNT).value())
    {
        return None;
    }
    let entry = image::address(HANDLERS);
    let original = entry.read::<[u8; STOLEN]>()?;
    let page = Page::near(&POST_EVENT, |page| jump_to(entry, page).is_some())?;
    let written = page.write(|w| {
        w.fill_int3(0, 2 * BACK)
            && w.copy(0, &build_ltcg_stub(Code::of(handlers as Four)))
            && w.trampoline(BACK, &original, entry.offset(STOLEN))
    });
    written.then_some(Hook { page, original, jump: jump_to(entry, page)? })
}

const _: () = assert!(LTCG_STUB_LEN <= BACK as usize);

/// One place in or out; true when it is as asked.
fn exchange(hook: &Hook, bit: u32, install: bool) -> bool {
    let known = INSTALLED.load(Acquire);
    if (known & bit != 0) == install {
        return true;
    }
    let done = if bit == 1 {
        let (old, new) = if install { (&hook.original, &hook.jump) } else { (&hook.jump, &hook.original) };
        patch::swap_block(Address::new(image::base() as usize), HANDLERS, old, new)
    } else {
        let (native, ours) = (image::address(COUNT), Code::of(guard::check as Check).address());
        let (old, new) = if install { (native, ours) } else { (ours, native) };
        patch::swap_entry(image::address(COUNT_ENTRY), old, new)
    };
    if done {
        INSTALLED.store(known ^ bit, Release);
    }
    done
}

/// Both places in (frame thread, between two steps); false when X4 is not as known: then nothing of ours runs.
pub(super) fn install() -> bool {
    if INSTALLED.load(Acquire) == 3 {
        return true;
    }
    if REFUSED.load(Relaxed) != 0 {
        return false;
    }
    if HOOK.get().is_none() {
        HOOK.set(prepare());
    }
    let done = HOOK.get().is_some_and(|hook| {
        patch::freeze().is_some_and(|frozen| {
            let done = exchange(&hook, 1, true) && exchange(&hook, 2, true);
            if !done {
                let _ = exchange(&hook, 1, false);
            }
            frozen.thaw();
            done
        })
    });
    if !done {
        REFUSED.fetch_add(1, Relaxed);
    }
    done
}

/// Both places back.
pub(super) fn remove() -> bool {
    if INSTALLED.load(Acquire) == 0 {
        return true;
    }
    let (Some(hook), Some(frozen)) = (HOOK.get(), patch::freeze()) else { return false };
    let table = exchange(&hook, 2, false);
    let entry = exchange(&hook, 1, false);
    frozen.thaw();
    table && entry
}
