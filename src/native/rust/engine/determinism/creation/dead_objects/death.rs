//! The one call in X4 behind which a killed object hangs nowhere any more: the end of the component's own answer to its
//! KillEvent (0x3e5730, every class's comes to it). The object and all below it are marked dead by then.
use x4::call;
use x4::data::component;
use x4::facts::{Site as Fact, SiteKind, Slot};
use x4::hook::Code;
use x4::patch::{OwnPage, Site};
use x4::{Address, Cell, image};

use super::DEAD_MARK;

/// `component->vfunc587()`: off its parent, and all below it off it.
type TakeOff = extern "C" fn(Address) -> usize;
/// Its place in the vtable.
const TAKE_OFF: Slot = Slot(587);
/// Where the instructions around the call begin.
const AROUND: u32 = 0x3e_57cc;
/// They are: mov rax,[rbx]; mov rcx,rbx; call [rax+0x1258]; mov rbx,[rsp+..].
const CODE: [u8; 16] = [
    0x48, 0x8b, 0x03, 0x48, 0x8b, 0xcb, 0xff, 0x90, 0x58, 0x12, 0x00, 0x00, 0x48, 0x8b, 0x5c, 0x24, //
];
/// X4's call.
static CALL: Fact =
    Fact::new(0x3e_57d2, &[0xff, 0x90, 0x58, 0x12, 0x00, 0x00], None, 0, SiteKind::CallThrough, 0);
/// Our patch of it.
static SITE: Site = Site::new();
/// The word it calls through (kept across sessions).
static WORD: Cell<Option<OwnPage<4096>>> = Cell::new(None);

/// X4 is done killing `object`, and takes it apart now.
extern "C" fn killed(object: Address) -> usize {
    if object.offset(component::LIFECYCLE).load_plain::<u8>() == DEAD_MARK {
        super::died(object);
    }
    call::vtable_entry_of_live::<TakeOff>(object.as_c().cast(), TAKE_OFF)(object)
}

/// X4's code there is as known, or ours already.
fn is_known() -> bool {
    SITE.installed() || image::mapped(AROUND) && image::address(AROUND).read::<[u8; 16]>() == Some(CODE)
}

/// The call becomes ours.
pub(super) fn take() -> bool {
    if SITE.installed() {
        return true;
    }
    if !is_known() {
        return false;
    }
    SITE.aim_call_through(&CALL, c"dead_objects", None);
    let near = || OwnPage::<4096>::near(&CALL, |page| SITE.reaches(page.word::<0>()));
    let Some(page) = WORD.get().or_else(near) else { return false };
    WORD.set(Some(page));
    let word = page.word::<0>();
    word.store_code(Code::of::<TakeOff>(killed));
    SITE.aim_call_through(&CALL, c"dead_objects", Some(word));
    SITE.reaches(word) && SITE.install()
}

/// It still is.
pub(super) fn is_ours() -> bool {
    SITE.owned()
}

/// X4's call as it was; false: it did not go back.
pub(super) fn put_back() -> bool {
    !SITE.installed() || SITE.restore()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The call stands where the instructions say, and calls the function we call.
    #[test]
    fn the_call_is_in_its_code() {
        let at = (CALL.rva - AROUND) as usize;
        assert_eq!(CODE[at..at + 2], [0xff, 0x90]);
        assert_eq!(CODE[at + 2..at + 6], (u32::from(TAKE_OFF.0) * 8).to_le_bytes());
        assert!(CALL.rva % 16 <= 8); // one write
    }
}
