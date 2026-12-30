//! Only the local player's Move can return the external camera to cockpit view.
//! The native stub compares the current player against an aligned cell shared with C.
use x4::data::universe;
use x4::patch::{self, CodePage, CodeWriter};
use x4::{Address, CText, image, os};

use super::c_api;
use super::owners_resolve::own;
use super::state::STATE;
use super::types::{MODE_ON, PAGE_BYTES};

/// Last guest slot with a player pointer.
pub const LAST_SLOT: u32 = 8;
/// The two instructions replaced by the call and its padding.
pub const SITE: u32 = super::x4_needs::camera_reset_site();
/// Size of those two instructions.
pub const SITE_BYTES: usize = 7;
/// The native cockpit reset immediately after the site.
pub const RESET_CALL: u32 = SITE + SITE_BYTES as u32;
/// Target of both native no-reset branches.
pub const AFTER: u32 = RESET_CALL + 5;
/// Location on the head module's near page.
pub const STUB: u32 = 0x60;
/// Bytes emitted by the shared native writer.
pub const STUB_BYTES: usize = 47;

/// Write into a bounded buffer before copying to the protected page.
pub fn write(code: &mut CodeWriter<PAGE_BYTES>) -> bool {
    let mut bytes = [0; STUB_BYTES];
    c_api::judge_bytes(bytes.as_mut_ptr()) as usize == bytes.len() && code.copy(STUB, &bytes)
}

/// The reset site's original instructions, also used for its restoration.
fn original() -> [u8; SITE_BYTES] {
    core::array::from_fn(|i| c_api::judge_head_byte(i as u32))
}

/// C excludes the two extreme displacements too.
pub fn reachable(rel: i64) -> bool {
    rel > i64::from(i32::MIN) && rel < i64::from(i32::MAX)
}

/// An unrecognized reset site leaves the already installed head hooks alone.
pub fn arm(page: CodePage<PAGE_BYTES>) {
    if STATE.judge_installed.is_set() {
        return;
    }
    let base = c_api::image_base();
    let rel = patch::rel32(image::address_in(base, SITE), page.address_at(STUB).expect("hown_page"));
    let reason = if c_api::judge_pins() == 0 {
        c"pins"
    } else if c_api::judge_target() == 0 {
        c"call"
    } else if !reachable(rel) {
        c"reach"
    } else {
        let patch = site(rel);
        STATE.judge_patched.set(patch);
        c_api::judge_owner(Address::new(0));
        c_api::judge_clear();
        if patch::swap_block(base, SITE, &original(), &patch) {
            STATE.judge_installed.set(true);
            c"-"
        } else {
            c"site"
        }
    };
    STATE.judge_why.set(CText::of(reason));
}

/// A changed installed site stops the gate.
pub fn intact(base: Address) -> bool {
    !STATE.judge_installed.is_set() || image::bytes_are_in(base, SITE, &STATE.judge_patched.get())
}

/// Forget the local player even if a changed site prevents restoration.
pub fn restore(base: Address) {
    c_api::judge_owner(Address::new(0));
    if STATE.judge_installed.is_set()
        && patch::swap_block(base, SITE, &STATE.judge_patched.get(), &original())
    {
        STATE.judge_installed.set(false);
    }
}

/// Only a fully active camera filter names a player. During a scope the universe can name a guest.
fn player(
    mode: i32,
    slot: u32,
    first: impl FnOnce() -> Address,
    guest: impl FnOnce(u32) -> Address,
) -> Address {
    match (mode, slot) {
        (MODE_ON, 1) => first(),
        (MODE_ON, 2..=LAST_SLOT) => guest(slot),
        _ => Address::new(0),
    }
}

/// Slot one as X4 sees it outside every player scope.
fn first_player(universe: Address) -> Address {
    if universe.is_null() {
        return Address::new(0);
    }
    universe.offset(universe::PLAYER.offset).read::<Address>().unwrap_or(Address::new(0))
}

/// A pass within a guest scope or on the gate's other thread cannot publish a local player.
fn on_frame(scope: u32, thread: u32, frame_thread: u32) -> bool {
    scope == 0 && thread == frame_thread
}

/// Refresh on the frame thread outside every scope. A missing player keeps the stock camera.
pub fn refresh() {
    let universe = c_api::universe_now();
    let slot = own();
    if (!STATE.judge_installed.is_set() && !STATE.blur_installed.is_set())
        || !on_frame(c_api::scope_slot(), os::thread_id(), c_api::ui_thread())
    {
        return;
    }
    let owner = player(STATE.mode.get(), slot, || first_player(universe), |k| c_api::slot_player(k));
    c_api::judge_owner(if STATE.judge_installed.is_set() { owner } else { Address::new(0) });
    c_api::blur_owner(if STATE.blur_installed.is_set() { owner } else { Address::new(0) });
}

/// The call occupies five bytes and the remaining two form a NOP before the native reset.
pub fn site(rel: i64) -> [u8; SITE_BYTES] {
    let [op, a, b, c, d] = x4::patch::call_bytes(rel);
    [op, a, b, c, d, 0x66, 0x90]
}

/// The stock frame pass runs before scopes open. An uninstalled module leaves both cells untouched. The sweep is here
/// because the gate's tick, which asks for it too, runs on X4's main thread and never on the frame thread.
pub fn frame() {
    if STATE.installed.is_set() {
        refresh();
        super::heads_filter::sweep();
        if own() == 1 {
            super::heads_filter::look(first_player(c_api::universe_now()));
        }
        super::teleport_view::arm();
        super::own_look::arm();
        super::teleport_view::own_view();
    }
}

#[cfg(test)]
/// Pure slot choice and patch bounds, independent of a loaded game.
mod tests {
    use super::super::types::{MODE_OBSERVE, MODE_OFF};
    use super::*;

    /// Only active and valid slots can supply a non-null address.
    #[test]
    fn local_slot_is_the_only_authority() {
        let resolve = |mode, k| player(mode, k, || Address::new(100), |n| Address::new(n as usize));
        assert_eq!(resolve(MODE_ON, 1).value(), 100);
        for k in 2..=LAST_SLOT {
            assert_eq!(resolve(MODE_ON, k).value(), k as usize);
        }
        assert!(resolve(MODE_ON, LAST_SLOT + 1).is_null());
        assert!(resolve(MODE_OBSERVE, 2).is_null());
        assert!(resolve(MODE_OFF, 1).is_null());
    }

    /// Only an unscoped pass on the adopted frame thread may replace the cells.
    #[test]
    fn previous_player_survives_other_scopes_and_threads() {
        assert!(on_frame(0, 7, 7));
        assert!(!on_frame(2, 7, 7));
        assert!(!on_frame(0, 1, 7));
    }

    /// Both extremes of the relative displacement fail closed.
    #[test]
    fn only_reach_inside_the_bounds() {
        assert!(!reachable(i64::from(i32::MIN)));
        assert!(!reachable(i64::from(i32::MAX)));
        assert!(reachable(0));
    }
}

#[cfg(test)]
/// The synthetic native call must resume on the same instruction as both no-reset branches.
mod site_tests {
    use super::*;

    /// The reset call follows the padding. A foreign player skips both.
    #[test]
    fn skip_covers_padding_and_reset() {
        let patch = site(-17);
        assert_eq!(&patch[..5], &x4::patch::call_bytes(-17));
        assert_eq!(&patch[5..], &[0x66, 0x90]);
        assert_eq!(SITE + SITE_BYTES as u32, RESET_CALL);
        assert_eq!(AFTER, RESET_CALL + 5);
        assert_eq!(AFTER - (SITE + 5), 7);
    }
}
