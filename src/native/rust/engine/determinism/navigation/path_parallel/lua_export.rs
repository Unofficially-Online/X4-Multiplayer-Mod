//! The Lua methods gate.path_parallel, gate.path_keyed and gate.path_parallel_status (UI thread; C:
//! path_parallel/path_parallel_lua.h). gate.path_parallel also arms path_lean, path_stamp and path_pass.
use x4::Row;
use x4::float::{floor, to_u32_c, to_u64_c};
use x4::lua::Lua;

use super::c_api;
use super::site_patch::{arm, keyed_arm};
use super::status_write::write_status;
use super::types::{ALTS, MAX_HELPERS, ORDER_FORWARD, ORDER_REVERSE, ORDER_SIZE};
use crate::determinism::flight::spline_phase::ways_kept;
use crate::perf::pipe_path::update_marks::{self, What, Whose};

/// The status method's buffer (C's `char out[4096]`, twice that: `PERF_ENGINE` leaves out a section that does not fit,
/// and the counters of all stations together pass 4096).
const OUT: usize = 8192;
/// gate.path_keyed's largest number.
const KEYED_LIMIT: f64 = 100_000.0;
/// The largest step `from` may name.
const FROM_LIMIT: f64 = 1e9;

/// The orders' words (nil: the size order).
const ORDERS: [(&[u8], i32); 3] =
    [(b"size", ORDER_SIZE), (b"forward", ORDER_FORWARD), (b"reverse", ORDER_REVERSE)];

/// A whole number from 0 to `limit`.
fn whole(value: f64, limit: f64) -> bool {
    value.is_finite() && value >= 0.0 && value <= limit && floor(value) == value
}

/// A text argument as one of `words` (its value), nil as `none`, any other text as -1.
fn word(lua: &Lua, index: i32, none: i32, words: &[(&[u8], i32)]) -> i32 {
    match lua.text(index) {
        None => none,
        Some(text) => words.iter().find(|(w, _)| *w == text).map_or(-1, |&(_, value)| value),
    }
}

/// gate.path_parallel(H, order, lean, stamp, pass, from): native_gate_path_parallel; 1 armed. Stamp and pass
/// are a client's own choice: one that cannot be armed stays off, and the session plays.
pub fn path_parallel(lua: &mut Lua) -> i32 {
    let h = lua.number(1);
    let order = word(lua, 2, ORDER_SIZE, &ORDERS);
    let mode = word(lua, 3, 0, &[(b"lean", 1), (b"check", 2)]);
    let stamp = word(lua, 4, 0, &[(b"stamp", c_api::stamp_on()), (b"check", c_api::stamp_check())]);
    let mut ok =
        c_api::accept_ui() != 0 && whole(h, f64::from(MAX_HELPERS)) && order >= 0 && mode >= 0 && stamp >= 0;
    let own = word(lua, 5, 0, &[(b"own", 1), (b"check", 2)]);
    let from = lua.number(6);
    ok = ok && own >= 0 && whole(from, FROM_LIMIT) && arm(to_u32_c(h), order);
    if ok && stamp != 0 {
        c_api::stamp_arm(stamp);
    }
    if ok && own != 0 {
        c_api::pass_arm(own);
    }
    if ok {
        c_api::set_lean_mode(mode);
        c_api::set_pass_from(to_u64_c(from));
    }
    lua.push_flag(ok);
    1
}

/// gate.path_keyed(P, N, every, count, P1, ..): native_gate_path_keyed, native_gate_path_deal (N; 0: off) and
/// native_gate_path_keyed_test (every, count and the alternative turns); a missing argument reads 0.
pub fn path_keyed(lua: &mut Lua) -> i32 {
    let mut v = [0u32; 4 + ALTS];
    let mut ok = c_api::accept_ui() != 0;
    for (i, slot) in v.iter_mut().enumerate() {
        if !ok {
            break;
        }
        let d = lua.number(i as i32 + 1);
        if whole(d, KEYED_LIMIT) {
            *slot = to_u32_c(d);
        } else {
            ok = false;
        }
    }
    let alts = [v[4], v[5], v[6], v[7]];
    lua.push_flag(ok && keyed_arm(v[0], v[1], v[2], &alts, v[3]));
    1
}

