//! Presentation-only Steam Rich Presence via X4's already-loaded `steam_api64.dll` (zero binary patches).
//! Resolves `SteamAPI_SteamFriends_v017`, `SetRichPresence`, and `ClearRichPresence` dynamically; fails silent if absent.

use core::ffi::{CStr, c_char, c_void};

use x4::lua::Lua;
use x4::os;

/// Maximum status text bytes copied into the C string buffer (excluding NUL).
const STATUS_CAP: usize = 255;
/// Maximum anonymous player-group identifier bytes (excluding NUL).
const GROUP_CAP: usize = 63;
/// Maximum player count forwarded as `steam_player_group_size`.
const GROUP_SIZE_MAX: u32 = 64;

/// `steam_api64.dll` (Windows) or `libsteam_api.so` (Linux) as NUL-terminated UTF-16 for `x4::os::export`.
#[cfg(windows)]
const STEAM_API_DLL: [u16; 16] = [
    b's' as u16,
    b't' as u16,
    b'e' as u16,
    b'a' as u16,
    b'm' as u16,
    b'_' as u16,
    b'a' as u16,
    b'p' as u16,
    b'i' as u16,
    b'6' as u16,
    b'4' as u16,
    b'.' as u16,
    b'd' as u16,
    b'l' as u16,
    b'l' as u16,
    0,
];

/// `libsteam_api.so` as NUL-terminated UTF-16 for `x4::os::export` (`dl_iterate_phdr` + `dlsym` on Linux).
#[cfg(not(windows))]
const STEAM_API_DLL: [u16; 16] = [
    b'l' as u16,
    b'i' as u16,
    b'b' as u16,
    b's' as u16,
    b't' as u16,
    b'e' as u16,
    b'a' as u16,
    b'm' as u16,
    b'_' as u16,
    b'a' as u16,
    b'p' as u16,
    b'i' as u16,
    b'.' as u16,
    b's' as u16,
    b'o' as u16,
    0,
];

/// C ABI of `SteamAPI_SteamFriends_v017`.
type SteamFriendsFn = unsafe extern "C" fn() -> *mut c_void;
/// C ABI of `SteamAPI_ISteamFriends_SetRichPresence` (`u8` avoids UB on C++ `bool` return).
type SetRichPresenceFn = unsafe extern "C" fn(*mut c_void, *const c_char, *const c_char) -> u8;
/// C ABI of `SteamAPI_ISteamFriends_ClearRichPresence`.
type ClearRichPresenceFn = unsafe extern "C" fn(*mut c_void);

/// Resolved entry points from an already-loaded `steam_api64.dll` (or unit-test fakes).
#[derive(Clone, Copy)]
struct SteamApi {
    friends: SteamFriendsFn,
    set_rich_presence: SetRichPresenceFn,
    clear_rich_presence: ClearRichPresenceFn,
}

/// Resolve the three `ISteamFriends` exports from an already-loaded `steam_api64.dll`.
fn resolve_steam_api() -> Option<SteamApi> {
    let f_addr = os::export(&STEAM_API_DLL, c"SteamAPI_SteamFriends_v017")?;
    let s_addr = os::export(&STEAM_API_DLL, c"SteamAPI_ISteamFriends_SetRichPresence")?;
    let c_addr = os::export(&STEAM_API_DLL, c"SteamAPI_ISteamFriends_ClearRichPresence")?;
    if f_addr.is_null() || s_addr.is_null() || c_addr.is_null() {
        return None;
    }
    // SAFETY: Each non-null address came directly from GetProcAddress on steam_api64.dll for its matching flat C API.
    let friends = unsafe { core::mem::transmute::<usize, SteamFriendsFn>(f_addr.value()) };
    // SAFETY: Same verified Steamworks flat C API export signature for SetRichPresence.
    let set_rich_presence = unsafe { core::mem::transmute::<usize, SetRichPresenceFn>(s_addr.value()) };
    // SAFETY: Same verified Steamworks flat C API export signature for ClearRichPresence.
    let clear_rich_presence = unsafe { core::mem::transmute::<usize, ClearRichPresenceFn>(c_addr.value()) };
    Some(SteamApi { friends, set_rich_presence, clear_rich_presence })
}

/// Copy sanitized printable text into a NUL-terminated C buffer, returning bytes written.
fn copy_sanitized<const N: usize>(src: &[u8], dst: &mut [c_char; N]) -> usize {
    let limit = N.saturating_sub(1);
    let mut len = 0usize;
    for &byte in src {
        if len >= limit {
            break;
        }
        if byte == 0 || byte < 0x20 || byte == 0x7f {
            continue;
        }
        dst[len] = byte as c_char;
        len += 1;
    }
    dst[len] = 0;
    len
}

/// Format an unsigned integer into a NUL-terminated ASCII C buffer.
fn format_u32(mut value: u32, dst: &mut [c_char; 16]) -> usize {
    let mut digits = [0u8; 10];
    let mut count = 0usize;
    loop {
        digits[count] = b'0' + (value % 10) as u8;
        count += 1;
        value /= 10;
        if value == 0 {
            break;
        }
    }
    for i in 0..count {
        dst[i] = digits[count - 1 - i] as c_char;
    }
    dst[count] = 0;
    count
}

