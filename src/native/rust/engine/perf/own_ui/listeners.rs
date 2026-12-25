//! X4's listener tables (per-type listener vectors, script multimap, back-references) are changed without a lock.
//! X4 changes them from the picture too: an open map adds listeners in GameRender::Move (13,503 lookups and appends
//! in 6,000 steps, measured), and with the picture or the UI on a helper that meets the MoveWorker's own posts,
//! deliveries and removals. The six routines below run under the event lock (`picture/events_lock`) while such a
//! job is in flight; outside a job each hook tests one atomic word. The seventh routine that changes the tables,
//! FlushCommandQueue, belongs to `zone_pending/event_guard`, which takes the same lock.
//! All six or none: a site of another build or in other hands refuses the job, and the picture stays serial.
use core::sync::atomic::{
    AtomicU32, AtomicU64,
    Ordering::{Acquire, Relaxed, Release},
};

use x4::data::event_source::function::POST_EVENT;
use x4::hook::Code;
use x4::patch::{self, CodePage};
use x4::{Address, Cell, Row, image, mem};

use crate::perf::picture::events_lock;
use crate::presentation::ui::replay::ui_replay::ui_thread;

/// Integer registers passed through unchanged; every routine here takes at most four integer arguments.
type Raw = extern "C" fn(usize, usize, usize, usize) -> usize;
/// A jump to our wrapper and a leaf trampoline per site.
type Page = CodePage<4096>;
/// Stolen bytes (at most seven used).
type Head = [u8; 8];
/// Spacing of the sites on the page.
const STRIDE: u32 = 64;
/// Distance from the wrapper jump to the trampoline.
const BACK: u32 = 16;
/// Number of sites.
const SITES: usize = 6;

/// One site as studied on 9.00 (entry 16-byte digest; the stolen instructions carry no relative operand).
struct Spec {
    /// Function entry 9.00 RVA (translated through the build table on hotfix builds).
    rva: u32,
    /// Hooked instruction's offset (9 = after the entry's null-argument test and its branch, which stay in place).
    offset: u32,
    /// Stolen bytes.
    len: usize,
    /// SHA-256 of the entry's first 16 bytes.
    digest: &'static core::ffi::CStr,
}

/// The six listener-table routines (9.00 RVAs; mapped through build_table.h on 634655).
const SPECS: [Spec; SITES] = [
    // GetListenersForType (source, type, create): mov [rsp+8], rbx
    Spec {
        rva: 0x999ae0,
        offset: 0,
        len: 5,
        digest: c"6959b162e68769abd556aa823a7192284a6e2331b82e02b21314de5dc8ca5cc4",
    },
    // AddListenerToEntry (entry, source, listener): mov [rsp+8], rbx
    Spec {
        rva: 0x999120,
        offset: 0,
        len: 5,
        digest: c"999613a54058636650275cfbe2cd0186abc9b7d10342bd8b34c55353a4c1441a",
    },
    // RemoveListenerForType (source, listener, type): after test rdx / jz; mov [rsp+10h], rbx
    Spec {
        rva: 0x999fb0,
        offset: 9,
        len: 5,
        digest: c"7c0359ff8e244015b3473d2c54c062b65558aea636550799e82f29ff13146b26",
    },
    // DropListener (source, listener): after test rdx / jz; push rbp; push r15; sub rsp, 28h
    Spec {
        rva: 0x999ef0,
        offset: 9,
        len: 7,
        digest: c"4333fb791fa10e3175c8b54d7a123e0e583991884e6a03c85dcfe3daa652a56e",
    },
    // AddScriptListener (source, listener, type): after test rdx / jz; mov [rsp+18h], r8d
    Spec {
        rva: 0xc9d0e0,
        offset: 9,
        len: 5,
        digest: c"83ec7c9244eb95ab59dafd4816336cda1f79b9095791d14612b95c422e2681fa",
    },
    // UnregisterAll (listener): push rsi; sub rsp, 40h
    Spec {
        rva: 0x998b20,
        offset: 0,
        len: 6,
        digest: c"493674b4fce18e62301e2d99cfe45c09d4c242ee475664b78aec959a49e60de1",
    },
];

/// Live and saved bytes of one site.
#[derive(Clone, Copy)]
struct Site {
    /// 9.00 entry RVA plus instruction offset (`patch::swap_block` translates `rva & !15` via `image::address_in`).
    rva: u32,
    /// Mapped address of the instruction in the running build.
    at: Address,
    /// Stolen length.
    len: usize,
    /// The original instructions.
    original: Head,
    /// Our jump to the page, padded with int3 up to `len`.
    jump: Head,
}

