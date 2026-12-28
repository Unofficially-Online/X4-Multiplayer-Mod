//! K3: whether this process's four device values would let X4's look step take a mouse look value; the walker's
//! own client records a look value only while they do (the patch itself: look_swap).
use x4::data::{frame, input, platform_api, xin_base};
use x4::guard::{self, Filter};

use super::state::STATE;
use super::{at, c_api, input_object, read_object, read_pointer};
use x4::Ordering;

/// This process's four values as X4's look step reads them: true = X4 would take a mouse look value now
/// (pfoot_look_device).
pub fn look_device() -> bool {
    let Some(input_of) = input_object() else { return false };
    if input_of.offset(xin_base::proposed::MOUSE_INPUT_SWITCH).read::<u8>().unwrap_or(0) == 0 {
        return false;
    }
    let Some(device) = read_object(input_of.offset(input::proposed::DEVICE)) else { return false };
    let Some(vtable) = read_object(device) else { return false };
    let active =
        guard::catch(Filter::AccessViolation, || c_api::device_is_active(vtable, device)).unwrap_or(false);
    if !active {
        return false;
    }
    let Some(flag_at) = read_object(at(frame::global::OBJECT.rva)) else { return false };
    if flag_at.read::<u8>().unwrap_or(0) == 0 {
        return false;
    }
    if c_api::is_steam() == 0 {
        return true; // GOG's X4 has no overlay to ask about, and its shop object ends before that byte
    }
    let Some(holder) = read_object(at(input::global::LOOK_HOLDER.rva)) else { return false };
    if let Some(platform) =
        read_pointer(holder.offset(platform_api::proposed::PLATFORM.offset)).filter(|p| !p.is_null())
        && platform.offset(input::proposed::LOOK_HELD).read::<u8>().is_none_or(|held| held != 0)
    {
        return false;
    }
    true
}

/// The capture of a look value on the walker's own client: false = this client's device would not take it
/// (pfoot_look_record).
pub fn look_record() -> bool {
    if !STATE.look_patched.is_set() || STATE.look_scripted.is_set() || look_device() {
        return true;
    }
    STATE.look_held.fetch_add(1, Ordering::SeqCst);
    false
}