/// Call `SetRichPresence(friends, key, value)` via a resolved `SteamApi`.
fn set_key(api: &SteamApi, friends: *mut c_void, key: &CStr, value: *const c_char) -> bool {
    // SAFETY: `friends` is non-null from `SteamAPI_SteamFriends_v017`; `key` and `value` are NUL-terminated C strings.
    unsafe { (api.set_rich_presence)(friends, key.as_ptr(), value) != 0 }
}

/// Publish Steam Rich Presence keys using an already-resolved `SteamApi`.
fn set_rich_presence_with(api: &SteamApi, status: &[u8], group_id: &[u8], group_size: u32) -> bool {
    // SAFETY: SteamAPI_SteamFriends_v017 takes no arguments and returns NULL when Steam is uninitialized.
    let friends = unsafe { (api.friends)() };
    if friends.is_null() {
        return false;
    }
    let mut status_buf = [0 as c_char; STATUS_CAP + 1];
    let status_len = copy_sanitized(status, &mut status_buf);
    if status_len == 0 {
        return false;
    }
    let ok_status = set_key(api, friends, c"status", status_buf.as_ptr());

    let mut group_buf = [0 as c_char; GROUP_CAP + 1];
    let group_len = copy_sanitized(group_id, &mut group_buf);
    let group_ptr = if group_len > 0 { group_buf.as_ptr() } else { c"".as_ptr() };
    let _ = set_key(api, friends, c"steam_player_group", group_ptr);

    let clamped = group_size.min(GROUP_SIZE_MAX);
    let mut size_buf = [0 as c_char; 16];
    let size_ptr = if clamped > 0 {
        let _ = format_u32(clamped, &mut size_buf);
        size_buf.as_ptr()
    } else {
        c"".as_ptr()
    };
    let _ = set_key(api, friends, c"steam_player_group_size", size_ptr);
    ok_status
}

/// Clear all Steam Rich Presence keys using an already-resolved `SteamApi`.
fn clear_rich_presence_with(api: &SteamApi) -> bool {
    // SAFETY: SteamAPI_SteamFriends_v017 takes no arguments and returns NULL when Steam is uninitialized.
    let friends = unsafe { (api.friends)() };
    if friends.is_null() {
        return false;
    }
    // SAFETY: `friends` is non-null and obtained from SteamAPI_SteamFriends_v017 in this process.
    unsafe { (api.clear_rich_presence)(friends) };
    true
}

/// Publish Steam Rich Presence (`status`, `steam_player_group`, `steam_player_group_size`); fails silent without Steam.
pub fn set_rich_presence(status: &[u8], group_id: &[u8], group_size: u32) -> bool {
    match resolve_steam_api() {
        Some(api) => set_rich_presence_with(&api, status, group_id, group_size),
        None => false,
    }
}

/// Clear Steam Rich Presence keys on session exit; fails silent without Steam.
pub fn clear_rich_presence() -> bool {
    match resolve_steam_api() {
        Some(api) => clear_rich_presence_with(&api),
        None => false,
    }
}

/// Clamp a Lua numeric player-count argument into `0..=GROUP_SIZE_MAX`.
fn clamp_group_size(value: f64) -> u32 {
    if !value.is_finite() || value <= 0.0 {
        return 0;
    }
    if value >= f64::from(GROUP_SIZE_MAX) {
        return GROUP_SIZE_MAX;
    }
    value as u32
}

/// Lua export `gate.steam_rich_presence(status, group_id, group_size)`: returns 1 on success, 0 otherwise.
#[unsafe(no_mangle)]
pub extern "C" fn x4gate_lua_steam_rich_presence(state: *mut c_void) -> i32 {
    let mut lua = Lua::from_c(state);
    let ok = match lua.text(1) {
        Some(status) => {
            let group_id = lua.text(2).unwrap_or(&[]);
            let group_size = clamp_group_size(lua.number(3));
            set_rich_presence(status, group_id, group_size)
        }
        None => false,
    };
    lua.push_flag(ok);
    1
}