/// The sites on one immutable page.
#[derive(Clone, Copy)]
struct Hooks {
    /// Near PostEvent.
    page: Page,
    /// In SPECS order.
    sites: [Site; SITES],
}

/// Prepared once; the page is never rewritten after a call can reach it.
static HOOKS: Cell<Option<Hooks>> = Cell::new(None);
/// One bit per site whose jump is in place.
static INSTALLED: AtomicU32 = AtomicU32::new(0);
/// Calls made under the lock, per site.
static LOCKED: [AtomicU64; SITES] = [const { AtomicU64::new(0) }; SITES];
/// Of those, made off the MoveWorker (the picture or the UI helper).
static HELPER: AtomicU64 = AtomicU64::new(0);
/// Refused installations.
static REFUSED: AtomicU64 = AtomicU64::new(0);

/// The wrapper jump of site `i`, if its displacement fits.
fn jump(at: Address, page: Page, i: usize, len: usize, original: &Head) -> Option<Head> {
    let rel = patch::rel32(at, page.address_at(i as u32 * STRIDE)?);
    i32::try_from(rel).ok()?;
    let mut head = *original;
    head[..5].copy_from_slice(&patch::jump_bytes(rel));
    // The rest of a longer stolen run becomes int3 (never executed: the jump leaves first).
    head[5..len].fill(0xcc);
    Some(head)
}

/// Verify every entry is mapped on the running build, matches its digest, and build the page; None = refused.
fn prepare() -> Option<Hooks> {
    if !image::mapped(POST_EVENT.rva) {
        return None;
    }
    let mut originals = [[0u8; 8]; SITES];
    for (i, spec) in SPECS.iter().enumerate() {
        if !image::mapped(spec.rva) || spec.rva & 15 != 0 {
            return None;
        }
        let entry = image::address(spec.rva);
        let bytes = entry.read::<[u8; 16]>()?;
        if entry.value() & 15 != 0 || !mem::hash_ok(&bytes, spec.digest) {
            return None;
        }
        let at = spec.offset as usize;
        originals[i][..spec.len].copy_from_slice(bytes.get(at..at + spec.len)?);
        // One aligned 16-byte block per swap.
        if at + spec.len > 16 {
            return None;
        }
    }
    let address = |i: usize| image::address(SPECS[i].rva).offset(SPECS[i].offset as usize);
    let page = Page::near(&POST_EVENT, |page| {
        (0..SITES).all(|i| jump(address(i), page, i, SPECS[i].len, &originals[i]).is_some())
    })?;
    let mut sites = [Site { rva: 0, at: Address::NULL, len: 0, original: [0; 8], jump: [0; 8] }; SITES];
    for i in 0..SITES {
        let at = address(i);
        let len = SPECS[i].len;
        sites[i] = Site {
            rva: SPECS[i].rva + SPECS[i].offset,
            at,
            len,
            original: originals[i],
            jump: jump(at, page, i, len, &originals[i])?,
        };
    }
    if !page.write(|w| {
        sites.iter().enumerate().all(|(i, site)| {
            let offset = i as u32 * STRIDE;
            wrapper(i).is_some_and(|code| w.jump(offset, code))
                && w.trampoline(offset + BACK, &site.original[..site.len], site.at.offset(site.len))
        })
    }) {
        return None;
    }
    Some(Hooks { page, sites })
}

/// Exchange one site's bytes (compare-and-swap: a site another module holds is refused).
fn exchange(site: Site, bit: u32, install: bool) -> bool {
    let mask = INSTALLED.load(Acquire);
    if (mask & bit != 0) == install {
        return true;
    }
    let (old, new) = if install { (site.original, site.jump) } else { (site.jump, site.original) };
    if !patch::swap_block(Address::new(image::base() as usize), site.rva, &old[..site.len], &new[..site.len])
    {
        return false;
    }
    INSTALLED.store(mask ^ bit, Release);
    true
}

/// Every site back.
fn remove_all(hooks: Hooks) -> bool {
    hooks.sites.iter().enumerate().rev().fold(true, |ok, (i, site)| exchange(*site, 1 << i, false) && ok)
}

