//! `Player::ChangeParent` (`U::Player` vtable `+0x1380`, `0x702f40` / `0x703060`) camera guard:
//! For synthetic slot players `P_2..P_N` without a camera (`+0x4e8 == NULL`), holds `pfbody_no_camera` in
//! `P_k+0x4e8` for the duration of `0x702f40` and removes it afterwards. X4 runs the full parent change
//! identically on every PC, skips `0x71a560`, leaves `P_k+0x4e8` empty (no stop 222 `slot_camera`), and
//! leaves `Universe+0x3c8/+0x3d0` untouched. Fallback restores `+0x3c8` via `0x97df60` and `+0x3d0` via
//! plain write if X4 ever overwrites them anyway.
use x4::c::void;
use x4::data::{player, universe};
use x4::guard::{self, Filter};
use x4::{Address, Ordering, Row, image};

use super::c_api;
use super::state::STATE;
use super::types::{LAST_SLOT, PARENT_SLOT_OFFSET};

/// X4 9.00 image span (`VPL_IMAGE_SPAN`).
const IMAGE_SPAN: usize = 0x6fa_9000;

/// The RVA of `U::Player`'s vtable word for `Player::ChangeParent` (`+0x1380`, slot 624).
fn parent_entry_rva() -> u32 {
    player::global::VTABLE.rva + PARENT_SLOT_OFFSET
}

/// Pure helper: resolve `ret` against `base` (returning canonical RVA via `to_rva` when in `[base, base + IMAGE_SPAN)`).
fn caller_address(ret: Address, base: Address, to_rva: impl FnOnce(Address) -> u64) -> u64 {
    if ret.is_null() {
        return 0;
    }
    if !base.is_null() && ret.value() >= base.value() && ret.value() - base.value() < IMAGE_SPAN {
        to_rva(ret)
    } else {
        ret.value() as u64
    }
}

/// Record the first guarded `Player::ChangeParent` caller's canonical 9.00 RVA (or raw address if outside image).
fn note_camera_caller(ret: Address) {
    if ret.is_null() || STATE.camera_caller.load(Ordering::Relaxed) != 0 {
        return;
    }
    let caller = caller_address(ret, c_api::image_base(), |p| c_api::rva_at_base(p));
    if caller != 0 {
        let _ = STATE.camera_caller.compare_exchange(0, caller as i64, Ordering::SeqCst, Ordering::SeqCst);
    }
}

/// Count and log the first `install(true)` failure so a missed hook is never silent.
fn install_fail(why: &str) {
    let fails = STATE.camera_install_fails.fetch_add(1, Ordering::SeqCst).wrapping_add(1);
    if fails != 1 {
        return;
    }
    let mut line = [0u8; 160];
    let mut row = Row::begin(&mut line);
    row.append_text("[X4LAN] NATIVE_GATE PFBODY_CAMERA_GUARD install_failed why=").append_text(why);
    row.append_text(" entry=").append_hex(parent_entry_rva());
    row.append_text(" fails=").append_i64(fails);
    row.append_text("\r\n");
    if row.fits() {
        let len = row.len();
        c_api::note_write(&line[..len]);
    }
}

/// Whether `player` is one of slots `2..=LAST_SLOT`'s synthetic `U::Player` objects (never slot 1).
pub fn is_slot_player(player: Address) -> bool {
    !player.is_null() && (2..=LAST_SLOT).any(|k| c_api::slot_player(k) == player)
}

/// Which of the two Universe camera words (`+0x3c8`, `+0x3d0`) changed away from non-null `before`.
fn cameras_changed(before: [Address; 2], now: [Address; 2]) -> (bool, bool) {
    (!before[0].is_null() && now[0] != before[0], !before[1].is_null() && now[1] != before[1])
}

/// Fallback: restore `Universe+0x3c8` via X4's setter (`0x97df60`) + plain fallback and `+0x3d0` via plain write
/// if either camera word changed during a synthetic slot player's parent change.
fn restore_cameras(universe_addr: Address, before: [Address; 2]) {
    let active_at = universe_addr.offset(universe::proposed::ACTIVE_CAMERA);
    let mut now = [Address::NULL; 2];
    if !active_at.read_slice(&mut now) {
        return;
    }
    let (changed0, changed1) = cameras_changed(before, now);
    if !changed0 && !changed1 {
        return;
    }
    if changed0 && let Some(setter) = STATE.set_camera.get() {
        let _ = guard::catch(Filter::AccessViolation, || setter(before[0].as_c().cast()));
    }
    let cells = [active_at, active_at.offset(size_of::<Address>())];
    if changed0 && cells[0].load_plain::<Address>() != before[0] {
        cells[0].store_plain(before[0]);
    }
    if changed1 && cells[1].load_plain::<Address>() != before[1] {
        cells[1].store_plain(before[1]);
    }
    STATE.camera_reverted.fetch_add(1, Ordering::SeqCst);
}

