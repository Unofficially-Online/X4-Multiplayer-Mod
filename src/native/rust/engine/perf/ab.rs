//! A speed change compared with itself in one game: `X4MP_AB=<1..9>` runs the changes that ask `on()` for n
//! `STEP_BREAKDOWN` windows off, then n windows on, and so on; unset (the default) they are always on.
//! The same PC, save and players in both halves: what two builds' reports cannot give. Only for a change that is no
//! part of the simulation (each client may be in either half) and that can go off between two steps.
//! `X4MP_AB=<1..9>s` staggers the clients: the even slots are on while the odd ones are off, so that the clients never
//! run the same way. That is the test of "no part of the simulation": a desync there is the change's.
//! `X4MP_AB=t<steps>` (`t23`, also with an 's') makes a half that many steps long: short halves are the sharper
//! comparison (eight stations to 0.3 ms in one game of 6,000 steps), read from the per-step rows by the step's number;
//! a prime length keeps the halves out of phase with work done every so many steps. `STEP_BREAKDOWN` then has no ab=.
//! `X4MP_AB_OF=<names>` (comma separated, `Change::NAMES`) compares those changes only, the others stay on; unset
//! compares `BY_DEFAULT`. Groups between slashes take turns: `pipe_path/pipe_hud,pipe_copy` has the first group off in
//! the first off half, the second in the second, and so on: one game times every station against the same "all on".
use core::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};

use super::step_breakdown::EMIT_EVERY;
use super::switches;
use crate::determinism::attention::view_points::c_api::local_slot;

/// The switch not read yet.
const UNREAD: u32 = u32::MAX;
/// Beside the steps: the even slots have their halves the other way round.
const STAGGERED: u32 = 0x1_0000;
/// The steps of one half (and `STAGGERED`), 0 no comparison.
static STEPS: AtomicU32 = AtomicU32::new(UNREAD);

