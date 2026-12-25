//! Lua: gate.ui_key(vk), gate.ui_key_map(code, map), gate.ui_char_key(code point), gate.ui_foreground().
use x4::float::{to_i32_c, to_u32_c};
use x4::lua::Lua;
use x4::os;

use super::{c_api, focus_latch, keys_read};

/// gate.ui_key(vk): the key's state while the window is in front, 0 behind, nil outside 1..254.
pub fn ui_key(lua: &mut Lua) -> i32 {
    let state = keys_read::key_state(to_i32_c(lua.number(1)));
    if state < 0 {
        lua.push_nil();
    } else {
        lua.push_number(f64::from(state));
    }
    1
}

/// gate.ui_foreground(): 1 while the window is in front, whose is (os::Front), 1 in X4's text mode; refreshes the cursor's
/// mode when it comes back.
pub fn ui_foreground(lua: &mut Lua) -> i32 {
    let front = keys_read::foreground();
    focus_latch::note(front);
    lua.push_number(if front { 1.0 } else { 0.0 });
    lua.push_number(f64::from(keys_read::front() as u8));
    lua.push_number(f64::from(c_api::text_mode()));
    3
}

/// gate.ui_key_map(code, map): the system's key mapping for map 1 or 2, else nil.
pub fn ui_key_map(lua: &mut Lua) -> i32 {
    let code = lua.number(1);
    let map = lua.number(2);
    // C's own comparisons: a NaN code passes them (a range `contains` would refuse it).
    #[allow(clippy::manual_range_contains)]
    let refused = code < 0.0 || code > 65535.0 || (map != 1.0 && map != 2.0);
    if refused {
        lua.push_nil();
        return 1;
    }
    lua.push_number(f64::from(os::map_virtual_key(to_u32_c(code), to_u32_c(map))));
    1
}

/// gate.ui_char_key(code point): VkKeyScanW on X4's UI thread (the window's layout): vk + 256 * Shift 1 / Ctrl 2 /
/// Alt 4 (AltGr = Ctrl+Alt), nil when no key types it; the chat's '/' and '\' on any layout (M.char_key).
pub fn ui_char_key(lua: &mut Lua) -> i32 {
    match char_key(lua.number(1), os::vk_key_scan) {
        Some(key) => lua.push_number(f64::from(key)),
        None => lua.push_nil(),
    }
    1
}

/// The answer of `scan` (VkKeyScanW) for a code point: none outside 1..0xFFFF (NaN too) or where no key types it.
fn char_key(code: f64, scan: impl Fn(u16) -> i16) -> Option<u16> {
    if !(1.0..=65535.0).contains(&code) {
        return None;
    }
    let unit = u16::try_from(to_u32_c(code)).ok()?;
    let bits = u16::from_ne_bytes(scan(unit).to_ne_bytes());
    // -1 (0xFFFF): no key; a low byte of 0xFF: none either
    if bits & 0xff == 0xff {
        return None;
    }
    Some(bits)
}

#[cfg(test)]
mod tests {
    use super::char_key;

    /// A German layout's answers pass through; no key, a low byte of 0xFF and code points outside 1..0xFFFF: nil.
    #[test]
    fn char_key_takes_one_utf16_unit_and_drops_no_key() {
        let german = |unit: u16| match unit {
            0x2f => 0x0137, // '/': Shift+7
            0x5c => 0x06db, // '\': AltGr+ß
            _ => -1,
        };
        assert_eq!(char_key(47.0, german), Some(0x0137));
        assert_eq!(char_key(92.0, german), Some(0x06db));
        assert_eq!(char_key(64.0, german), None);
        for refused in [0.0, -1.0, 65536.0, f64::NAN, f64::INFINITY] {
            assert_eq!(char_key(refused, |_| 0x00bf), None);
        }
        assert_eq!(char_key(47.0, |_| 0x00ff), None);
    }
}