/// `U::Player` vtable `+0x1380` (`Player::ChangeParent`) wrapper (`pfbody_parent_change`).
pub fn parent_change(
    object: Address,
    old_parent: *mut void,
    old_conn: *mut void,
    new_parent: *mut void,
    new_conn: *mut void,
    flag: u8,
    ret: Address,
) {
    let Some(native) = STATE.parent_native.get() else { return };
    if !is_slot_player(object) {
        native(object.as_c().cast(), old_parent, old_conn, new_parent, new_conn, flag);
        return;
    }
    let base = c_api::image_base();
    let universe_addr = if base.is_null() {
        Address::NULL
    } else {
        image::address_in(base, universe::global::INSTANCE.rva).read::<Address>().unwrap_or(Address::NULL)
    };
    let mut before = [Address::NULL; 2];
    let have_cams = !universe_addr.is_null()
        && universe_addr.offset(universe::proposed::ACTIVE_CAMERA).read_slice(&mut before);
    let standin = c_api::no_camera_address();
    let placed_standin = if object.offset(player::CAMERA).read::<Address>() == Some(Address::NULL) {
        object.offset(player::CAMERA).store_plain(standin);
        STATE.camera_guarded.fetch_add(1, Ordering::SeqCst);
        note_camera_caller(ret);
        true
    } else {
        false
    };
    guard::finally(
        || native(object.as_c().cast(), old_parent, old_conn, new_parent, new_conn, flag),
        || {
            if placed_standin {
                if object.offset(player::CAMERA).read::<Address>() == Some(standin) {
                    object.offset(player::CAMERA).store_plain(Address::NULL);
                }
                if STATE.no_camera.load().iter().any(|&byte| byte != 0) {
                    STATE.no_camera.fill(0);
                }
            }
            if have_cams {
                restore_cameras(universe_addr, before);
            }
        },
    );
}

/// Swaps `U::Player` vtable `+0x1380` for `pfbody_parent_change` (`on`) or restores X4's handler (`!on`).
pub fn install(on: bool) {
    let handler_fact = &player::proposed::function::CHANGE_PARENT;
    if on && !STATE.parent_installed.is_set() {
        if x4::image::base().is_null() || c_api::image_base().is_null() {
            install_fail("image");
            return;
        }
        if !c_api::pin_holds(handler_fact) {
            install_fail("pin");
            return;
        }
        let x4_handler = image::address(handler_fact.rva);
        STATE.parent_native.set(x4_handler.as_c_fn());
        let setter_fact = &universe::proposed::pin::SET_CAMERA_WHOLE;
        if STATE.set_camera.get().is_none() && c_api::pin_holds(setter_fact) {
            STATE.set_camera.set(image::address(setter_fact.rva).as_c_fn());
        }
        if c_api::slot_swap(parent_entry_rva(), x4_handler, c_api::parent_hook()) != 0 {
            STATE.parent_installed.set(true);
        } else {
            install_fail("swap");
        }
    } else if !on && STATE.parent_installed.is_set() {
        let Some(native) = STATE.parent_native.get() else { return };
        if c_api::slot_swap(parent_entry_rva(), c_api::parent_hook(), Address::new(native as usize)) != 0 {
            STATE.parent_installed.set(false);
        }
    }
}

#[cfg(test)]
mod tests {
    use x4::{Address, data};

    use super::{caller_address, cameras_changed, parent_entry_rva};

    #[test]
    fn vtable_slot_offset_matches_player_change_parent() {
        assert_eq!(parent_entry_rva(), data::player::global::VTABLE.rva + 0x1380);
    }

    #[test]
    fn caller_address_maps_in_image_and_preserves_external() {
        let base = Address::new(0x1_4000_0000);
        let in_image = Address::new(0x1_403d_844a);
        let external = Address::new(0x7ff0_1234_5678);
        assert_eq!(caller_address(Address::NULL, base, |_| 0x999), 0);
        assert_eq!(caller_address(in_image, base, |p| (p.value() - base.value()) as u64), 0x3d_844a);
        assert_eq!(caller_address(external, base, |_| 0x999), external.value() as u64);
        assert_eq!(caller_address(in_image, Address::NULL, |_| 0x999), in_image.value() as u64);
    }

    #[test]
    fn cameras_changed_detects_active_and_player_camera_hijack() {
        let own = Address::new(0x1111_0000);
        let bad = Address::new(0x2222_0000);

        assert_eq!(cameras_changed([own, own], [own, own]), (false, false));
        assert_eq!(cameras_changed([own, own], [bad, own]), (true, false));
        assert_eq!(cameras_changed([own, own], [own, bad]), (false, true));
        assert_eq!(cameras_changed([own, own], [bad, bad]), (true, true));
        assert_eq!(cameras_changed([Address::NULL, own], [bad, bad]), (false, true));
        assert_eq!(cameras_changed([Address::NULL, Address::NULL], [bad, bad]), (false, false));
    }
}