/// The changes that can go off between two steps. The value is its bit in `COMPARED` and `OFF`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u64)]
pub(crate) enum Change {
    /// The parentless components' short path (`perf::orphans`).
    Orphans = 1,
    /// The UI cap and the UI helper thread.
    Ui = 2,
    /// `X4MP_SIM_BYPASS`: moves of weapons, bullets and positionals that change nothing (`m2_bypasses`).
    Move = 4,
    /// `X4MP_SEARCH_BYPASS`: zone and licence questions answered from the step's cache (`m3_bypasses`).
    Search = 8,
    /// `X4MP_SCRIPT_BYPASS`: turret modes and script comparisons (`m3_bypasses`).
    Script = 16,
    /// `X4MP_TRADE_SEARCH`: stations without the wares left out of a trader's search (`perf::trade_search`).
    TradeSearch = 1 << 39,
    /// `X4MP_PIPE_PATH`: the step does not wait for the path pass.
    PipePath = 32,
    /// `X4MP_PIPE_FAR`: far agents' paths every third step.
    PipeFar = 64,
    /// `X4MP_PIPE_COPY`: the frozen copy the presentation reads.
    PipeCopy = 128,
    /// `X4MP_PIPE_HUD`: X4's UI on a helper.
    PipeHud = 256,
    /// `X4MP_V4_MENU`: the still parts of an open menu left out (`perf::v4_menu`).
    V4Menu = 1 << 28,
    /// `X4MP_PIPE_CHECKS`: our own checks off the frame thread.
    PipeChecks = 512,
    /// `X4MP_PIPE_EVENTS`: per-thread event queues.
    PipeEvents = 1024,
    /// `X4MP_FIGHT_MOVE`: ship movement on workers.
    FightMove = 2048,
    /// `X4MP_FIGHT_MOVE_STATIONS`: the stations of the walk on workers too (`perf::fight_move::stations`).
    FightStations = 1 << 31,
    /// `X4MP_FIGHT_GUNS`: weapons and bullets on workers.
    FightGuns = 4096,
    /// Bits 8, 16 and 32 of `X4MP_FIGHT_GUNS`: its off half runs the guns as with 6.
    GunsMore = 1 << 29,
    /// Bits 64 and 128 of `X4MP_FIGHT_GUNS`: the look at guns at rest.
    GunsRest = 1 << 30,
    /// `X4MP_PIPE_VIEW`: a zone's children written into the view cache by the bank writer's jobs.
    PipeView = 8192,
    /// `X4MP_PIPE_SOUND`: X4's sound update behind the UI move on its helper (or left out, `pipe_line::out`).
    PipeSound = 16384,
    /// `X4MP_PIPE_ANIM`: X4's character animation on a helper (or left out, `pipe_line::out`).
    PipeAnim = 32768,
    /// `X4MP_PIPE_FAR_THIRD`: far batches in every third step's path pass only (a part of the simulation: solo only).
    PipeFarThird = 65536,
    /// `X4MP_OWN_TRIM`: the small cuts in our own code (`perf::own_trim`).
    OwnTrim = 131072,
    /// `X4MP_PIPE_WALK`: the picture's walk over a scene's objects on several threads.
    PipeWalk = 262_144,
    /// `X4MP_V3_SCRIPTS`: X4's AI scripts beside the path pass (value 3: a part of the simulation, solo only).
    V3Scripts = 1_048_576,
    /// `X4MP_V4_RADAR`: the AI scripts beside the radar's pass too (`perf::v3_scripts::radar`).
    V4Radar = 1 << 27,
    /// `X4MP_V3_FACTION_PICTURE`: the picture of a player with an own company on the helper.
    V3FactionPicture = 1 << 26,
    /// `X4MP_V3_REGISTER`: a far ship is touched only when it is due (`perf::v3_register`).
    V3Register = 524_288,
    /// `X4MP_V3_CUTS`: what our own code does for nothing (`perf::v3_cuts`; its part 1 stays as it is).
    V3Cuts = 0x100_0000,
    /// `X4MP_V3_PROBE`: two calls of the probe made cheaper (`perf::v3_probe`).
    V3Probe = 1 << 21,
    /// `X4MP_NAMES_KEPT`: a material found by its name once is not searched for again (`perf::names_kept`).
    NamesKept = 1 << 44,
    /// `X4MP_JOB_WAKE`: one wake for one job (`perf::job_wake`).
    JobWake = 1 << 25,
    /// `X4MP_V3_EVENTS`: script questions about radar contacts answered from a look over them (`perf::v3_events`).
    V3Events = 1 << 23,
    /// `X4MP_HELPER_POOL`: all live-toggleable helper-pool bits (`1 | 2 | 8 | 32`).
    HelperPool = 1 << 32,
    /// `X4MP_HELPER_POOL` bit 1: affinity-aware budget and dynamic `IN_FLIGHT` borrow caps.
    HelperBudget = 1 << 33,
    /// `X4MP_HELPER_POOL` bit 2: spin limits (`0` on `<= 8` logical CPUs, `<= 256` on `>= 9`).
    HelperSpins = 1 << 34,
    /// `X4MP_HELPER_POOL` bit 8: main thread takes unclaimed work inline.
    HelperTake = 1 << 35,
    /// `X4MP_PATH_EARLY`: the next step's path pass beside this step's menus (a part of the simulation: solo only).
    PathEarly = 1 << 36,
    /// `X4MP_PART_LISTS`: X4's walk over the parts goes along lists of those that work (`perf::part_lists`).
    PartLists = 1 << 38,
    /// `X4MP_TRAFFIC_EARLY`: X4's traffic pass beside this step's menus (a part of the simulation: solo only).
    TrafficEarly = 1 << 37,
    /// `X4MP_BATTLE_AVOID`: pass-wide 3D spatial grid battle collision avoidance double.
    BattleAvoid = 1 << 41,
    /// `X4MP_PARTICLES_EARLY`: X4's particle step in the wait for the paths (`perf::particles_early`).
    ParticlesEarly = 1 << 40,
    /// `X4MP_SHAPE_DUE`: a body's shape is looked at when its time has come (`perf::shape_due`).
    ShapeDue = 1 << 42,
    /// `X4MP_SAFE_POS`: one list a step and zone for the safe places scripts ask for (`perf::safe_place`; a part of the
    /// simulation: never staggered).
    SafePlace = 1 << 43,
    /// `X4MP_PATH_TIDY`: the ends of a path search taken out of X4's map directly (`perf::path_tidy`).
    PathTidy = 1 << 45,
    /// `X4MP_UI_RENDER_FAST`: Anark UI render fast paths (`perf::ui_render_fast`).
    UiRenderFast = 1 << 46,
    /// `X4MP_CAM_CULL`: cached per-parent camera visibility lists (`perf::cam_cull`).
    CamCull = 1 << 47,
    /// `X4MP_HEAP_SEARCH`: X4's walks over its free graphics memory, four places at a time (`perf::heap_search`).
    HeapSearch = 1 << 48,
    /// `X4MP_SECTOR_LESS`: the owners' own work with shorter ways to the same answers (`perf::sector_owner::less`).
    SectorLess = 1 << 49,
    /// `X4MP_SECTOR_FAR_TURNS`: far ships of another PC's sectors have one of so many of their turns in the pathing pass
    /// (`perf::sector_owner::paused`).
    SectorFar = 1 << 50,
    /// Bit 64 of `X4MP_FIGHT_GUNS` on the helpers of an owned sector's batch: turrets at rest are not listed for the frame
    /// thread (`perf::fight_guns::guns`).
    GunsEarly = 1 << 51,
    /// `X4MP_PATH_SLEEP`: who waits long in a pathing pass sleeps (`path_parallel/sleep.rs`).
    PathSleep = 1 << 22,
    /// `X4MP_PARTICLES_BESIDE`: X4's particle step on a helper (`perf::particles_beside`).
    ParticlesBeside = 1 << 52,
    /// `X4MP_SCRIPT_CUTS`: what our own code does around every script, but the guns' part (`perf::script_cuts`).
    ScriptCuts = 1 << 53,
    /// The guns' part of `X4MP_SCRIPT_CUTS`.
    GunsEmpty = 1 << 54,
    /// `X4MP_V3_CARRY`: a ship's time carried on in the steps in which one came or went (`perf::v3_register::carry`).
    V3Carry = 1 << 55,
    /// `X4MP_REGIONS_DUE`: regions of space only when something is due for them (`perf::regions_due`).
    RegionsDue = 1 << 56,
    /// `X4MP_ROUTES_BESIDE`: routes worked out beside the menus or waited for there (`spline_phase::beside`).
    RoutesBeside = 1 << 57,
    /// `X4MP_SECTOR_WAIT`: a still sector read while the frame waits (`perf::sector_owner::in_wait`).
    SectorWait = 1 << 58,
    /// `X4MP_QUICK_PLACE`: a safe place nothing reaches is found without X4's list (`perf::safe_place::quick`).
    QuickPlace = 1 << 59,
    /// `X4MP_PLACES_KEPT`: a place worked out once in a pass is given again (`path_transforms::places_kept`).
    PlacesKept = 1 << 60,
}

