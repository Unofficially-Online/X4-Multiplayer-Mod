//! Shared entry door on `Component::ChangeParent` (`0x3d7010`, 634655 `0x3d7130`).
//!
//! Both `part_lists` and `cam_cull` invalidate cached child lists when any component changes parent, and
//! `sector_owner::last_near` looks at the component while it still hangs where it was. Keeping one `x4::patch::Site`
//! on `0x3d7010` lets each of them run alone or all together with zero site conflict, while `Site::aim_entry` keeps
//! `pilot_foot_body`'s SHA-256 pin reading X4's original bytes.
use core::sync::atomic::{AtomicU32, Ordering::Relaxed};

use x4::data::component;
use x4::facts::{self, SiteKind};
use x4::hook::Code;
use x4::patch::{self, CodePage, Site};
use x4::{Address, Cell, image};

use crate::perf::pipe_hud;

/// `Component::ChangeParent` signature (up to 6 integer registers forwarded verbatim).
type Function = extern "C" fn(usize, usize, usize, usize, usize, usize) -> usize;
/// Code page holding our jump and the 7-byte trampoline.
type Page = CodePage<4096>;

/// Trampoline offset inside `PAGE`.
const BACK: u32 = 32;
/// `mov r11, rsp`; `mov [r11+0x18], rbx` — first 7 bytes of `Component::ChangeParent`.
const FRAME: &[u8] = &[0x4c, 0x8b, 0xdc, 0x49, 0x89, 0x5b, 0x18];
/// Fact for `Component::ChangeParent` (`0x3d7010` / 634655 `0x3d7130`).
static ENTRY: facts::Site =
    facts::Site::new(component::proposed::function::CHANGE_PARENT.rva, FRAME, None, 0, SiteKind::Entry, 0);

/// Registered patch site for `0x3d7010`.
static SITE: Site = Site::new();
/// Code page allocated once per session.
static PAGE: Cell<Option<Page>> = Cell::new(None);
/// `0` untried, `1` installed, `2` refused.
static STATE: AtomicU32 = AtomicU32::new(0);

/// Read `part`'s current parent pointer (`part + 0x70`) via guarded read.
#[inline]
fn parent_of(part: Address) -> Address {
    if part.is_null() {
        return Address::NULL;
    }
    part.offset(component::PARENT.offset).read::<Address>().unwrap_or(Address::NULL)
}

/// Aim `SITE` at the jump slot on `page`.
fn aim(page: Page) -> bool {
    SITE.aim_entry(&ENTRY, c"parent_door", page.address_at(0));
    SITE.aimed()
}

/// Allocate and populate `PAGE` with our jump and the `0x3d7010` trampoline.
fn prepare() -> Option<Page> {
    if !image::mapped(ENTRY.rva) {
        return None;
    }
    let page = Page::near(&component::function::CONNECT_TO, aim)?;
    let target = Code::of::<Function>(on_change_parent);
    let back = image::address(ENTRY.rva).offset(FRAME.len());
    let written = page.write(|writer| writer.jump(0, target) && writer.trampoline(BACK, FRAME, back));
    written.then_some(page)
}

/// Install or restore `SITE` with X4's other threads frozen.
fn swap(on: bool) -> bool {
    let Some(frozen) = patch::freeze() else { return false };
    let ok = if on { SITE.installed() || SITE.install() } else { !SITE.installed() || SITE.restore() };
    frozen.thaw();
    ok
}

/// Frame thread, between two steps: ensure `0x3d7010` is hooked (idempotent across callers).
pub(crate) fn ensure() -> bool {
    if STATE.load(Relaxed) == 0 {
        pipe_hud::join_now();
        let page = PAGE.get().or_else(prepare);
        PAGE.set(page);
        let ok = page.is_some() && swap(true);
        if !ok {
            let _ = swap(false);
        }
        STATE.store(if ok { 1 } else { 2 }, Relaxed);
    }
    STATE.load(Relaxed) == 1
}

/// X4's other bytes stand there: nobody is told of a new parent in this session.
pub(crate) fn refused() -> bool {
    STATE.load(Relaxed) == 2
}

/// Gate stop: put X4's original `0x3d7010` head bytes back.
pub(crate) fn restore() -> bool {
    STATE.swap(0, Relaxed) != 1 || swap(false)
}

/// Hook on `Component::ChangeParent`: notify `part_lists` and `cam_cull` before and after X4 mutates parent.
extern "C" fn on_change_parent(a: usize, b: usize, c: usize, d: usize, e: usize, f: usize) -> usize {
    let x4 = PAGE.get().and_then(|page| page.address_at(BACK)).and_then(|at| at.as_c_fn::<Function>());
    let own = || x4.map_or(0, |x4| x4(a, b, c, d, e, f));
    super::sector_owner::last_near::moves(a);
    super::v3_events::touches::hangs();
    let notify_cam = super::cam_cull::listening();
    let old_cam = if notify_cam { parent_of(Address::new(a)) } else { Address::NULL };
    if notify_cam && !old_cam.is_null() {
        super::cam_cull::on_parent_change(old_cam);
    }
    let answer = super::part_lists::parent_moving(a, own);
    if notify_cam {
        if !old_cam.is_null() {
            super::cam_cull::on_parent_change(old_cam);
        }
        let new_cam = parent_of(Address::new(a));
        if !new_cam.is_null() {
            super::cam_cull::on_parent_change(new_cam);
        }
    }
    answer
}
