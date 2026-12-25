//! X4 waits for a part's mesh file with Sleep(1) in a loop, and sleeps once for every part even when the file is there:
//! with Windows' usual clock 15 ms a part, 2.4 s for a station of 156 parts. From here on it sleeps only while the file
//! is not there. Changes no result.
use core::sync::atomic::{AtomicU32, Ordering::Relaxed};

use x4::data::object_nav_octree_builder::proposed::function::BUILD;
use x4::patch::{self, CodePage};
use x4::{Address, image};

/// 9.00 RVA of `mov ecx, 1`, `call [Sleep]`, `test rbx, rbx`, `jne` (the file is there) in X4's part loop.
const SITE: u32 = 0x109_6343;
/// The call's place in them.
const CALL: usize = 5;
/// The place of the instruction after the call.
const AFTER: usize = 11;
/// Bytes of the page's code.
const CODE: usize = 12;

/// Not looked at yet.
const UNTRIED: u32 = 0;
/// X4 sleeps only while the file is not there.
const IN: u32 = 1;
/// X4's code is not as read: it stays.
const REFUSED: u32 = 2;
/// One of the above.
static STATE: AtomicU32 = AtomicU32::new(UNTRIED);

/// See `STATE`.
pub(super) fn state() -> u32 {
    STATE.load(Relaxed)
}

/// Put the check in, once, on the frame thread.
pub(super) fn install() {
    if state() == UNTRIED {
        STATE.store(if put().is_some() { IN } else { REFUSED }, Relaxed);
    }
}

/// Where the call finds Sleep, from the code at the site; None: other code.
pub(super) fn target(code: &[u8; 16], at: Address) -> Option<Address> {
    let [0xb9, 1, 0, 0, 0, 0xff, 0x15, a, b, c, d, 0x48, 0x85, 0xdb, 0x75, _] = *code else {
        return None;
    };
    let far = i32::from_le_bytes([a, b, c, d]) as isize;
    Some(Address::new(at.value().wrapping_add(AFTER).wrapping_add_signed(far)))
}

/// `test rbx, rbx`, `je` over the next one, `ret`, `jmp [Sleep]`, for the page at `at`.
pub(super) fn check(at: Address, sleep: Address) -> Option<[u8; CODE]> {
    let [a, b, c, d] = i32::try_from(patch::rel32(at.offset(CODE - 5), sleep)).ok()?.to_le_bytes();
    Some([0x48, 0x85, 0xdb, 0x74, 1, 0xc3, 0xff, 0x25, a, b, c, d])
}

/// The call of the page at `page` in place of X4's call at `call`. A prefix that changes nothing makes it as long as
/// X4's: so a thread that sleeps in there returns to where X4's own call returns, X4's bytes may be put back meanwhile,
/// and no thread ever stands between two instructions here.
pub(super) fn call(call: Address, page: Address) -> Option<[u8; 6]> {
    let rel = patch::rel32(call.offset(1), page);
    i32::try_from(rel).ok()?;
    let [a, b, c, d, e] = patch::call_bytes(rel);
    Some([0x48, a, b, c, d, e])
}

/// `install`'s work.
fn put() -> Option<()> {
    let at = image::address(SITE);
    let code = at.read::<[u8; 16]>()?;
    let sleep = target(&code, at)?;
    let from = at.offset(CALL);
    let page = CodePage::<64>::near(&BUILD, |page| {
        page.address_at(0).is_some_and(|own| check(own, sleep).is_some() && call(from, own).is_some())
    })?;
    let own = page.address_at(0)?;
    let bytes = check(own, sleep)?;
    let new = call(from, own)?;
    let base = Address::new(image::base() as usize);
    let old = code.get(CALL..AFTER)?;
    (page.write(|writer| writer.fill_int3(0, 64) && writer.copy(0, &bytes))
        && patch::swap_block(base, SITE + CALL as u32, old, &new))
    .then_some(())
}
