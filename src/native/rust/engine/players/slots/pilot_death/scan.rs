//! Run a seated player's scan in that player's scope and forward the five shared posts before X4.
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use x4::data::event_source;
use x4::float::to_i64_c;
use x4::{Address, Row, image};

use super::c_api;
use super::entry_sites::SCAN;
use super::scan_log;
use super::types::{PLAYER_SLOTS, SCAN_POSTS};
use crate::perf::sector_owner::scans;

/// No nested scope, no first player and no unseated match.
pub fn slot(player: Address) -> u32 {
    if player.is_null() || c_api::scope_slot() != 0 {
        return 0;
    }
    (2..=PLAYER_SLOTS).find(|&k| c_api::seated(k) != 0 && c_api::slot_player(k) == player).unwrap_or(0)
}

/// A failed entry still runs X4's routine and counts as a plain scan. Where another PC works out that player's place, what
/// comes of the scan is told.
pub fn run(player: Address, flag: u8) {
    if scans::skips(player) {
        return;
    }
    let target = SCAN.target(c_api::scan_test());
    let native: extern "C" fn(Address, u8) = target.as_c_fn().expect("scan");
    let before = scan_log::take(player);
    let k = slot(player);
    c_api::scanner_set(scan_log::label(player));
    if k == 0 {
        native(player, flag);
        probe_take(player);
    } else if c_api::scope_enter(k) == 0 {
        c_api::scans_plain_add();
        native(player, flag);
    } else {
        c_api::scans_scoped_add();
        native(player, flag);
        probe_take(player);
        c_api::scope_leave(k);
    }
    c_api::scanner_set(0);
    scan_log::after(player, &before);
}

// ---- bug-scan probe (test branch, read only) ----
// What X4's routine left on a player after its run, per slot (1: a player no slot 2..N seats): the runs, the nearest
// leak's squared distance, that leak in the view's frame, the activity, the unlock's object, the parent, the first
// controlled object and the slot's own ship. Nothing is written into X4.
/// F32, squared metres; 1e10 when the routine found no leak.
const PROBE_NEAREST: usize = 0x7370;
/// Three f32: the nearest leak in the view's frame (z ahead).
const PROBE_FRAME: usize = 0x7380;
/// I32: 3 = scan mode.
const PROBE_ACTIVITY: usize = 0x6ab4;
/// U64: the object being unlocked.
const PROBE_TARGET: usize = 0x8a5f0;
/// The player's parent.
const PROBE_PARENT: usize = 0x70;
/// The controlled objects: begin, end.
const PROBE_LIST: usize = 0x308;
/// The fields kept per slot.
const PROBE_FIELDS: usize = 10;
/// Slots 0 (unused), 1 and 2.
const PROBE_SLOTS: usize = 3;
/// The kept fields per slot.
static PROBE: [[AtomicU64; PROBE_FIELDS]; PROBE_SLOTS] =
    [const { [const { AtomicU64::new(0) }; PROBE_FIELDS] }; PROBE_SLOTS];

/// The probe's slot of `player`: a seated slot 2.., else 1.
fn probe_slot(player: Address) -> usize {
    (2..PROBE_SLOTS as u32).find(|&k| c_api::seated(k) != 0 && c_api::slot_player(k) == player).unwrap_or(1)
        as usize
}

/// Keep what the routine left on `player` for the status row.
fn probe_take(player: Address) {
    if player.is_null() {
        return;
    }
    let k = probe_slot(player);
    let f = &PROBE[k];
    let bits = |at: usize| u64::from(player.offset(at).read::<u32>().unwrap_or(0));
    f[0].fetch_add(1, Ordering::Relaxed);
    f[1].store(bits(PROBE_NEAREST), Ordering::Relaxed);
    f[2].store(bits(PROBE_FRAME), Ordering::Relaxed);
    f[3].store(bits(PROBE_FRAME + 4), Ordering::Relaxed);
    f[4].store(bits(PROBE_FRAME + 8), Ordering::Relaxed);
    f[5].store(bits(PROBE_ACTIVITY), Ordering::Relaxed);
    f[6].store(player.offset(PROBE_TARGET).read::<u64>().unwrap_or(0), Ordering::Relaxed);
    let id = |a: Address| if a.is_null() { 0 } else { a.offset(8).read::<u64>().unwrap_or(0) };
    f[7].store(
        id(player.offset(PROBE_PARENT).read::<Address>().unwrap_or(Address::new(0))),
        Ordering::Relaxed,
    );
    let begin = player.offset(PROBE_LIST).read::<Address>().unwrap_or(Address::new(0));
    let end = player.offset(PROBE_LIST + 8).read::<Address>().unwrap_or(Address::new(0));
    let first = if begin.is_null() || end.value() <= begin.value() {
        0
    } else {
        id(begin.read::<Address>().unwrap_or(Address::new(0)))
    };
    f[8].store(first, Ordering::Relaxed);
    f[9].store(if k >= 2 { c_api::occupied_id(k as u32) } else { 0 }, Ordering::Relaxed);
}