/// Selector for `gate.path_parallel_status([kind])`.
#[derive(Clone, Copy, PartialEq, Eq)]
enum StatusKind {
    /// Default `PATH_PARALLEL` status row.
    Default,
    /// Core `BACKGROUND` status row (`perf/rows::write`).
    Background,
    /// Extended `PERF_ENGINE` status row (`perf/rows::write_perf_engine`).
    Perf,
    /// `PERF_REST`: the sectors' owners' counters `PERF_ENGINE` has no room for (`perf/rows::write_perf_rest`).
    Rest,
    /// `PERF_MODULES`: the other modules' in a game whose sectors have owners (`perf/rows::write_perf_modules`).
    Modules,
    /// `PERF_MORE`: the sectors' owners' newer counters (`perf/rows::write_perf_more`).
    More,
    /// `PERF_NEWER`: those since it is nearly full (`perf/rows::write_perf_newer`).
    Newer,
    /// `PERF_LAST`: the second half of them (`perf/rows::write_perf_last`).
    Last,
    /// `PERF_NEAR`: those of what is near a player (`perf/rows::write_perf_near`).
    Near,
    /// `PERF_HANDS`: those of what players do and learn (`perf/rows::write_perf_hands`).
    Hands,
    /// `PERF_UNLIKE`: those of what is otherwise on another PC (`perf/rows::write_perf_unlike`).
    Unlike,
    /// `PERF_LATEST`: newer ones of any kind (`perf/rows::write_perf_latest`).
    Latest,
    /// `PERF_NEWEST`: newer still (`perf/rows::write_perf_newest`).
    Newest,
    /// `PERF_YOUNG`: those since (`perf/rows::write_perf_young`).
    Young,
    /// `PERF_FRESH`: and those since (`perf/rows::write_perf_fresh`).
    Fresh,
    /// `PERF_SINCE`: newer ones, and the guns' (`perf/rows::write_perf_since`).
    Since,
    /// `PERF_NOW`: and those since (`perf/rows::write_perf_now`).
    Now,
    /// `PERF_NEXT`: the newest of them (`perf/rows::write_perf_next`).
    Next,
    /// `PLAYERS_LOOK`: what this PC has of each player (`perf/sector_owner/judge`).
    Players,
    /// `SECTOR_OWNERS`: which PC works out which sector, when that is news (`perf/sector_owner/judge`).
    Owners,
    /// `SECTOR_OWNER_PEOPLE`: everybody in a sector that opened, for a full log (`perf/sector_owner/people_list`).
    People,
    /// Dedicated 200-tick `STEP_BREAKDOWN` row (`perf/step_breakdown::status_fields`).
    Step,
    /// The lock on a player's two lists, `PLAYER_LISTS` (`perf/pose_guard::status`).
    Lists,
}

/// The marks of a ship (see `path_parallel_status`).
fn marks(lua: &mut Lua, what: What) -> i32 {
    let whose = lua.text(2).and_then(Whose::of);
    let [from, to, behind] = [3, 4, 5].map(|at| lua.number(at));
    let behind = if whole(behind, 4e9) { to_u32_c(behind) } else { 0 };
    let whose = whose.filter(|_| c_api::accept_ui() != 0 && whole(from, 4e9) && whole(to, 4e9));
    let mut out = [0u8; OUT];
    lua.push_status_row(c"path_parallel_status", &mut out, |row| {
        if let Some(whose) = &whose {
            update_marks::lines(row, what, whose, to_u32_c(from), to_u32_c(to), behind);
        }
        row.end()
    });
    1
}

