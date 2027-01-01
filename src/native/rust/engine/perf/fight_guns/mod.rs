//! The guns and bullets of a battle on every core (lane fight-guns of the assembly line prototype, 23 Dec).
//! X4 aims, decides and moves each weapon in the middle of the one serial walk that moves the ships; here the walk only
//! lists them, and after it X4's own code runs for all of them at once on the job threads, all reading the same final
//! poses; what reaches beyond a weapon (shots, events) follows on the main thread, in an order equal on every client (guns.rs).
//! Switch X4MP_FIGHT_GUNS (bits): 1 guns verify (X4's serial result stands, a worker's decision is compared with it),
//! 2 guns on, 4 bullets on (bullets.rs), 8 (with 2) the end of a gun's Move on the workers too, 16 (with 6) one
//! parallel part for both, 32 the helpers are woken a little before the walk ends, 64 (with 2) guns with nothing to do are
//! left out, 128 (with 2) they run and it is proven that they do nothing (rest.rs). Unset or 0: off, X4's own.
//! X4MP_FIGHT_GUNS_WORKERS = threads at work, the main one included (unset: by the processor); it changes no result.
//! `1s`: the even slots have that many, the odd ones the processor's own number, so that a session's desync check
//! compares worker counts.
//! X4MP_FIGHT_GUNS_LOG=1: what each gun aims with, a line a step in the note file (aim_trace.rs; a measurement).
//! Every client of a session needs the same X4MP_FIGHT_GUNS (bits 64 and 128 aside). Fields fg_* in the PERF_ENGINE row.
mod aim_trace;
mod batch;
pub(crate) mod bullets;
pub(crate) mod cast_trace;
mod escape;
mod evasion;
pub(crate) mod guns;
mod hooks;
mod listeners;
mod noticed;
mod pool;
mod rest;
mod x4_needs;

use core::sync::atomic::{AtomicU32, Ordering::Relaxed};

use x4::hook::Code;
use x4::{Cell, Row};

use crate::determinism::attention::view_points::c_api::local_slot;
use crate::perf::{ab, switches, walk_root};

/// Guns: compare only.
const GUNS_VERIFY: u32 = 1;
/// Guns: on.
const GUNS_ON: u32 = 2;
/// Bullets: on.
const BULLETS_ON: u32 = 4;
/// Guns: their animation and heat part on the workers too.
const TAILS_ON: u32 = 8;
/// The helpers are woken a little before the end of the walk.
const AHEAD: u32 = 32;
/// One parallel part for guns and bullets.
const TOGETHER: u32 = 16;
/// Not read yet.
const UNREAD: u32 = u32::MAX;

/// X4MP_FIGHT_GUNS.
static SWITCH: AtomicU32 = AtomicU32::new(UNREAD);
/// Helpers beside the main thread.
static HELPERS: AtomicU32 = AtomicU32::new(0);
/// Helpers of the odd slots (`HELPERS` when the setting has no 's').
static ODD_HELPERS: AtomicU32 = AtomicU32::new(0);
/// 0 not tried, 1 in, 2 refused.
static INSTALLED: AtomicU32 = AtomicU32::new(0);

/// The decimal number in `text[..len]`.
fn number(text: &[u8], len: u32) -> Option<u32> {
    let digits = text.get(..len as usize)?;
    if digits.is_empty() || !digits.iter().all(u8::is_ascii_digit) {
        return None;
    }
    Some(digits.iter().fold(0, |v, &d| v * 10 + u32::from(d - b'0')))
}

/// The switch, read once.
fn switch() -> u32 {
    let now = SWITCH.load(Relaxed);
    if now != UNREAD {
        return now;
    }
    let mut text = [0u8; 4];
    let len = switches::setting(c"X4MP_FIGHT_GUNS", &mut text);
    let value = number(&text, len).unwrap_or(0);
    let len = switches::setting(c"X4MP_FIGHT_GUNS_WORKERS", &mut text);
    let auto = crate::determinism::navigation::path_parallel::auto_max_helpers();
    let staggered = len > 0 && text.get(len as usize - 1) == Some(&b's');
    let helpers = number(&text, len - u32::from(staggered)).map_or(auto, |threads| threads.max(1) - 1);
    let most = escape::THREADS as u32 - 1;
    HELPERS.store(helpers.min(most), Relaxed);
    ODD_HELPERS.store(if staggered { auto } else { helpers }.min(most), Relaxed);
    SWITCH.store(value, Relaxed);
    value
}

/// The switch in this step: a comparison's off half (X4MP_AB_OF=guns_more) goes without TAILS_ON, TOGETHER and AHEAD.
fn now() -> u32 {
    let more = if ab::on(ab::Change::GunsMore) { 0 } else { TAILS_ON | TOGETHER | AHEAD };
    switch() & !more
}