impl Change {
    /// The names of `X4MP_AB_OF`.
    const NAMES: &'static [(&'static [u8], Change)] = &[
        (b"orphans", Change::Orphans),
        (b"ui", Change::Ui),
        (b"move", Change::Move),
        (b"search", Change::Search),
        (b"script", Change::Script),
        (b"trade_search", Change::TradeSearch),
        (b"pipe_path", Change::PipePath),
        (b"pipe_far", Change::PipeFar),
        (b"pipe_copy", Change::PipeCopy),
        (b"pipe_hud", Change::PipeHud),
        (b"v4_menu", Change::V4Menu),
        (b"pipe_checks", Change::PipeChecks),
        (b"pipe_events", Change::PipeEvents),
        (b"fight_move", Change::FightMove),
        (b"fight_stations", Change::FightStations),
        (b"fight_guns", Change::FightGuns),
        (b"guns_more", Change::GunsMore),
        (b"guns_rest", Change::GunsRest),
        (b"pipe_view", Change::PipeView),
        (b"pipe_sound", Change::PipeSound),
        (b"pipe_anim", Change::PipeAnim),
        (b"pipe_far_third", Change::PipeFarThird),
        (b"own_trim", Change::OwnTrim),
        (b"pipe_walk", Change::PipeWalk),
        (b"v3_scripts", Change::V3Scripts),
        (b"v4_radar", Change::V4Radar),
        (b"v3_faction_picture", Change::V3FactionPicture),
        (b"v3_register", Change::V3Register),
        (b"v3_cuts", Change::V3Cuts),
        (b"v3_probe", Change::V3Probe),
        (b"names_kept", Change::NamesKept),
        (b"job_wake", Change::JobWake),
        (b"v3_events", Change::V3Events),
        (b"safe_pos", Change::SafePlace),
        (b"path_tidy", Change::PathTidy),
        (b"helper_pool", Change::HelperPool),
        (b"helper_budget", Change::HelperBudget),
        (b"helper_spins", Change::HelperSpins),
        (b"helper_take", Change::HelperTake),
        (b"path_early", Change::PathEarly),
        (b"part_lists", Change::PartLists),
        (b"traffic_early", Change::TrafficEarly),
        (b"routes_beside", Change::RoutesBeside),
        (b"sector_wait", Change::SectorWait),
        (b"battle_avoid", Change::BattleAvoid),
        (b"particles_early", Change::ParticlesEarly),
        (b"shape_due", Change::ShapeDue),
        (b"ui_render_fast", Change::UiRenderFast),
        (b"cam_cull", Change::CamCull),
        (b"heap_search", Change::HeapSearch),
        (b"sector_less", Change::SectorLess),
        (b"sector_far", Change::SectorFar),
        (b"guns_early", Change::GunsEarly),
        (b"path_sleep", Change::PathSleep),
        (b"particles_beside", Change::ParticlesBeside),
        (b"script_cuts", Change::ScriptCuts),
        (b"guns_empty", Change::GunsEmpty),
        (b"v3_carry", Change::V3Carry),
        (b"regions_due", Change::RegionsDue),
        (b"quick_place", Change::QuickPlace),
        (b"places_kept", Change::PlacesKept),
    ];
}

