//! An object's state (whole, a wreck, being built), changed by a script only behind the running pass and the radar's
//! (X4MP_V3_SCRIPTS). The radar reads it live for each object it files, the pass for a highway's parts. A dozen script
//! actions reach it (destroy, restore, the build actions, a loadout) and children follow their parent, but one function
//! of X4's writes it: Component's virtual function 621. Its entry is ours: while the scripts run beside the pass, a call
//! that changes the state waits first. No caller holds a lock there. X4 writes the state before it takes a destroyed
//! object from its parent, so that wait (writers.rs) would come too late.
//! Row: pipe_states, and the last cause in pipe_wait_by.
use x4::data::component;
use x4::facts::{self, SiteKind};
use x4::hook::Code;
use x4::patch::{self, CodePage, Site};
use x4::{Address, Cell, image};

use super::writers;

/// SetState(object, state, with its children, which of them, a list, flag): the state before. X4 reads 32 bits of the
/// second and 8 of the third and the last; all go on as they came.
type SetState = extern "C" fn(usize, usize, usize, usize, usize, usize) -> usize;
/// A jump to ours and the way back into X4's.
type Page = CodePage<4096>;
/// The way back's place in it.
const BACK: u32 = 32;
/// X4's function, its first instruction (`mov [rsp+8], rcx`).
static ENTRY: facts::Site =
    facts::Site::new(0x003d_4440, &[0x48, 0x89, 0x4c, 0x24, 0x08], None, 0, SiteKind::Entry, 0);
/// The state's place in an object.
const STATE: usize = component::CREATION_MODE;

/// The entry in X4's code.
static SITE: Site = Site::new();
/// The page, made once a game.
static PAGE: Cell<Option<Page>> = Cell::new(None);

/// A call with this `state` changes the object's.
fn changes(object: Address, state: usize) -> bool {
    object.offset(STATE).load_plain::<u32>() != state as u32
}

/// In X4's place, any thread: the pass and the radar waited for, then X4's own.
extern "C" fn set_state(
    object: usize,
    state: usize,
    all: usize,
    which: usize,
    list: usize,
    flag: usize,
) -> usize {
    if changes(Address::new(object), state) {
        writers::before_state();
    }
    let own = PAGE.get().and_then(|page| page.address_at(BACK)).and_then(|at| at.as_c_fn::<SetState>());
    own.map_or(0, |own| own(object, state, all, which, list, flag))
}

/// The jump from X4's entry to the page, and the page's two pieces.
fn prepare() -> Option<Page> {
    if !image::mapped(ENTRY.rva) {
        return None;
    }
    let page = Page::near(&ENTRY, |page| {
        SITE.aim_entry(&ENTRY, c"pipe_path", page.address_at(0));
        SITE.aimed()
    })?;
    let head = ENTRY.original();
    let back = image::address(ENTRY.rva).offset(head.len());
    let code = Code::of::<SetState>(set_state);
    page.write(|writer| writer.jump(0, code) && writer.trampoline(BACK, head, back)).then_some(page)
}

/// The entry ours, or X4's again, with every other thread standing still.
fn swap(on: bool) -> bool {
    if SITE.installed() == on {
        return true;
    }
    let Some(frozen) = patch::freeze() else { return false };
    let done = if on { SITE.install() } else { SITE.restore() };
    frozen.thaw();
    done
}

/// At the arm of the scripts beside the pass. False: refused, X4's entry stands.
pub(super) fn arm() -> bool {
    let page = PAGE.get().or_else(prepare);
    PAGE.set(page);
    page.is_some() && swap(true)
}

/// At the stop: X4's entry again. False: someone else changed it.
pub(super) fn restore() -> bool {
    swap(false)
}

/// Not installed, or still ours (the tick check).
pub(super) fn owned() -> bool {
    !SITE.installed() || SITE.owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Only the low half of the argument is the state: what stands above it in the register changes nothing.
    #[test]
    fn a_state_set_again_waits_for_nothing() {
        let mut object = [0u32; 0x70 / 4];
        object[STATE / 4] = 2;
        let at = Address::new(object.as_ptr() as usize);
        assert!(!changes(at, 2) && !changes(at, 0x7_0000_0002));
        assert!(changes(at, 0) && changes(at, 0x2_0000_0001));
    }
}