/// " scanprobe=k:runs/d2/x/y/z/act/target/parent/first/ship;" for slots 1 and 2 (lengths in cm, d2 in m2).
pub fn probe_row(row: &mut Row<'_>) {
    row.append_text(" scanprobe=");
    for (k, f) in PROBE.iter().enumerate().skip(1) {
        let v = |i: usize| f[i].load(Ordering::Relaxed);
        let fl = |i: usize| f32::from_bits(v(i) as u32);
        row.append_uint(k as u32).append_text(":").append_u64(v(0));
        row.append_text("/").append_i64(to_i64_c(f64::from(fl(1))));
        for i in 2..5 {
            row.append_text("/").append_i64(to_i64_c(f64::from(fl(i)) * 100.0));
        }
        row.append_text("/").append_i64(v(5) as u32 as i32 as i64);
        for i in 6..10 {
            row.append_text("/").append_hex_u64(v(i));
        }
        row.append_text(";");
    }
}

/// Forward only the scoped player's own post, then pass the original event and flags through unchanged. Of a leak that is open
/// now the other PCs hear (`scans::posts`).
pub fn post(source: Address, event: Address, time: f64, immediate: u8) -> usize {
    let k = c_api::scope_slot();
    let forwarded = (2..=PLAYER_SLOTS).contains(&k)
        && !source.is_null()
        && source == c_api::slot_player(k)
        && !event.is_null();
    if forwarded {
        c_api::scan_posts_forwarded_add();
        c_api::scan_forward(k, event, time);
    }
    scan_log::event(source, event, forwarded);
    if !event.is_null() {
        scans::posts(source, event);
    }
    let entry = image::address_in(c_api::native_base(), event_source::function::POST_EVENT.rva);
    let send: extern "C" fn(Address, Address, f64, u8) -> usize = entry.as_c_fn().expect("scan post");
    send(source, event, time, immediate)
}

/// Count only successful restores, including during rollback.
fn remove(i: u32) {
    if c_api::scan_remove(i) != 0 {
        c_api::scan_count_down();
    }
}

/// The routine's body was X4's own at an arm, before the first tick.
static BODY_SEEN: AtomicBool = AtomicBool::new(false);

/// At the arm: is the routine's body X4's own? The sectors' owners put calls of their own into it at the first step's begin
/// (`sector_owner::scans`), in front of this module's first pass, and they stay there for later sessions.
pub fn body_look() {
    if c_api::scan_body_pinned() != 0 {
        BODY_SEEN.store(true, Ordering::Relaxed);
    }
}

/// The body is X4's own, or was at an arm: each post's own bytes are looked at when it goes in.
fn body_known() -> bool {
    BODY_SEEN.load(Ordering::Relaxed) || c_api::scan_body_pinned() != 0
}

/// On a failed installation, undo the prefix in reverse order.
pub fn install_posts() {
    if c_api::scan_posts_installed() != 0 || c_api::scan_installed() == 0 || !body_known() {
        return;
    }
    for i in 0..SCAN_POSTS {
        if c_api::scan_install_site(i) == 0 {
            for previous in (0..i).rev() {
                remove(previous);
            }
            return;
        }
        c_api::scan_count_up();
    }
}

/// Ordinary teardown walks forward until no posts remain.
pub fn restore_posts() {
    for i in 0..SCAN_POSTS {
        if c_api::scan_posts_installed() == 0 {
            break;
        }
        remove(i);
    }
}