/// Lua export `gate.steam_rich_presence_clear()`: clears Steam Rich Presence and returns 1 on success, 0 otherwise.
#[unsafe(no_mangle)]
pub extern "C" fn x4gate_lua_steam_rich_presence_clear(state: *mut c_void) -> i32 {
    let mut lua = Lua::from_c(state);
    let ok = clear_rich_presence();
    lua.push_flag(ok);
    1
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::ffi::CStr;
    use std::string::String;
    use std::vec::Vec;

    thread_local! {
        static RECORDED: RefCell<Vec<(String, String)>> = const { RefCell::new(Vec::new()) };
        static CLEARS: RefCell<u32> = const { RefCell::new(0) };
        static FRIENDS_PTR: RefCell<usize> = const { RefCell::new(0x1234) };
    }

    /// Fake `SteamAPI_SteamFriends_v017` returning the configured test handle.
    unsafe extern "C" fn fake_friends() -> *mut c_void {
        FRIENDS_PTR.with(|p| *p.borrow() as *mut c_void)
    }

    /// Fake `SteamAPI_ISteamFriends_SetRichPresence` capturing `(key, value)` pairs.
    unsafe extern "C" fn fake_set(_friends: *mut c_void, key: *const c_char, value: *const c_char) -> u8 {
        // SAFETY: Test helper called with NUL-terminated C strings constructed by `set_rich_presence_with`.
        let k = unsafe { CStr::from_ptr(key) }.to_string_lossy().into_owned();
        // SAFETY: Test helper called with NUL-terminated C strings constructed by `set_rich_presence_with`.
        let v = unsafe { CStr::from_ptr(value) }.to_string_lossy().into_owned();
        RECORDED.with(|r| r.borrow_mut().push((k, v)));
        1
    }

    /// Fake `SteamAPI_ISteamFriends_ClearRichPresence` incrementing the clear counter.
    unsafe extern "C" fn fake_clear(_friends: *mut c_void) {
        CLEARS.with(|c| *c.borrow_mut() += 1);
    }

    /// Build a mock `SteamApi` backed by thread-local recorders.
    fn mock_api() -> SteamApi {
        RECORDED.with(|r| r.borrow_mut().clear());
        CLEARS.with(|c| *c.borrow_mut() = 0);
        FRIENDS_PTR.with(|p| *p.borrow_mut() = 0x1234);
        SteamApi { friends: fake_friends, set_rich_presence: fake_set, clear_rich_presence: fake_clear }
    }

    /// Setting status + group id + group size writes all three Steam Rich Presence keys.
    #[test]
    fn sets_status_group_and_size() {
        let api = mock_api();
        assert!(set_rich_presence_with(&api, b"X4 Online - In Sync (2 players)", b"x4_abc123", 2));
        RECORDED.with(|r| {
            let rows = r.borrow();
            assert_eq!(rows.len(), 3);
            assert_eq!(rows[0], ("status".into(), "X4 Online - In Sync (2 players)".into()));
            assert_eq!(rows[1], ("steam_player_group".into(), "x4_abc123".into()));
            assert_eq!(rows[2], ("steam_player_group_size".into(), "2".into()));
        });
    }

    /// Control characters are stripped and oversized strings are safely truncated without panic.
    #[test]
    fn sanitizes_control_bytes_and_truncates() {
        let api = mock_api();
        let mut long = vec![b'A'; 300];
        long[0] = b'\n';
        long[1] = 0x07;
        assert!(set_rich_presence_with(&api, &long, b"grp\r\n1", 99));
        RECORDED.with(|r| {
            let rows = r.borrow();
            assert_eq!(rows[0].1.len(), STATUS_CAP);
            assert!(!rows[0].1.contains('\n'));
            assert_eq!(rows[1].1, "grp1");
            assert_eq!(rows[2].1, "64");
        });
    }

    /// Empty group id or zero group size clears the group keys; empty status returns false.
    #[test]
    fn empty_group_clears_group_keys_and_empty_status_fails_silent() {
        let api = mock_api();
        assert!(set_rich_presence_with(&api, b"In Multiplayer Lobby", b"", 0));
        RECORDED.with(|r| {
            let rows = r.borrow();
            assert_eq!(rows[1], ("steam_player_group".into(), String::new()));
            assert_eq!(rows[2], ("steam_player_group_size".into(), String::new()));
        });
        assert!(!set_rich_presence_with(&api, b"\x00\n\r", b"x4_1", 2));
    }

    /// Null `ISteamFriends*` and missing `steam_api64.dll` fail silent cleanly.
    #[test]
    fn null_friends_and_missing_dll_fail_silent() {
        let api = mock_api();
        FRIENDS_PTR.with(|p| *p.borrow_mut() = 0);
        assert!(!set_rich_presence_with(&api, b"Playing", b"g", 2));
        assert!(!clear_rich_presence_with(&api));
        assert!(!set_rich_presence(b"Playing", b"g", 2));
        assert!(!clear_rich_presence());
    }

    /// `clear_rich_presence_with` invokes `ClearRichPresence` once.
    #[test]
    fn clear_invokes_steam_clear() {
        let api = mock_api();
        assert!(clear_rich_presence_with(&api));
        CLEARS.with(|c| assert_eq!(*c.borrow(), 1));
    }

    /// `clamp_group_size` handles negative, NaN, infinite, and oversized floats safely.
    #[test]
    fn clamp_group_size_handles_edge_floats() {
        assert_eq!(clamp_group_size(-5.0), 0);
        assert_eq!(clamp_group_size(f64::NAN), 0);
        assert_eq!(clamp_group_size(f64::INFINITY), 0);
        assert_eq!(clamp_group_size(0.0), 0);
        assert_eq!(clamp_group_size(4.0), 4);
        assert_eq!(clamp_group_size(999.0), GROUP_SIZE_MAX);
    }
}