/// The install failed.
pub(crate) fn refused() -> bool {
    INSTALLED.load(Relaxed) == 2
}

/// Asked for at all.
pub(crate) fn requested() -> bool {
    switch() != 0
}

/// This client's helpers.
fn helpers() -> u32 {
    if local_slot().is_multiple_of(2) { HELPERS.load(Relaxed) } else { ODD_HELPERS.load(Relaxed) }
}

/// Before the walk. A comparison's off half (X4MP_AB_OF=fight_guns, the same steps on every client) lists nothing: the
/// walk runs every Move itself.
fn before() {
    if !ab::on(ab::Change::FightGuns) {
        return;
    }
    rest::before(if switch() & GUNS_ON != 0 { switch() } else { 0 });
    guns::before(now() & TAILS_ON != 0);
    bullets::before();
}

/// Frame thread, the walk soon over (three quarters of last step's guns are listed, or fight-move's batch is joined):
/// wake the helpers (AHEAD).
pub(crate) fn soon() {
    if now() & AHEAD != 0 && INSTALLED.load(Relaxed) == 1 && ab::on(ab::Change::FightGuns) {
        pool::soon(helpers());
    }
}

/// After the walk: the guns, then the bullets, or (TOGETHER) part 1 of both as one.
fn after() {
    let helpers = helpers();
    if now() & TOGETHER != 0 {
        batch::work([Some(guns::SIDE), Some(bullets::SIDE)], helpers);
    } else {
        batch::work([Some(guns::SIDE), None], helpers);
        batch::work([Some(bullets::SIDE), None], helpers);
    }
    guns::trace();
}

/// Our code page once written.
static PAGE: Cell<Option<escape::Page>> = Cell::new(None);
/// The guns' jumps come first on the page, then the bullets'.
const GUN_JUMPS: usize = x4_needs::SITES.len();
/// All of them.
const JUMPS: usize = GUN_JUMPS + x4_needs::HIT_SITES.len();

/// The page with every stub, in reach of every site.
fn page() -> Option<escape::Page> {
    let mut sites = [0u32; JUMPS];
    let mut stubs: [Code; JUMPS] = [bullets::stub(); JUMPS];
    for (i, (site, stub)) in x4_needs::SITES.iter().zip(guns::stubs()).enumerate() {
        sites[i] = site.0;
        stubs[i] = stub;
    }
    sites[GUN_JUMPS..].copy_from_slice(&x4_needs::HIT_SITES);
    let page = escape::prepare(x4_needs::DECISION, &sites, &stubs)?;
    PAGE.set(Some(page));
    Some(page)
}

/// Every part the switch asks for, or none.
fn install(value: u32) -> bool {
    let Some(page) = page() else { return false };
    let mode = if value & GUNS_ON != 0 { 2 } else { value & GUNS_VERIFY };
    (mode == 0 || evasion::install() && guns::install(page, mode))
        && (value & BULLETS_ON == 0 || bullets::install(page, GUN_JUMPS))
        && walk_root::set_around(Some((before, after)))
}

/// Frame thread, start of a gated step: installed before the first step it could change.
pub(crate) fn step_begin() {
    let value = switch();
    if value == 0 || INSTALLED.load(Relaxed) != 0 {
        return;
    }
    let ok = install(value);
    if !ok {
        restore();
    }
    INSTALLED.store(if ok { 1 } else { 2 }, Relaxed);
}

/// The gate's stop.
pub(crate) fn restore() -> bool {
    let Some(page) = PAGE.get() else { return true };
    let guns = guns::restore(page) & evasion::restore();
    bullets::restore(page, GUN_JUMPS) && guns
}

/// Fields fg_*.
pub(crate) fn fields(row: &mut Row<'_>) {
    row.u64("fg_switch", u64::from(switch()));
    row.u64("fg_in", u64::from(INSTALLED.load(Relaxed)));
    row.u64("fg_helpers", u64::from(helpers()));
    row.u64("fg_helped", pool::HELPED.load(Relaxed));
    row.u64("fg_helper_runs", pool::HELPERS.load(Relaxed));
    row.u64("fg_refused", pool::REFUSED.load(Relaxed));
    row.u64("fg_ahead", pool::CALLED.load(Relaxed));
    row.u64("fg_ns_wake", pool::WAITS[0].load(Relaxed));
    row.u64("fg_ns_wait", pool::WAITS[1].load(Relaxed));
    guns::fields(row);
    evasion::fields(row);
    bullets::fields(row);
}

#[cfg(test)]
mod tests {
    use super::number;

    /// Only whole decimal numbers count.
    #[test]
    fn numbers() {
        assert_eq!(number(b"12\0\0", 2), Some(12));
        assert_eq!(number(b"x\0\0\0", 1), None);
        assert_eq!(number(b"\0\0\0\0", 0), None);
    }
}