/// Compared when `X4MP_AB_OF` is unset.
const BY_DEFAULT: u64 = Change::Orphans as u64 | Change::Ui as u64;
/// The changes that are off in this step (`step_begin`).
static OFF: AtomicU64 = AtomicU64::new(0);

/// The changes `text` names (an unknown name is none).
fn named(text: &[u8]) -> u64 {
    let one =
        |word: &[u8]| Change::NAMES.iter().find(|(name, _)| *name == word).map_or(0, |(_, c)| *c as u64);
    text.split(|c| *c == b',').map(one).fold(0, |all, bit| all | bit)
}

/// The group of `text` (between slashes) whose turn it is in off half number `turn`.
fn group(text: &[u8], turn: u64) -> u64 {
    let groups = text.split(|c| *c == b'/').count() as u64;
    text.split(|c| *c == b'/').nth((turn % groups) as usize).map_or(0, named)
}

/// The changes under comparison in off half number `turn`, from the environment.
fn compared(turn: u64) -> u64 {
    let mut text = [0; 192];
    let length = switches::setting(c"X4MP_AB_OF", &mut text) as usize;
    if length == 0 { BY_DEFAULT } else { group(text.get(..length).unwrap_or(&[]), turn) }
}

/// The number of step `tick`'s off half: the pairs of halves before it.
fn turn_of(tick: u64) -> u64 {
    tick / (2 * u64::from((steps() & !STAGGERED).max(1)))
}

/// Step `tick` begins (frame thread): every change keeps its half for the whole step.
pub(crate) fn step_begin(tick: u64) {
    let Some(on) = half_of(tick) else { return };
    let mask = if on { 0 } else { compared(turn_of(tick)) };
    if OFF.load(Relaxed) != mask {
        OFF.store(mask, Relaxed);
    }
}

/// `change` runs in this step (always, without a comparison).
#[inline]
pub(crate) fn on(change: Change) -> bool {
    OFF.load(Relaxed) & change as u64 == 0
}

/// The steps of one half: '1'..='9' windows, or 't' and one to three digits of steps; then an optional 's' (staggered).
/// Anything else is no comparison.
fn parse(text: &[u8]) -> u32 {
    let (text, staggered) = match text {
        [rest @ .., b's'] => (rest, STAGGERED),
        _ => (text, 0),
    };
    let steps = match text {
        [n @ b'1'..=b'9'] => u32::from(n - b'0') * EMIT_EVERY as u32,
        [b't', digits @ ..] if (1..=3).contains(&digits.len()) && digits.iter().all(u8::is_ascii_digit) => {
            digits.iter().fold(0, |n, c| n * 10 + u32::from(c - b'0'))
        }
        _ => 0,
    };
    if steps == 0 { 0 } else { steps | staggered }
}