/// All six in place, or none. Called on the MoveWorker before a guarded launch: no job is in flight, and the checks
/// of these bytes at the arming are done (a job starts after the first step). A refusal stands for the run.
pub(crate) fn ready() -> bool {
    let all = (1u32 << SITES) - 1;
    if INSTALLED.load(Acquire) == all {
        return true;
    }
    if REFUSED.load(Relaxed) != 0 {
        return false;
    }
    let hooks = match HOOKS.get() {
        Some(hooks) => hooks,
        None => {
            let Some(hooks) = prepare() else {
                REFUSED.fetch_add(1, Relaxed);
                return false;
            };
            HOOKS.set(Some(hooks));
            hooks
        }
    };
    let Some(frozen) = patch::freeze() else {
        REFUSED.fetch_add(1, Relaxed);
        return false;
    };
    let ok = hooks.sites.iter().enumerate().all(|(i, site)| exchange(*site, 1 << i, true))
        && hooks
            .sites
            .iter()
            .all(|site| site.at.read::<[u8; 8]>().is_some_and(|b| b[..site.len] == site.jump[..site.len]));
    if !ok {
        remove_all(hooks);
        REFUSED.fetch_add(1, Relaxed);
    }
    frozen.thaw();
    ok
}

/// At the run's end (no job in flight).
pub(crate) fn remove() -> bool {
    REFUSED.store(0, Relaxed);
    if INSTALLED.load(Acquire) == 0 {
        return true;
    }
    let Some(hooks) = HOOKS.get() else { return false };
    let Some(frozen) = patch::freeze() else { return false };
    let ok = remove_all(hooks);
    frozen.thaw();
    ok
}

/// X4's routine through site `i`'s trampoline.
fn original(i: usize) -> Raw {
    let hooks = HOOKS.get().expect("own_ui listener page");
    hooks
        .page
        .address_at(i as u32 * STRIDE + BACK)
        .and_then(|a| a.as_c_fn::<Raw>())
        .expect("own_ui listener trampoline")
}

/// Every wrapper: X4's routine, under the event lock while a UI or picture job is in flight.
fn through(i: usize, a: usize, b: usize, c: usize, d: usize) -> usize {
    let routine = original(i);
    let (value, locked) = events_lock::guarded(|| routine(a, b, c, d));
    if locked {
        LOCKED[i].fetch_add(1, Relaxed);
        if !ui_thread::on_move_thread() {
            HELPER.fetch_add(1, Relaxed);
        }
    }
    value
}

/// One wrapper per site (the page jumps to it with X4's registers).
macro_rules! wrappers {
    ($($name:ident = $i:literal;)*) => {
        $(extern "C" fn $name(a: usize, b: usize, c: usize, d: usize) -> usize {
            through($i, a, b, c, d)
        })*
        /// The wrapper of site `i` (SPECS order).
        fn wrapper(i: usize) -> Option<Code> {
            match i {
                $($i => Some(Code::of::<Raw>($name)),)*
                _ => None,
            }
        }
    };
}

wrappers! {
    get_hook = 0;
    append_hook = 1;
    remove_type_hook = 2;
    drop_hook = 3;
    script_add_hook = 4;
    unregister_all_hook = 5;
}

/// Appended to the event lock's fields in the status row.
pub(crate) fn fields(row: &mut Row<'_>) {
    row.u64("oui_lst_mask", u64::from(INSTALLED.load(Relaxed)));
    row.u64("oui_lst_refused", REFUSED.load(Relaxed));
    row.u64("oui_lst_locked", LOCKED.iter().map(|n| n.load(Relaxed)).sum());
    row.u64("oui_lst_helper", HELPER.load(Relaxed));
    row.u64("oui_lst_unreg", LOCKED[5].load(Relaxed) + LOCKED[3].load(Relaxed) + LOCKED[2].load(Relaxed));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every listener spec is 16-byte aligned and stays within a single 16-byte CAS block.
    #[test]
    fn specs_fit_single_block() {
        for (i, spec) in SPECS.iter().enumerate() {
            assert_eq!(spec.rva & 15, 0, "spec {i} entry must be 16-byte aligned");
            assert!(spec.len >= 5 && spec.len <= 8, "spec {i} len out of range");
            assert!((spec.offset as usize) + spec.len <= 16, "spec {i} crosses 16-byte block");
            assert_eq!((spec.rva + spec.offset) & !15, spec.rva, "spec {i} block base must match entry");
            assert!(wrapper(i).is_some(), "spec {i} missing wrapper");
            assert_ne!(spec.rva, 0x99abe0, "the flush is event_guard's: one owner per entry");
        }
        assert!(wrapper(SITES).is_none());
    }
}