/// What `lines` has of all ships from one step to another (see `path_parallel_status`).
fn routes(lua: &mut Lua, lines: impl Fn(&mut Row<'_>, u64, u64, u64)) -> i32 {
    let [from, to, behind] = [2, 3, 4].map(|at| lua.number(at));
    let may = c_api::accept_ui() != 0 && whole(from, 4e9) && whole(to, 4e9);
    let behind = if whole(behind, 4e9) { behind as u64 } else { 0 };
    let mut out = [0u8; OUT];
    lua.push_status_row(c"path_parallel_status", &mut out, |row| {
        if may {
            lines(row, from as u64, to as u64, behind);
        }
        row.end()
    });
    1
}

/// gate.path_parallel_status(): the PATH_PARALLEL row, or nil.
/// - `'background'`: core background stage, picture, window, bank_writer, and `sb_*` row (`perf/rows::write`)
/// - `'perf'`: dedicated `PERF_ENGINE` row (`ui_thread`, `pres_hooks`, `own_ui`, `perf_engine`, `m2b_*`, `m3b_*`, `oos_*`, `brm_*`)
/// - `'modules'`: `PERF_MODULES`, the same modules in a game whose sectors have owners, whose counters fill `PERF_ENGINE`; else nil
/// - `'rest'`: `PERF_REST`, those of the owners' counters it has no room for; else nil
/// - `'more'`, `'newer'`, `'last'`, `'near'`, `'hands'`, `'unlike'`, `'latest'`, `'newest'`, `'young'`, `'fresh'`, `'since'`,
///   `'now'`, `'next'`: `PERF_MORE`, `PERF_NEWER`, `PERF_LAST`, `PERF_NEAR`, `PERF_HANDS`, `PERF_UNLIKE`, `PERF_LATEST`, `PERF_NEWEST`,
///   `PERF_YOUNG`, `PERF_FRESH`, `PERF_SINCE`, `PERF_NOW` and `PERF_NEXT`, the owners' newer counters in such a game; else nil
/// - `'players'`: `PLAYERS_LOOK`, what this PC has of each player in such a game; else nil
/// - `'owners'`: `SECTOR_OWNERS`, which PC works out which sector in such a game, when that is news; else empty
/// - `'map'`: how the sectors are split, for a page of the menu; else empty
/// - `'marks'`: the lines of one ship's updates (`marks`)
/// - `'step'`: dedicated `STEP_BREAKDOWN` row (`tick=... total_us=... bcache_us=... path_us=... move_us=... render_us=... ui_us=... wait_us=... other_us=...`)
pub fn path_parallel_status(lua: &mut Lua) -> i32 {
    // gate.path_parallel_status('phase', 0 | 4) (test only, the probe's phase plan): true when applied.
    if lua.text(1) == Some(b"phase".as_slice()) {
        let mode = lua.number(2);
        let ok = c_api::accept_ui() != 0 && whole(mode, 4.0) && crate::perf::background::plan(to_u32_c(mode));
        lua.push_flag(ok);
        return 1;
    }
    // gate.path_parallel_status('rows') (the probe, X4MP_V3_CUTS part 4): 1 when this step's status rows are made behind it.
    if lua.text(1) == Some(b"rows".as_slice()) {
        lua.push_flag(c_api::accept_ui() != 0 && crate::perf::v3_cuts::rows_later());
        return 1;
    }
    if lua.text(1) == Some(b"v3_probe".as_slice()) {
        return crate::perf::v3_probe::lua_looks(lua);
    }
    // gate.path_parallel_status('marks', KEY, FROM, TO[, BEHIND]): what the full updates of the ship KEY (hex; '0': of
    // every ship; 'far': of every far one) began with and left in the steps FROM to TO, a line each (`perf/pipe_path/update_marks`), or nil; with
    // BEHIND, the number a line ended with (at=), those behind that line.
    if lua.text(1) == Some(b"marks".as_slice()) {
        return marks(lua, What::Marks);
    }
    // gate.path_parallel_status('whole', KEYS, FROM, TO[, BEHIND]): the same, and behind each mark what that update asked the world
    // for (`perf/pipe_path/update_asks`).
    if lua.text(1) == Some(b"whole".as_slice()) {
        return marks(lua, What::Whole);
    }
    // gate.path_parallel_status('shorts', FROM, TO[, BEHIND]): the marks of all ships in these steps, in short.
    if lua.text(1) == Some(b"shorts".as_slice()) {
        return routes(lua, |row, from, to, behind| {
            update_marks::shorts(row, from as u32, to as u32, behind as u32)
        });
    }
    // gate.path_parallel_status('routes', FROM, TO[, BEHIND]): the ways of these steps that every PC worked out by itself, some
    // lines each (`determinism/flight/spline_phase/ways_kept`), or nil; BEHIND as for the marks.
    if lua.text(1) == Some(b"routes".as_slice()) {
        return routes(lua, ways_kept::lines);
    }
    // gate.path_parallel_status('map'[, FIRST]): how the sectors are split between the PCs, for a page of the menu, a part of them
    // from the FIRST on (`perf/sector_owner/judge`, `map`); empty where sectors have no owners. It only reads.
    if lua.text(1) == Some(b"map".as_slice()) {
        let first = lua.number(2);
        let first = if whole(first, 4e9) { first as usize } else { 0 };
        let mut out = [0u8; OUT];
        lua.push_status_row(c"path_parallel_status", &mut out, |row| {
            if c_api::accept_ui() != 0 {
                crate::perf::sector_owner::judge::map(row, first);
            }
            row.end()
        });
        return 1;
    }
    // gate.path_parallel_status('marks_hold'): no new marks for the rest of the session; the step they ended at, or nil.
    if lua.text(1) == Some(b"marks_hold".as_slice()) {
        let held = (c_api::accept_ui() != 0).then(update_marks::hold).flatten();
        match held {
            Some(step) => lua.push_number(step as f64),
            None => lua.push_nil(),
        }
        return 1;
    }
    let kind = match lua.text(1) {
        Some(b"background") => StatusKind::Background,
        Some(b"perf") => StatusKind::Perf,
        Some(b"rest") => StatusKind::Rest,
        Some(b"modules") => StatusKind::Modules,
        Some(b"more") => StatusKind::More,
        Some(b"newer") => StatusKind::Newer,
        Some(b"last") => StatusKind::Last,
        Some(b"near") => StatusKind::Near,
        Some(b"hands") => StatusKind::Hands,
        Some(b"unlike") => StatusKind::Unlike,
        Some(b"latest") => StatusKind::Latest,
        Some(b"newest") => StatusKind::Newest,
        Some(b"young") => StatusKind::Young,
        Some(b"fresh") => StatusKind::Fresh,
        Some(b"since") => StatusKind::Since,
        Some(b"now") => StatusKind::Now,
        Some(b"next") => StatusKind::Next,
        Some(b"players") => StatusKind::Players,
        Some(b"owners") => StatusKind::Owners,
        Some(b"people") => StatusKind::People,
        Some(b"step") => StatusKind::Step,
        Some(b"lists") => StatusKind::Lists,
        _ => StatusKind::Default,
    };
    let mut out = [0u8; OUT];
    lua.push_status_row(c"path_parallel_status", &mut out, |row| {
        if c_api::accept_ui() != 0 {
            match kind {
                StatusKind::Background => crate::perf::rows::write(row),
                StatusKind::Perf => crate::perf::rows::write_perf_engine(row),
                StatusKind::Rest => crate::perf::rows::write_perf_rest(row),
                StatusKind::Modules => crate::perf::rows::write_perf_modules(row),
                StatusKind::More => crate::perf::rows::write_perf_more(row),
                StatusKind::Newer => crate::perf::rows::write_perf_newer(row),
                StatusKind::Last => crate::perf::rows::write_perf_last(row),
                StatusKind::Near => crate::perf::rows::write_perf_near(row),
                StatusKind::Hands => crate::perf::rows::write_perf_hands(row),
                StatusKind::Unlike => crate::perf::rows::write_perf_unlike(row),
                StatusKind::Latest => crate::perf::rows::write_perf_latest(row),
                StatusKind::Newest => crate::perf::rows::write_perf_newest(row),
                StatusKind::Young => crate::perf::rows::write_perf_young(row),
                StatusKind::Fresh => crate::perf::rows::write_perf_fresh(row),
                StatusKind::Since => crate::perf::rows::write_perf_since(row),
                StatusKind::Now => crate::perf::rows::write_perf_now(row),
                StatusKind::Next => crate::perf::rows::write_perf_next(row),
                StatusKind::Players => crate::perf::sector_owner::judge::write(row),
                StatusKind::Owners => crate::perf::sector_owner::judge::owners(row),
                StatusKind::People => crate::perf::sector_owner::people_list::next(row),
                StatusKind::Step => crate::perf::step_breakdown::status_fields(row),
                StatusKind::Lists => crate::perf::pose_guard::status(row),
                StatusKind::Default => write_status(row),
            }
            row.end()
        } else {
            0
        }
    });
    1
}
