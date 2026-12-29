//! The one place of this module in X4: the start of the collection of a sector's trade offers, entered through a page
//! of ours. All first bytes are the same on 9.00 and 634655.
use core::ffi::CStr;
use core::sync::atomic::{AtomicU32, Ordering::Relaxed};

use x4::data::event_source::function::POST_EVENT;
use x4::data::order_registry;
use x4::hook::Code;
use x4::patch::{self, CodePage};
use x4::{Address, Cell, gate, image, mem, pin_ok};

use super::super::m3_bypasses::sites::{LTCG_STUB_LEN, build_ltcg_stub};
use super::asked::{self, Collect};
use super::now;
use super::wanted::Kinds;

/// The collection.
const COLLECT: u32 = 0x7f2880;
/// Offer filters' answers: all of a list, one of these wares, sold, bought.
const FILTERS: [u32; 4] = [0x892260, 0x8927e0, 0x8922e0, 0x892300];
/// The first 16 bytes of the functions, SHA-256.
const PINS: [(u32, &CStr); 5] = [
    (COLLECT, c"cd68273a67cdc3613597273b790305a9745c7c57c6b199471e002d6a3db983ac"),
    (FILTERS[0], c"cc42c0bc351fedeea108f928801f827376f07b4839781d742e1666b043fdbed9"),
    (FILTERS[1], c"3c710f6f16d6f26c76e5efc50ae8289ee01a1338e0f72b111672f61608084871"),
    (FILTERS[2], c"d8e7ae7501a3458c2f59448710c285a2e1908c4a168c9a14b5d377077efbf09c"),
    (FILTERS[3], c"e786ed4d717c7ddaa8e71a2c0b5dfcfcc0f9e22a660d0fb0c09e321af6ffec5c"),
];
/// Stolen bytes of `COLLECT`: one store into the caller's room.
const STOLEN: usize = 5;

/// The wrapper, then the trampoline.
type Page = CodePage<4096>;
/// Where the trampoline stands on the page.
const BACK: u32 = 256;

/// The page and the start's two states.
#[derive(Clone, Copy)]
struct Hook {
    /// Near X4's code, never rewritten.
    page: Page,
    /// Where the offer filters answer in this image.
    kinds: Kinds,
    /// X4's bytes.
    original: [u8; STOLEN],
    /// The jump to the page.
    jump: [u8; STOLEN],
}

/// Made once.
static HOOK: Cell<Option<Hook>> = Cell::new(None);
/// 1: the jump is in.
static INSTALLED: AtomicU32 = AtomicU32::new(0);
/// Refused installations: after the first one nothing is tried again.
static REFUSED: AtomicU32 = AtomicU32::new(0);

/// Whether the jump is in.
pub(super) fn installed() -> u32 {
    INSTALLED.load(Relaxed)
}

/// Refusals.
pub(super) fn refused() -> u32 {
    REFUSED.load(Relaxed)
}

/// In the place of X4's collection.
extern "C" fn collect(space: usize, answer: usize, offers: usize, stations: usize) {
    let hook = HOOK.get().expect("trade_search page");
    let native =
        hook.page.address_at(BACK).and_then(Address::as_c_fn::<Collect>).expect("trade_search trampoline");
    if now() == 0 || !gate::on_frame_thread() {
        native(space, answer, offers, stations);
    } else {
        asked::search(native, &hook.kinds, [space, answer, offers, stations]);
    }
}

/// The jump from `entry` to `page`.
fn jump_to(entry: Address, page: Page) -> Option<[u8; STOLEN]> {
    let distance = patch::rel32(entry, page.address_at(0)?);
    i32::try_from(distance).ok()?;
    Some(patch::jump_bytes(distance))
}

/// The page made, X4's functions checked by their first bytes.
fn prepare() -> Option<Hook> {
    let known = |&(rva, digest): &(u32, &CStr)| {
        image::mapped(rva)
            && image::address(rva).read::<[u8; 16]>().is_some_and(|bytes| mem::hash_ok(&bytes, digest))
    };
    if !PINS.iter().all(known) || !pin_ok(&order_registry::proposed::function::LOOKUP) {
        return None;
    }
    let entry = image::address(COLLECT);
    let original = entry.read::<[u8; STOLEN]>()?;
    let page = Page::near(&POST_EVENT, |page| jump_to(entry, page).is_some())?;
    let written = page.write(|w| {
        w.fill_int3(0, 2 * BACK)
            && w.copy(0, &build_ltcg_stub(Code::of(collect as Collect)))
            && w.trampoline(BACK, &original, entry.offset(STOLEN))
    });
    asked::prepare();
    let [all, ware, sold, bought] = FILTERS.map(|rva| image::address(rva).value());
    written.then_some(Hook {
        page,
        kinds: Kinds { all, ware, sold, bought },
        original,
        jump: jump_to(entry, page)?,
    })
}

const _: () = assert!(LTCG_STUB_LEN <= BACK as usize);

/// The jump in or out, X4's other threads held; true when it is as asked.
fn exchange(hook: &Hook, install: bool) -> bool {
    let (old, new) = if install { (&hook.original, &hook.jump) } else { (&hook.jump, &hook.original) };
    patch::freeze().is_some_and(|frozen| {
        let done = patch::swap_block(Address::new(image::base() as usize), COLLECT, old, new);
        frozen.thaw();
        if done {
            INSTALLED.store(u32::from(install), Relaxed);
        }
        done
    })
}

/// The jump in (frame thread, between two steps); false when X4 is not as known: then nothing of ours runs.
pub(super) fn install() -> bool {
    if installed() != 0 {
        return true;
    }
    if refused() != 0 {
        return false;
    }
    if HOOK.get().is_none() {
        HOOK.set(prepare());
    }
    let done = HOOK.get().is_some_and(|hook| exchange(&hook, true));
    if !done {
        REFUSED.fetch_add(1, Relaxed);
    }
    done
}

/// X4's bytes back.
pub(super) fn remove() -> bool {
    installed() == 0 || HOOK.get().is_some_and(|hook| exchange(&hook, false))
}