/// The steps of one half (and `STAGGERED`), from the environment on first use; 0 no comparison.
fn steps() -> u32 {
    let value = STEPS.load(Relaxed);
    if value != UNREAD {
        return value;
    }
    let mut text = [0; 6];
    let length = switches::setting(c"X4MP_AB", &mut text);
    let read = parse(text.get(..length as usize).unwrap_or(&[]));
    STEPS.store(read, Relaxed);
    read
}

/// The half of step `tick` with `n` steps a half: None no comparison, else true for "on". The first half is off.
fn half(n: u32, tick: u64) -> Option<bool> {
    (n != 0).then(|| (tick / u64::from(n)) % 2 == 1)
}

/// The half of step `tick`, None without a comparison.
fn half_of(tick: u64) -> Option<bool> {
    let value = steps();
    let other_way = value & STAGGERED != 0 && local_slot().is_multiple_of(2);
    half(value & !STAGGERED, tick).map(|on| on != other_way)
}

/// The half of the `STEP_BREAKDOWN` window with step `tick` in it; None when a window holds both halves.
pub(crate) fn window_half(tick: u64) -> Option<bool> {
    let n = u64::from(steps() & !STAGGERED);
    if n.is_multiple_of(EMIT_EVERY) { half_of(tick) } else { None }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The names pick the changes; an unknown one is none.
    #[test]
    fn the_names_pick_the_changes() {
        assert_eq!(named(b"move"), Change::Move as u64);
        assert_eq!(named(b"search,script"), Change::Search as u64 | Change::Script as u64);
        assert_eq!(
            (named(b""), named(b"nothing"), named(b"orphans,nothing")),
            (0, 0, Change::Orphans as u64)
        );
        assert!(on(Change::Move) && on(Change::Orphans)); // no comparison: on
    }

    /// Every name has a bit of its own.
    #[test]
    fn no_bit_twice() {
        let bits = Change::NAMES.iter().map(|(_, change)| *change as u64);
        assert!(bits.clone().all(u64::is_power_of_two));
        assert_eq!(bits.fold(0, |all, bit| all | bit).count_ones() as usize, Change::NAMES.len());
    }

    /// Groups take turns, a list without a slash is one group.
    #[test]
    fn the_groups_take_turns() {
        let text = b"pipe_path/pipe_hud,pipe_copy/fight_move";
        let turns = [0, 1, 2, 3].map(|turn| group(text, turn));
        let second = Change::PipeHud as u64 | Change::PipeCopy as u64;
        assert_eq!(
            turns,
            [Change::PipePath as u64, second, Change::FightMove as u64, Change::PipePath as u64]
        );
        assert_eq!((group(b"move,search", 0), group(b"move,search", 7)), (12, 12));
    }

    /// Unset or malformed: no comparison, the change always on.
    #[test]
    fn only_one_digit_compares() {
        assert_eq!((parse(b""), parse(b"0"), parse(b"x"), parse(b"33"), parse(b"s")), (0, 0, 0, 0, 0));
        assert_eq!((parse(b"1"), parse(b"9")), (200, 1800));
        assert_eq!((parse(b"2s"), parse(b"0s"), parse(b"2x")), (400 | STAGGERED, 0, 0));
        assert_eq!((parse(b"t23"), parse(b"t9s"), parse(b"t"), parse(b"t0")), (23, 9 | STAGGERED, 0, 0));
        assert_eq!(half(0, 12_345), None);
    }

    /// A half of whole windows follows the `STEP_BREAKDOWN` rows, a short one its own length.
    #[test]
    fn halves_follow_the_steps() {
        assert_eq!((half(200, 199), half(200, 200), half(200, 399)), (Some(false), Some(true), Some(true)));
        assert_eq!(
            (half(600, 599), half(600, 1199), half(600, 1200)),
            (Some(false), Some(true), Some(false))
        );
        assert_eq!((half(23, 22), half(23, 23), half(23, 46)), (Some(false), Some(true), Some(false)));
    }
}
