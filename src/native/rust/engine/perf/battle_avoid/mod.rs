//! Battle collision avoidance cheaper double (`X4MP_BATTLE_AVOID=0|1|2`, default `0` off).
//!
//! Replaces O(N^2) per-ship `AvoidanceCacheRefresh` (`0xeaf660`) calls in high-attention battles with one
//! pass-wide deterministic 3D spatial hash grid built single-threaded before `PHASE_GROUPS`, keeping only
//! the top `K = 12` closest-approach threats (ships + ALL non-ship obstacles of every size from `0.0001 m`
//! up: asteroids, wrecks, laser towers, satellites, containers, stations, and station parts).
//!
//! Safety & determinism guarantees:
//! - Multi-probe per-sector coverage (`<= 8` probes/sector by lowest `(class, portable_key)` among uncovered
//!   ships): a ship uses the grid ONLY if `dist(ship, probe) + r_query <= probe.radar_range`; uncovered ships
//!   fall back to exact X4 `0xeaf660`.
//! - Host/dock exclusion (`0x3d8bf0` parity): every contact carries its ancestor chain below `ctx_id`, so a
//!   carrier or ship skips everything part of or docked at it.
//! - Zero mutation on probe ships: `on_pass_begin` calls X4 `0xeaf660` with our own reusable scratch vector,
//!   time, and transform, so `mode == 2` (compare) is 100% pure read-only observation.
//! - Zero silent drops: if unique contacts exceed `4096` or big obstacles exceed `256`, the drop is counted
//!   and the entire step falls back cleanly to exact X4 `0xeaf660`.
//!
//! Modes (`SIMULATION` switch in `hostswitches.py`, host-propagated):
//! - `0` (default): off — unmodified X4.
//! - `1`: active cheaper double for eligible covered NPC battle ships (players, autopilot, docking,
//!   formations, missiles, mass traffic, low-attention, and uncovered ships stay on exact X4 `0xeaf660`).
//! - `2`: compare/observe — runs exact X4 `0xeaf660`, runs the spatial-grid query beside it, logs contact
//!   class counts, nearest-12 miss rate, and >5 deg avoidance-angle divergence while keeping X4's output.
mod grid;
mod math;
mod sites;

use core::sync::atomic::{
    AtomicBool, AtomicU32, AtomicU64,
    Ordering::{Acquire, Relaxed, Release},
};

use x4::data::{
    component, dock_movement_controller, missile, navigation_agent, pathing_manager, player_controller,
    spline_flight_control_model, steering_flight_control_model,
};
use x4::{Address, Cell, Row, image, os};

use crate::determinism::navigation::path_parallel::{Task, classes_table, ids_table, tasks_table};
use crate::perf::sector_owner::around;
use crate::perf::{ab, switches};

use grid::{
    BIG_RADIUS_M, GridEntry, MAX_PROBES, MAX_PROBES_PER_SECTOR, MAX_SECTORS, PassGrid, ProbeCover, PushResult,
};
pub(crate) use math::AvoidanceContact;
use math::{
    COS_5_DEG, TOP_K, Transform, covered_by_probe, cpa_clearance, dot3, geometric_key, local_to_world,
    net_avoidance_dir, query_radius,
};

/// Unread switch sentinel.
const UNREAD: u32 = u32::MAX;
/// High-attention threshold (`component::ATTENTION >= 5`).
const HIGH_ATTENTION: i32 = 5;
/// `NavigationAgent` offset of `PathingState` bank stride (`0x1a0` B).
const STATE_BANK_STRIDE: usize = 0x1a0;
/// `NavigationAgent` offset of avoidance context runtime ID (`+0xf48`).
const AGENT_AVOID_CTX: usize = 0xf48;
/// `NavigationAgent` offset of primary context runtime ID (`+0xef8`).
const AGENT_CTX: usize = 0xef8;
/// `NavigationAgent` offset of led formation pointer (`+0xf18`).
const AGENT_LED_GROUP: usize = 0xf18;
/// `NavigationAgent` offset of mass-traffic flag (`+0xf5e`).
const AGENT_MASS_TRAFFIC: usize = 0xf5e;
/// `NavigationAgent` offset of docked-in reference ID (`+0xf60`).
const AGENT_DOCKED_IN: usize = 0xf60;
/// `NavigationAgent` offset of `entity_is_player` (`+0xf79`).
const AGENT_IS_PLAYER: usize = 0xf79;
/// `Component` offset of `MovementController*` (`Positional +0x200`).
const POSITIONAL_CONTROLLER: usize = 0x200;
/// Maximum agent metadata entries cached per pass for `(runtime_id -> (portable_key, size_tier, ...))`.
const MAX_META: usize = 2048;

/// Cached `X4MP_BATTLE_AVOID` mode (`0` off, `1` active, `2` compare/observe).
static MODE: AtomicU32 = AtomicU32::new(UNREAD);
/// True while `GRID` holds a finalized pass-wide snapshot valid for `PHASE_GROUPS` workers.
static GRID_READY: AtomicBool = AtomicBool::new(false);
/// Pass time (`f64` bits) published for `PHASE_GROUPS` workers to stamp `*obstacles_time`.
static PASS_TIME_BITS: AtomicU64 = AtomicU64::new(0);
/// Pass-wide immutable 3D spatial grid.
static GRID: PassGrid = PassGrid::new();

/// Compact per-pass metadata for high-attention ships in `tasks_table`.
#[derive(Clone, Copy)]
struct AgentMeta {
    /// Component runtime ID (`Component +0x08`).
    runtime_id: u64,
    /// Sector/context runtime ID (`avoid_ctx_of(agent)`).
    ctx_id: u64,
    /// Deterministic portable key from `path_parallel::ids_table()`.
    portable_key: u64,
    /// Ship position in `ctx_id` space (for missing-ship coverage diagnostics).
    pos: [f32; 4],
    /// Ship query radius in meters.
    r_query: f32,
    /// Ship size tier (`[ShipMacro + 0x1428]`).
    size_tier: i32,
}

impl AgentMeta {
    /// Empty const record.
    const EMPTY: Self =
        Self { runtime_id: 0, ctx_id: 0, portable_key: 0, pos: [0.0; 4], r_query: 0.0, size_tier: 0 };
}

/// Candidate probe ship collected during `on_pass_begin` (stored in `.bss`, never on stack).
#[derive(Clone, Copy)]
struct ProbeCandidate {
    /// Context runtime ID.
    ctx_id: u64,
    /// Identity class from `classes_table()`.
    klass: u32,
    /// Portable key from `ids_table()`.
    key: u64,
    /// `SteeringFlightControlModel*`.
    model: Address,
    /// `NavigationAgent*`.
    agent: Address,
    /// `Component*` of the ship.
    ship: Address,
    /// Ship runtime ID.
    ship_id: u64,
    /// Ship bounding radius from X4 `[vtable+0x1490] -> +0x20`.
    radius: f32,
    /// Ship search radius (`query_radius`).
    r_query: f32,
    /// Ship effective Gravidar radar range (`range * factor`).
    radar_range: f32,
    /// Ship size tier (`[ShipMacro + 0x1428]`).
    size_tier: i32,
    /// Ship position in `ctx_id` space.
    pos: [f32; 4],
}

impl ProbeCandidate {
    /// Empty const sentinel.
    const EMPTY: Self = Self {
        ctx_id: 0,
        klass: u32::MAX,
        key: u64::MAX,
        model: Address::NULL,
        agent: Address::NULL,
        ship: Address::NULL,
        ship_id: 0,
        radius: 0.0,
        r_query: 0.0,
        radar_range: 0.0,
        size_tier: 0,
        pos: [0.0; 4],
    };
}

/// Sorted agent metadata table built single-threaded in `on_pass_begin`.
static META: Cell<[AgentMeta; MAX_META]> = Cell::new([AgentMeta::EMPTY; MAX_META]);
/// Valid length of `META`.
static META_LEN: AtomicU32 = AtomicU32::new(0);
/// Candidate Steering probe ships collected single-threaded in `on_pass_begin`.
static CANDIDATES: Cell<[ProbeCandidate; MAX_META]> = Cell::new([ProbeCandidate::EMPTY; MAX_META]);

/// Telemetry counters (`PERF_ENGINE` row `ba_*`).
static PASSES: AtomicU64 = AtomicU64::new(0);
/// Cumulative pass-grid build time in nanoseconds (`ba_build_ns`).
static BUILD_NS: AtomicU64 = AtomicU64::new(0);
/// Last pass grid total entries (`ba_grid_entries`).
static LAST_ENTRIES: AtomicU64 = AtomicU64::new(0);
/// Last pass grid large obstacles >= 250 m (`ba_grid_big`).
static LAST_BIG: AtomicU64 = AtomicU64::new(0);
/// Last pass total probes harvested (`ba_probes`).
static LAST_PROBES: AtomicU64 = AtomicU64::new(0);
/// Last pass task-table high-attention ships in indexed sectors absent from grid (`ba_missing_ships`).
static LAST_MISSING_SHIPS: AtomicU64 = AtomicU64::new(0);
/// Last pass probe-covered task-table ships absent from grid — must be 0 (`ba_missing_covered`).
static LAST_MISSING_COVERED: AtomicU64 = AtomicU64::new(0);
/// Eligible ships served from `PassGrid` (`ba_fast`).
static FAST_HITS: AtomicU64 = AtomicU64::new(0);
/// Ships falling back to exact X4 `0xeaf660` (`ba_fallback`).
static FALLBACKS: AtomicU64 = AtomicU64::new(0);
/// Ships handed back to X4 because no harvested probe covered `(ship_pos, r_query)` (`ba_uncovered`).
static UNCOVERED: AtomicU64 = AtomicU64::new(0);
/// Entries dropped due to `MAX_ENTRIES` / `MAX_BIG` capacity overflow (`ba_dropped`).
static ENTRIES_DROPPED: AtomicU64 = AtomicU64::new(0);
/// Passes aborted back to X4 because of capacity overflow (`ba_overflow`).
static OVERFLOW_PASSES: AtomicU64 = AtomicU64::new(0);
/// Cumulative fast-path query + write time in nanoseconds (`ba_fast_ns`).
static FAST_NS: AtomicU64 = AtomicU64::new(0);
/// Total contacts written via fast path (`ba_contacts`).
static CONTACTS_WRITTEN: AtomicU64 = AtomicU64::new(0);
/// Nearest-clearance histogram: `< 0 m`, `0..25 m`, `25..100 m`, `100..500 m`, `>= 500 m`.
static CLR_HIST: [AtomicU64; 5] = [const { AtomicU64::new(0) }; 5];
/// Compare mode (`mode == 2`): ships compared (`ba_cmp_calls`).
static CMP_CALLS: AtomicU64 = AtomicU64::new(0);
/// Compare mode: X4 nearest-12 contacts missing from ours (`ba_cmp_miss12`).
static CMP_MISS12: AtomicU64 = AtomicU64::new(0);
/// Compare mode: X4 ship contacts absent from `PassGrid` at all (`ba_cmp_miss_ship`).
static CMP_MISS_SHIP: AtomicU64 = AtomicU64::new(0);
/// Compare mode: X4 non-ship contacts (stations/rocks/etc.) absent from `PassGrid` (`ba_cmp_miss_nonship`).
static CMP_MISS_NONSHIP: AtomicU64 = AtomicU64::new(0);
/// Compare mode: net avoidance direction angle delta > 5 deg (`ba_cmp_angle_gt5`).
static CMP_ANGLE_GT5: AtomicU64 = AtomicU64::new(0);
/// Compare mode class counts across X4's list: ships, big >= 250m, med 30..250m, small < 30m.
static CLS_COUNTS: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];

/// Parse `X4MP_BATTLE_AVOID` (`0` off, `1` active, `2` compare/observe).
fn parse_mode(len: u32, first: u8) -> u32 {
    match (len, first) {
        (1, b'1') => 1,
        (1, b'2') => 2,
        _ => 0,
    }
}

/// Configured mode, cached once (`0` off default).
pub(crate) fn mode() -> u32 {
    let cached = MODE.load(Acquire);
    if cached != UNREAD {
        return cached;
    }
    let mut text = [0u8; 4];
    let len = switches::setting(c"X4MP_BATTLE_AVOID", &mut text);
    let parsed = parse_mode(len, text[0]);
    MODE.store(parsed, Release);
    parsed
}

/// True when `X4MP_BATTLE_AVOID` is non-zero.
#[inline]
pub(crate) fn requested() -> bool {
    mode() != 0
}

/// Arm call-site hooks once at `boot_phase == 3` (`perf::step_begin`).
pub(crate) fn step_begin() {
    if requested() || around::wanted() {
        sites::arm();
    }
}

/// Restore call sites and release private probe buffer on gate teardown (`perf::restore`).
pub(crate) fn restore() -> bool {
    GRID_READY.store(false, Release);
    sites::restore()
}

/// Active read-bank index (`0` or `1`) from `PathingManager`.
#[inline]
fn read_bank() -> usize {
    (image::load_value::<u32>(&pathing_manager::global::STATE_BUFFER_INDEX_READ) & 1) as usize
}

/// Avoid context runtime ID matching X4 `0xeaf6b5` / `0xeaf71a` (`+0xf48` if non-zero, else `+0xef8`).
#[inline]
fn avoid_ctx_of(agent: Address) -> u64 {
    let c = agent.offset(AGENT_AVOID_CTX).load_plain::<u64>();
    if c != 0 { c } else { agent.offset(AGENT_CTX).load_plain::<u64>() }
}

/// Read ship's `PathingState` transform and linear/angular velocity from the read bank.
#[inline]
fn read_bank_kinematics(agent: Address) -> (Transform, [f32; 4], [f32; 4]) {
    let bank = agent.offset(navigation_agent::STATE_BANKS + read_bank() * STATE_BANK_STRIDE);
    let tf = bank.load_plain::<Transform>();
    let lin_vel = bank.offset(0x40).load_plain::<[f32; 4]>();
    let ang_vel = bank.offset(0x50).load_plain::<[f32; 4]>();
    (tf, lin_vel, ang_vel)
}

/// Read ship size tier from `[ship + component::MACRO]` via X4's `0x328f30` (`+0x1428`), `0` on null.
#[inline]
fn ship_size_tier(ship: Address) -> i32 {
    if ship.is_null() {
        return 0;
    }
    let macro_raw = ship.offset(component::MACRO).read::<usize>().unwrap_or(0);
    sites::ship_size_tier(macro_raw)
}

/// Exact guard predicate: returns `Some((agent, ship, ctx_id, ship_id))` ONLY for eligible NPC battle ships.
/// Protected ships (players, autopilot, docking, formations, missiles, mass traffic, low-attention)
/// always return `None` and stay on unmodified X4 `0xeaf660`.
fn eligible_ship(model: Address, check_grid: bool) -> Option<(Address, Address, u64, u64)> {
    if model.is_null() {
        return None;
    }
    let agent_raw = model.offset(0x10).load_plain::<usize>();
    if agent_raw == 0 {
        return None;
    }
    let agent = Address::new(agent_raw);
    let ship_raw = agent.offset(navigation_agent::COMPONENT).load_plain::<usize>();
    if ship_raw == 0 {
        return None;
    }
    let ship = Address::new(ship_raw);

    // Low-attention ships stay exact X4.
    if ship.offset(component::ATTENTION.offset).load_plain::<i32>() < HIGH_ATTENTION {
        return None;
    }
    // Player-piloted ships stay exact X4.
    if agent.offset(AGENT_IS_PLAYER).load_plain::<u8>() != 0 {
        return None;
    }
    // Formations (leader or follower) stay exact X4.
    if agent.offset(AGENT_LED_GROUP).load_plain::<usize>() != 0
        || agent.offset(navigation_agent::FORMATION).load_plain::<usize>() != 0
    {
        return None;
    }
    // Mass traffic stays exact X4.
    if agent.offset(AGENT_MASS_TRAFFIC).load_plain::<u8>() != 0 {
        return None;
    }
    // Docking / undocking stays exact X4.
    let bank = read_bank();
    if agent.offset(AGENT_DOCKED_IN).load_plain::<u64>() != 0
        || agent.offset(navigation_agent::DOCK_IDS + bank * 8).load_plain::<u64>() != 0
    {
        return None;
    }
    let model_vt = model.load_plain::<usize>();
    let steering_vt = image::address(steering_flight_control_model::global::VTABLE.rva).value();
    let spline_vt = image::address(spline_flight_control_model::global::VTABLE.rva).value();
    if model_vt == steering_vt {
        if model.offset(steering_flight_control_model::PATH_JOB).load_plain::<usize>() != 0 {
            return None; // pending async dock path job
        }
    } else if model_vt != spline_vt {
        return None;
    }

    let ship_id = ship.offset(component::RUNTIME_ID.offset).load_plain::<u64>();

    // Missiles stay exact X4.
    let ship_vt = ship.load_plain::<usize>();
    if ship_vt == image::address(missile::global::VTABLE.rva).value() {
        return None;
    }

    // PlayerController and DockMovementController stay exact X4.
    let ctl_raw = ship.offset(POSITIONAL_CONTROLLER).load_plain::<usize>();
    if ctl_raw != 0 {
        let ctl_vt = Address::new(ctl_raw).load_plain::<usize>();
        if ctl_vt == image::address(player_controller::global::VTABLE.rva).value()
            || ctl_vt == image::address(dock_movement_controller::global::VTABLE.rva).value()
        {
            return None;
        }
    }

    let ctx_id = avoid_ctx_of(agent);
    if ctx_id == 0 {
        return None;
    }
    if check_grid && !GRID.has_sector(ctx_id) {
        return None;
    }
    Some((agent, ship, ctx_id, ship_id))
}

/// Binary search `META` for a ship's `(portable_key, size_tier)`.
fn lookup_meta(runtime_id: u64) -> Option<(u64, i32)> {
    let n = META_LEN.load(Relaxed) as usize;
    let mut lo = 0usize;
    let mut hi = n;
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        let m = META.at(mid);
        if m.runtime_id < runtime_id {
            lo = mid + 1;
        } else if m.runtime_id > runtime_id {
            hi = mid;
        } else {
            return Some((m.portable_key, m.size_tier));
        }
    }
    None
}

/// Deterministically choose up to `MAX_PROBES_PER_SECTOR` (`8`) probe indices from `count` candidates
/// already sorted ascending by `(klass, key)`: greedily picks the lowest-`(klass, key)` candidate whose
/// `(pos, r_query)` is not yet covered by any previously chosen probe.
fn select_probes_in_sector<F>(count: usize, mut at: F, out: &mut [usize; MAX_PROBES_PER_SECTOR]) -> usize
where
    F: FnMut(usize) -> ([f32; 4], f32, f32),
{
    let mut chosen = 0usize;
    let mut chosen_cov = [([0.0f32; 4], 0.0f32); MAX_PROBES_PER_SECTOR];
    for idx in 0..count {
        if chosen >= MAX_PROBES_PER_SECTOR {
            break;
        }
        let (pos, r_query, radar_range) = at(idx);
        if !radar_range.is_finite() || radar_range <= r_query {
            continue;
        }
        let mut already_covered = false;
        for &(p_pos, p_range) in &chosen_cov[..chosen] {
            if covered_by_probe(pos, r_query, p_pos, p_range) {
                already_covered = true;
                break;
            }
        }
        if !already_covered {
            out[chosen] = idx;
            chosen_cov[chosen] = (pos, radar_range);
            chosen += 1;
        }
    }
    chosen
}

/// Build the pass-wide 3D spatial grid ONCE per pathing pass (single-threaded on pathing thread,
/// right before `PHASE_GROUPS`).
pub(crate) fn on_pass_begin(ntasks: u32) {
    GRID_READY.store(false, Release);
    if !requested() || !sites::armed() || !ab::on(ab::Change::BattleAvoid) || ntasks == 0 {
        return;
    }
    let start = os::now_ns();
    let tasks = tasks_table();
    let ids = ids_table();
    let classes = classes_table();
    if tasks.is_null() || ids.is_null() || classes.is_null() {
        return;
    }

    let manager = image::load_value::<usize>(&pathing_manager::global::INSTANCE);
    if manager == 0 {
        return;
    }
    let pass_time = Address::new(manager).offset(0x200).load_plain::<f64>();
    PASS_TIME_BITS.store(pass_time.to_bits(), Relaxed);

    let steering_vt = image::address(steering_flight_control_model::global::VTABLE.rva).value();
    let mut meta_n = 0usize;
    let mut cand_n = 0usize;

    // 1. Scan `tasks_table` once: record high-attention ship metadata and eligible Steering probe candidates.
    for i in 0..ntasks as usize {
        let task = tasks.offset(i * size_of::<Task>()).load_plain::<Task>();
        if task.agent == 0 {
            continue;
        }
        let agent = Address::new(task.agent);
        let ship_raw = agent.offset(navigation_agent::COMPONENT).load_plain::<usize>();
        if ship_raw == 0 {
            continue;
        }
        let ship = Address::new(ship_raw);
        if ship.offset(component::ATTENTION.offset).load_plain::<i32>() < HIGH_ATTENTION {
            continue;
        }
        let ship_id = ship.offset(component::RUNTIME_ID.offset).load_plain::<u64>();
        let key = ids.offset(i * size_of::<u64>()).load_plain::<u64>();
        let klass = classes.offset(i * size_of::<u32>()).load_plain::<u32>();
        let ctx_id = avoid_ctx_of(agent);
        let (tf, lin_vel, _) = read_bank_kinematics(agent);
        let radius = sites::component_radius(ship);
        let r_query = query_radius(radius, lin_vel);
        let tier = ship_size_tier(ship);
        if meta_n < MAX_META {
            META.set_at(
                meta_n,
                AgentMeta {
                    runtime_id: ship_id,
                    ctx_id,
                    portable_key: key,
                    pos: tf.pos,
                    r_query,
                    size_tier: tier,
                },
            );
            meta_n += 1;
        }

        let model_raw = agent.offset(navigation_agent::FLIGHT_MODEL).load_plain::<usize>();
        if model_raw == 0 || cand_n >= MAX_META {
            continue;
        }
        let model = Address::new(model_raw);
        if model.load_plain::<usize>() != steering_vt {
            continue;
        }
        let Some((_, _, elig_ctx, _)) = eligible_ship(model, false) else { continue };
        // Require probe's read-bank context == avoid_ctx so its read-bank transform is exact in `ctx_id`.
        if agent.offset(AGENT_CTX).load_plain::<u64>() != elig_ctx {
            continue;
        }
        let radar_range = sites::probe_radar_range(ship_id);
        if radar_range <= r_query {
            continue;
        }
        CANDIDATES.set_at(
            cand_n,
            ProbeCandidate {
                ctx_id: elig_ctx,
                klass,
                key,
                model,
                agent,
                ship,
                ship_id,
                radius,
                r_query,
                radar_range,
                size_tier: tier,
                pos: tf.pos,
            },
        );
        cand_n += 1;
    }

    if cand_n == 0 {
        return;
    }

    // Sort `META` by `runtime_id` for O(log N) binary lookup, and `CANDIDATES` deterministically by
    // `(ctx_id, klass, key)` so probe selection is independent of task ordering or runtime IDs.
    META.with_mut(|m| m[..meta_n].sort_unstable_by_key(|a| a.runtime_id));
    META_LEN.store(meta_n as u32, Relaxed);
    CANDIDATES.with_mut(|c| {
        c[..cand_n].sort_unstable_by(|a, b| {
            a.ctx_id.cmp(&b.ctx_id).then_with(|| a.klass.cmp(&b.klass)).then_with(|| a.key.cmp(&b.key))
        });
    });

    // 2. For each active sector (up to MAX_SECTORS), deterministically pick up to 8 probes by lowest
    //    `(klass, key)` among uncovered ships, so ships in distant clusters get their own probe.
    let mut selected = [0usize; MAX_PROBES];
    let mut selected_n = 0usize;
    let mut sector_n = 0usize;
    let mut run_start = 0usize;
    while run_start < cand_n && sector_n < MAX_SECTORS {
        let ctx_id = CANDIDATES.at(run_start).ctx_id;
        let mut run_end = run_start + 1;
        while run_end < cand_n && CANDIDATES.at(run_end).ctx_id == ctx_id {
            run_end += 1;
        }
        // Greedy cover within `CANDIDATES[run_start..run_end]` via shared deterministic selector.
        let mut sec_chosen = [0usize; MAX_PROBES_PER_SECTOR];
        let sec_n = select_probes_in_sector(
            run_end - run_start,
            |rel| {
                let c = CANDIDATES.at(run_start + rel);
                (c.pos, c.r_query, c.radar_range)
            },
            &mut sec_chosen,
        );
        for &rel in &sec_chosen[..sec_n] {
            if selected_n < MAX_PROBES {
                selected[selected_n] = run_start + rel;
                selected_n += 1;
            }
        }
        sector_n += 1;
        run_start = run_end;
    }

    if selected_n == 0 {
        return;
    }

    // 3. Harvest each selected probe via unmodified X4 `0xeaf660` into our private `PROBE_VEC` (touching
    //    zero bytes of any X4 ship's vector, timestamp, or transform).
    GRID.clear();
    let mut overflow = false;
    let mut dropped_this_pass = 0u64;

    for &cand_idx in &selected[..selected_n] {
        let probe = CANDIDATES.at(cand_idx);
        if !GRID.register_sector(probe.ctx_id) {
            continue;
        }
        let (probe_tf, probe_lin, probe_ang) = read_bank_kinematics(probe.agent);
        if !GRID.register_probe(ProbeCover {
            ctx_id: probe.ctx_id,
            pos: probe_tf.pos,
            radar_range: probe.radar_range,
        }) {
            continue;
        }

        let vec_addr = sites::probe_refresh(probe.model.value(), &probe_tf);
        let count = sites::vec_len(vec_addr);
        for i in 0..count {
            let c = sites::vec_get(vec_addr, i);
            if GRID.contains_id(probe.ctx_id, c.id) {
                continue;
            }
            let world_tf = local_to_world(&probe_tf, &c.local_tf);
            let comp = sites::find_component(c.id);
            let ancestors = sites::collect_ancestors(comp, probe.ctx_id);
            let (portable_key, size_tier) = if c.is_ship != 0 {
                lookup_meta(c.id).unwrap_or_else(|| {
                    // Ships without a task-table row (no agent, or attention < 5): ask X4 for size tier.
                    (geometric_key(world_tf.pos, c.radius, 1, c.is_special), ship_size_tier(comp))
                })
            } else {
                (geometric_key(world_tf.pos, c.radius, 0, c.is_special), i32::MAX)
            };
            let res = GRID.push(GridEntry {
                ctx_id: probe.ctx_id,
                portable_key,
                runtime_id: c.id,
                ancestors,
                world_tf,
                lin_vel: c.lin_vel,
                ang_vel: c.ang_vel,
                radius: c.radius,
                size_tier,
                is_ship: c.is_ship,
                is_special: c.is_special,
            });
            if res == PushResult::Full {
                dropped_this_pass += 1;
                overflow = true;
            }
        }

        // Insert the probe ship itself with X4's own exact radius (`[vtable+0x1490] -> +0x20`),
        // `is_special` flag (`[vtable+0x2160]`), and ancestor chain (X4 skipped self in its own list).
        if !GRID.contains_id(probe.ctx_id, probe.ship_id) {
            let res = GRID.push(GridEntry {
                ctx_id: probe.ctx_id,
                portable_key: probe.key,
                runtime_id: probe.ship_id,
                ancestors: sites::collect_ancestors(probe.ship, probe.ctx_id),
                world_tf: probe_tf,
                lin_vel: probe_lin,
                ang_vel: probe_ang,
                radius: probe.radius,
                size_tier: probe.size_tier,
                is_ship: 1,
                is_special: sites::ship_is_special(probe.ship),
            });
            if res == PushResult::Full {
                dropped_this_pass += 1;
                overflow = true;
            }
        }
    }

    if overflow || !GRID.finalize() {
        if !overflow {
            dropped_this_pass += 1;
        }
        ENTRIES_DROPPED.fetch_add(dropped_this_pass, Relaxed);
        OVERFLOW_PASSES.fetch_add(1, Relaxed);
        BUILD_NS.fetch_add(os::now_ns().saturating_sub(start), Relaxed);
        // Never silently drop entries: hand the entire step back to exact X4 `0xeaf660`.
        return;
    }

    // 4. Count task-table high-attention ships in indexed sectors absent from `PassGrid`.
    let mut missing_all = 0u64;
    let mut missing_cov = 0u64;
    for i in 0..meta_n {
        let m = META.at(i);
        if m.ctx_id == 0 || !GRID.has_sector(m.ctx_id) {
            continue;
        }
        if !GRID.contains_id(m.ctx_id, m.runtime_id) {
            missing_all += 1;
            if GRID.is_covered(m.ctx_id, m.pos, m.r_query) {
                missing_cov += 1;
            }
        }
    }

    PASSES.fetch_add(1, Relaxed);
    LAST_ENTRIES.store(GRID.entry_count() as u64, Relaxed);
    LAST_BIG.store(GRID.big_count() as u64, Relaxed);
    LAST_PROBES.store(GRID.probe_count() as u64, Relaxed);
    LAST_MISSING_SHIPS.store(missing_all, Relaxed);
    LAST_MISSING_COVERED.store(missing_cov, Relaxed);
    BUILD_NS.fetch_add(os::now_ns().saturating_sub(start), Relaxed);
    GRID_READY.store(true, Release);
}

/// Mark `PassGrid` inactive after `PHASE_GROUPS` finishes.
pub(crate) fn on_pass_end() {
    GRID_READY.store(false, Release);
}

/// Record nearest-neighbor clearance into `CLR_HIST`.
#[inline]
fn record_clearance(min_clear: f32) {
    if !min_clear.is_finite() {
        return;
    }
    let bucket = if min_clear < 0.0 {
        0
    } else if min_clear < 25.0 {
        1
    } else if min_clear < 100.0 {
        2
    } else if min_clear < 500.0 {
        3
    } else {
        4
    };
    CLR_HIST[bucket].fetch_add(1, Relaxed);
}

/// Compare mode (`mode == 2`): inspect X4's list (class counts + top-12 nearest) against `PassGrid`.
fn compare_against_x4(
    ctx_id: u64,
    vec_addr: usize,
    ship_tf: &Transform,
    ship_vel: [f32; 4],
    ship_r: f32,
    ours: &[AvoidanceContact],
) {
    let x4_n = sites::vec_len(vec_addr);
    let mut x4_top_ids = [0u64; TOP_K];
    let mut x4_top_clr = [f32::INFINITY; TOP_K];
    let mut x4_top_contacts = [AvoidanceContact::default(); TOP_K];
    let mut x4_top_len = 0usize;
    let mut absent_ship = 0u64;
    let mut absent_nonship = 0u64;

    for i in 0..x4_n {
        let c = sites::vec_get(vec_addr, i);
        let cls_slot = if c.is_ship != 0 {
            0
        } else if c.radius >= BIG_RADIUS_M {
            1
        } else if c.radius >= 30.0 {
            2
        } else {
            3
        };
        CLS_COUNTS[cls_slot].fetch_add(1, Relaxed);
        if !GRID.contains_id(ctx_id, c.id) {
            if c.is_ship != 0 {
                absent_ship += 1;
            } else {
                absent_nonship += 1;
            }
        }

        let world_tf = local_to_world(ship_tf, &c.local_tf);
        let clr = cpa_clearance(ship_tf.pos, ship_vel, ship_r, world_tf.pos, c.lin_vel, c.radius);
        if x4_top_len < TOP_K {
            x4_top_ids[x4_top_len] = c.id;
            x4_top_clr[x4_top_len] = clr;
            x4_top_contacts[x4_top_len] = c;
            x4_top_len += 1;
        } else {
            let mut worst = 0usize;
            for j in 1..TOP_K {
                if x4_top_clr[j] > x4_top_clr[worst] {
                    worst = j;
                }
            }
            if clr < x4_top_clr[worst] {
                x4_top_ids[worst] = c.id;
                x4_top_clr[worst] = clr;
                x4_top_contacts[worst] = c;
            }
        }
    }

    let mut misses = 0u64;
    for &id in &x4_top_ids[..x4_top_len] {
        if !ours.iter().any(|c| c.id == id) {
            misses += 1;
        }
    }
    CMP_CALLS.fetch_add(1, Relaxed);
    CMP_MISS12.fetch_add(misses, Relaxed);
    CMP_MISS_SHIP.fetch_add(absent_ship, Relaxed);
    CMP_MISS_NONSHIP.fetch_add(absent_nonship, Relaxed);

    if let (Some(dx4), Some(dours)) =
        (net_avoidance_dir(&x4_top_contacts[..x4_top_len], ship_r), net_avoidance_dir(ours, ship_r))
    {
        let cos = dot3([dx4[0], dx4[1], dx4[2], 0.0], [dours[0], dours[1], dours[2], 0.0]);
        if cos < COS_5_DEG {
            CMP_ANGLE_GT5.fetch_add(1, Relaxed);
        }
    }
}

/// Replacement called from `0xec78fa` (`Steering::Step`) and `0xeb7d80` (`Spline::Update`): the list, and when X4 made it
/// anew (it notes the time of the radar's look) in a session whose sectors have owners, its order (`around`).
pub(super) extern "C" fn refresh_hook(
    model_raw: usize,
    vec_addr: usize,
    time_addr: usize,
    ship_tf_addr: usize,
    min_size_tier: i32,
    only_ships: u8,
) {
    let time = Address::new(time_addr);
    let before = time.load_plain::<u64>();
    refresh(model_raw, vec_addr, time_addr, ship_tf_addr, min_size_tier, only_ships);
    if around::wanted() && time.load_plain::<u64>() != before {
        around::made(sites::contacts(vec_addr));
    }
}

/// The list, from the grid when that is on and has this ship, else X4's own.
fn refresh(
    model_raw: usize,
    vec_addr: usize,
    time_addr: usize,
    ship_tf_addr: usize,
    min_size_tier: i32,
    only_ships: u8,
) {
    let m = mode();
    if m == 0 || !GRID_READY.load(Acquire) || !ab::on(ab::Change::BattleAvoid) {
        FALLBACKS.fetch_add(1, Relaxed);
        sites::call_original(model_raw, vec_addr, time_addr, ship_tf_addr, min_size_tier, only_ships);
        return;
    }
    let Some((agent, ship, ctx_id, ship_id)) = eligible_ship(Address::new(model_raw), true) else {
        FALLBACKS.fetch_add(1, Relaxed);
        sites::call_original(model_raw, vec_addr, time_addr, ship_tf_addr, min_size_tier, only_ships);
        return;
    };
    let ship_tf = Address::new(ship_tf_addr).load_plain::<Transform>();
    let (_, ship_vel, _) = read_bank_kinematics(agent);
    let ship_r = sites::component_radius(ship);
    let r_query = query_radius(ship_r, ship_vel);
    if !GRID.is_covered(ctx_id, ship_tf.pos, r_query) {
        UNCOVERED.fetch_add(1, Relaxed);
        FALLBACKS.fetch_add(1, Relaxed);
        sites::call_original(model_raw, vec_addr, time_addr, ship_tf_addr, min_size_tier, only_ships);
        return;
    }
    let ships_only = only_ships != 0;

    if m == 2 {
        // Compare mode: run exact X4 first, query our grid beside it, leave X4's exact output intact.
        sites::call_original(model_raw, vec_addr, time_addr, ship_tf_addr, min_size_tier, only_ships);
        let q = GRID.query(ctx_id, ship_id, &ship_tf, ship_vel, ship_r, r_query, min_size_tier, ships_only);
        compare_against_x4(ctx_id, vec_addr, &ship_tf, ship_vel, ship_r, &q.contacts[..q.count]);
        return;
    }

    // Active mode (`m == 1`): query pass-wide deterministic spatial grid and write top-K POD contacts.
    let start = os::now_ns();
    let q = GRID.query(ctx_id, ship_id, &ship_tf, ship_vel, ship_r, r_query, min_size_tier, ships_only);
    sites::write_contacts(vec_addr, &q.contacts[..q.count]);
    Address::new(time_addr).store_plain(f64::from_bits(PASS_TIME_BITS.load(Relaxed)));
    FAST_NS.fetch_add(os::now_ns().saturating_sub(start), Relaxed);
    FAST_HITS.fetch_add(1, Relaxed);
    CONTACTS_WRITTEN.fetch_add(q.count as u64, Relaxed);
    record_clearance(q.min_clearance);
}

/// X4's two calls of its list routine: 0 not asked for yet, 1 ours, 2 X4's own because one could not be taken.
pub(crate) fn calls() -> u32 {
    sites::armed_state()
}

/// Emit `ba_*` fields into the `PERF_ENGINE` status row whenever `X4MP_BATTLE_AVOID != 0`.
pub(crate) fn fields(row: &mut Row<'_>) {
    if !requested() {
        return;
    }
    row.uint("ba_mode", mode());
    row.uint("ba_armed", sites::armed_state());
    row.u64("ba_passes", PASSES.load(Relaxed));
    row.u64("ba_build_ns", BUILD_NS.load(Relaxed));
    row.u64("ba_grid_entries", LAST_ENTRIES.load(Relaxed));
    row.u64("ba_grid_big", LAST_BIG.load(Relaxed));
    row.u64("ba_probes", LAST_PROBES.load(Relaxed));
    row.u64("ba_missing_ships", LAST_MISSING_SHIPS.load(Relaxed));
    row.u64("ba_missing_covered", LAST_MISSING_COVERED.load(Relaxed));
    row.u64("ba_fast", FAST_HITS.load(Relaxed));
    row.u64("ba_fallback", FALLBACKS.load(Relaxed));
    row.u64("ba_uncovered", UNCOVERED.load(Relaxed));
    row.u64("ba_dropped", ENTRIES_DROPPED.load(Relaxed));
    row.u64("ba_overflow", OVERFLOW_PASSES.load(Relaxed));
    row.u64("ba_fast_ns", FAST_NS.load(Relaxed));
    row.u64("ba_contacts", CONTACTS_WRITTEN.load(Relaxed));
    for (name, c) in [
        ("ba_clr_neg", &CLR_HIST[0]),
        ("ba_clr_25", &CLR_HIST[1]),
        ("ba_clr_100", &CLR_HIST[2]),
        ("ba_clr_500", &CLR_HIST[3]),
        ("ba_clr_far", &CLR_HIST[4]),
    ] {
        row.u64(name, c.load(Relaxed));
    }
    if mode() == 2 {
        row.u64("ba_cmp_calls", CMP_CALLS.load(Relaxed));
        row.u64("ba_cmp_miss12", CMP_MISS12.load(Relaxed));
        row.u64("ba_cmp_miss_ship", CMP_MISS_SHIP.load(Relaxed));
        row.u64("ba_cmp_miss_nonship", CMP_MISS_NONSHIP.load(Relaxed));
        row.u64("ba_cmp_angle_gt5", CMP_ANGLE_GT5.load(Relaxed));
        row.u64("ba_cls_ship", CLS_COUNTS[0].load(Relaxed));
        row.u64("ba_cls_big", CLS_COUNTS[1].load(Relaxed));
        row.u64("ba_cls_med", CLS_COUNTS[2].load(Relaxed));
        row.u64("ba_cls_small", CLS_COUNTS[3].load(Relaxed));
    }
}

#[cfg(test)]
mod tests {
    use super::grid::{
        GridEntry, MAX_ANCESTORS, MAX_BIG, MAX_ENTRIES, MAX_PROBES_PER_SECTOR, PassGrid, ProbeCover,
        PushResult,
    };
    use super::math::{
        AvoidanceContact, COS_5_DEG, TOP_K, Transform, covered_by_probe, dot3, geometric_key, local_to_world,
        net_avoidance_dir, world_to_local,
    };
    use super::{parse_mode, select_probes_in_sector};

    /// Build an orthonormal transform rotated 90 deg around Y at `pos`.
    fn rot_y90(pos: [f32; 3]) -> Transform {
        Transform {
            pos: [pos[0], pos[1], pos[2], 1.0],
            r0: [0.0, 0.0, -1.0, 0.0],
            r1: [0.0, 1.0, 0.0, 0.0],
            r2: [1.0, 0.0, 0.0, 0.0],
        }
    }

    /// Build an identity transform at `pos`.
    fn ident(pos: [f32; 3]) -> Transform {
        Transform {
            pos: [pos[0], pos[1], pos[2], 1.0],
            r0: [1.0, 0.0, 0.0, 0.0],
            r1: [0.0, 1.0, 0.0, 0.0],
            r2: [0.0, 0.0, 1.0, 0.0],
        }
    }

    /// `world_to_local` and `local_to_world` are exact inverses for rotated 3D transforms.
    #[test]
    fn transform_roundtrip_local_world_local() {
        let ship = rot_y90([1200.0, -350.0, 8400.0]);
        let obs = Transform {
            pos: [1450.0, -300.0, 8900.0, 1.0],
            r0: [0.6, 0.8, 0.0, 0.0],
            r1: [-0.8, 0.6, 0.0, 0.0],
            r2: [0.0, 0.0, 1.0, 0.0],
        };
        let local = world_to_local(&ship, &obs);
        let back = local_to_world(&ship, &local);
        for i in 0..3 {
            assert!((back.pos[i] - obs.pos[i]).abs() < 1e-3);
            assert!((back.r0[i] - obs.r0[i]).abs() < 1e-5);
            assert!((back.r1[i] - obs.r1[i]).abs() < 1e-5);
            assert!((back.r2[i] - obs.r2[i]).abs() < 1e-5);
        }
    }

    /// `PassGrid::query` produces bit-for-bit identical `AvoidanceContact` arrays regardless of insertion
    /// order (simulating unequal PCs / Gravidar enumeration orders / core counts).
    #[test]
    fn grid_query_is_bit_identical_across_insertion_orders() {
        static G_FWD: PassGrid = PassGrid::new();
        static G_REV: PassGrid = PassGrid::new();
        let mut items = [GridEntry::EMPTY; 186];
        for (i, slot) in items.iter_mut().enumerate() {
            let x = ((i as i32 % 13) - 6) as f32 * 450.0;
            let y = ((i as i32 / 13) % 5 - 2) as f32 * 300.0;
            let z = ((i as i32 / 65) - 1) as f32 * 700.0;
            let is_ship = u8::from(i % 10 != 0);
            let radius = if is_ship == 0 { if i % 30 == 0 { 600.0 } else { 85.0 } } else { 25.0 };
            let key = if is_ship != 0 {
                (i as u64 + 1).wrapping_mul(0x9e37_79b9)
            } else {
                geometric_key([x, y, z, 1.0], radius, 0, 0)
            };
            *slot = GridEntry {
                ctx_id: 0x5000,
                portable_key: key,
                runtime_id: 1000 + i as u64,
                ancestors: [0; MAX_ANCESTORS],
                world_tf: ident([x, y, z]),
                lin_vel: [(i as f32) * 0.5 - 40.0, 0.0, 20.0, 0.0],
                ang_vel: [0.0; 4],
                radius,
                size_tier: if is_ship != 0 { (i % 3) as i32 } else { i32::MAX },
                is_ship,
                is_special: 0,
            };
        }

        G_FWD.clear();
        assert!(G_FWD.register_sector(0x5000));
        for &e in &items {
            assert_eq!(G_FWD.push(e), PushResult::Inserted);
        }
        assert!(G_FWD.finalize());

        G_REV.clear();
        assert!(G_REV.register_sector(0x5000));
        for &e in items.iter().rev() {
            assert_eq!(G_REV.push(e), PushResult::Inserted);
        }
        assert!(G_REV.finalize());

        let ship_tf = rot_y90([100.0, 50.0, -200.0]);
        let ship_vel = [120.0, -10.0, 80.0, 0.0];
        let q1 = G_FWD.query(0x5000, 1005, &ship_tf, ship_vel, 25.0, 3000.0, 0, false);
        let q2 = G_REV.query(0x5000, 1005, &ship_tf, ship_vel, 25.0, 3000.0, 0, false);
        assert_eq!(q1.count, TOP_K);
        assert_eq!(q1.count, q2.count);
        assert_eq!(q1.contacts[..q1.count], q2.contacts[..q2.count]);
        assert_eq!(q1.min_clearance.to_bits(), q2.min_clearance.to_bits());
    }

    /// Medium non-ship obstacles (30-250 m: asteroids, wrecks, laser towers) and large stations (>= 250 m)
    /// are all returned ahead of distant ships and survive ship-tier filtering.
    #[test]
    fn grid_retains_medium_non_ships_and_large_stations() {
        static G: PassGrid = PassGrid::new();
        G.clear();
        assert!(G.register_sector(1));
        // 40 m asteroid at 200 m, 120 m wreck at 300 m, 80 m laser tower at 250 m, 1200 m station at 2200 m.
        let non_ships =
            [(10u64, 200.0f32, 40.0f32), (11, 300.0, 120.0), (12, 250.0, 80.0), (13, 2200.0, 1200.0)];
        for (id, x, r) in non_ships {
            assert_eq!(
                G.push(GridEntry {
                    ctx_id: 1,
                    portable_key: geometric_key([x, 0.0, 0.0, 1.0], r, 0, 0),
                    runtime_id: id,
                    ancestors: [0; MAX_ANCESTORS],
                    world_tf: ident([x, 0.0, 0.0]),
                    lin_vel: [0.0; 4],
                    ang_vel: [0.0; 4],
                    radius: r,
                    size_tier: i32::MAX,
                    is_ship: 0,
                    is_special: 0,
                }),
                PushResult::Inserted
            );
        }
        // Far S-ships at 1800 m (below min_size_tier=2 for an L-ship!).
        for i in 0..20u64 {
            assert_eq!(
                G.push(GridEntry {
                    ctx_id: 1,
                    portable_key: 100 + i,
                    runtime_id: 100 + i,
                    ancestors: [0; MAX_ANCESTORS],
                    world_tf: ident([1800.0 + i as f32 * 20.0, 0.0, 0.0]),
                    lin_vel: [0.0; 4],
                    ang_vel: [0.0; 4],
                    radius: 15.0,
                    size_tier: 0,
                    is_ship: 1,
                    is_special: 0,
                }),
                PushResult::Inserted
            );
        }
        assert!(G.finalize());
        let ship_tf = ident([0.0, 0.0, 0.0]);
        let q = G.query(1, 999, &ship_tf, [0.0; 4], 150.0, 3000.0, 2, false);
        assert_eq!(q.count, 4);
        for id in [10u64, 11, 12, 13] {
            assert!(q.contacts[..q.count].iter().any(|c| c.id == id));
        }
    }

    /// Multi-probe selection picks lowest-key uncovered ships across distant clusters, caps at 8 probes,
    /// rejects ships outside probe radar range, and leaves 0 missing covered ships.
    #[test]
    fn multi_probe_selection_covers_distant_clusters_and_caps_at_eight() {
        static G: PassGrid = PassGrid::new();
        // 10 clusters spaced 100 km apart (radar range 40 km, r_query 2 km): clusters 0..8 get 1 probe each,
        // clusters 8..10 stay uncovered (handed back to X4).
        let mut pts = [([0.0f32; 4], 2000.0f32, 40_000.0f32); 20];
        for (i, p) in pts.iter_mut().enumerate() {
            let cluster = i / 2;
            let offset = if i % 2 == 0 { 0.0 } else { 5000.0 };
            p.0 = [cluster as f32 * 100_000.0 + offset, 0.0, 0.0, 1.0];
        }
        let mut chosen = [0usize; MAX_PROBES_PER_SECTOR];
        let n = select_probes_in_sector(pts.len(), |i| pts[i], &mut chosen);
        assert_eq!(n, MAX_PROBES_PER_SECTOR);
        // Each chosen probe is the lowest-key ship (even index 0, 2, 4, ..., 14) of clusters 0..8.
        for (slot, &idx) in chosen[..n].iter().enumerate() {
            assert_eq!(idx, slot * 2);
        }

        G.clear();
        assert!(G.register_sector(7));
        for &idx in &chosen[..n] {
            let (p_pos, _, p_range) = pts[idx];
            assert!(G.register_probe(ProbeCover { ctx_id: 7, pos: p_pos, radar_range: p_range }));
            // Probe + its cluster mate are both harvested; probe itself inserted with real radius 450 m.
            for mate in [idx, idx + 1] {
                let (m_pos, _, _) = pts[mate];
                let _ = G.push(GridEntry {
                    ctx_id: 7,
                    portable_key: (mate + 1) as u64,
                    runtime_id: 500 + mate as u64,
                    ancestors: [0; MAX_ANCESTORS],
                    world_tf: ident([m_pos[0], 0.0, 0.0]),
                    lin_vel: [0.0; 4],
                    ang_vel: [0.0; 4],
                    radius: if mate == idx { 450.0 } else { 25.0 },
                    size_tier: 2,
                    is_ship: 1,
                    is_special: 0,
                });
            }
        }
        assert!(G.finalize());

        // Every covered ship (clusters 0..8) is in the grid and covered; clusters 8..10 are uncovered.
        let mut missing_covered = 0usize;
        for (i, &(pos, r_query, _)) in pts.iter().enumerate() {
            let covered = G.is_covered(7, pos, r_query);
            assert_eq!(covered, i < 16);
            if covered && !G.contains_id(7, 500 + i as u64) {
                missing_covered += 1;
            }
        }
        assert_eq!(missing_covered, 0);
        // Exact boundary check: dist + r_query <= radar_range.
        assert!(covered_by_probe([38_000.0, 0.0, 0.0, 1.0], 2000.0, [0.0, 0.0, 0.0, 1.0], 40_000.0));
        assert!(!covered_by_probe([38_001.0, 0.0, 0.0, 1.0], 2000.0, [0.0, 0.0, 0.0, 1.0], 40_000.0));
    }

    /// A carrier skips its own docked fighters and nested parts (`ancestors` contains carrier ID), while
    /// another ship still sees the carrier with its real radius.
    #[test]
    fn carrier_skips_own_docked_ships_and_attached_parts() {
        static G: PassGrid = PassGrid::new();
        G.clear();
        assert!(G.register_sector(3));
        let carrier_id = 7000u64;
        let enemy_id = 8000u64;
        // Carrier itself (radius 480 m).
        assert_eq!(
            G.push(GridEntry {
                ctx_id: 3,
                portable_key: 1,
                runtime_id: carrier_id,
                ancestors: [999, 0, 0, 0, 0, 0],
                world_tf: ident([0.0, 0.0, 0.0]),
                lin_vel: [0.0; 4],
                ang_vel: [0.0; 4],
                radius: 480.0,
                size_tier: 3,
                is_ship: 1,
                is_special: 0,
            }),
            PushResult::Inserted
        );
        // 15 fighters docked inside the carrier at distance 0 (dock_slot -> dock_area -> carrier).
        for i in 0..15u64 {
            assert_eq!(
                G.push(GridEntry {
                    ctx_id: 3,
                    portable_key: 10 + i,
                    runtime_id: 7100 + i,
                    ancestors: [7050, 7051, carrier_id, 999, 0, 0],
                    world_tf: ident([0.0, 0.0, 0.0]),
                    lin_vel: [0.0; 4],
                    ang_vel: [0.0; 4],
                    radius: 12.0,
                    size_tier: 0,
                    is_ship: 1,
                    is_special: 0,
                }),
                PushResult::Inserted
            );
        }
        // One enemy cruiser 900 m away.
        assert_eq!(
            G.push(GridEntry {
                ctx_id: 3,
                portable_key: 200,
                runtime_id: enemy_id,
                ancestors: [999, 0, 0, 0, 0, 0],
                world_tf: ident([900.0, 0.0, 0.0]),
                lin_vel: [0.0; 4],
                ang_vel: [0.0; 4],
                radius: 220.0,
                size_tier: 2,
                is_ship: 1,
                is_special: 0,
            }),
            PushResult::Inserted
        );
        assert!(G.finalize());

        // Carrier sees ONLY the enemy cruiser, zero of its 15 docked fighters.
        let q_carrier = G.query(3, carrier_id, &ident([0.0, 0.0, 0.0]), [0.0; 4], 480.0, 3000.0, 0, false);
        assert_eq!(q_carrier.count, 1);
        assert_eq!(q_carrier.contacts[0].id, enemy_id);

        // Enemy sees the carrier with its real 480 m radius.
        let q_enemy = G.query(3, enemy_id, &ident([900.0, 0.0, 0.0]), [0.0; 4], 220.0, 3000.0, 2, false);
        assert_eq!(q_enemy.count, 1);
        assert_eq!(q_enemy.contacts[0].id, carrier_id);
        assert_eq!(q_enemy.contacts[0].radius.to_bits(), 480.0_f32.to_bits());
    }

    /// Overflowing `MAX_ENTRIES` returns `PushResult::Full` and overflowing `MAX_BIG` makes `finalize()`
    /// return `false` (never silently dropping contacts).
    #[test]
    fn overflow_past_capacity_reports_drop_and_aborts_grid() {
        static G: PassGrid = PassGrid::new();
        G.clear();
        assert!(G.register_sector(1));
        for i in 0..MAX_ENTRIES {
            let e = GridEntry {
                ctx_id: 1,
                portable_key: i as u64 + 1,
                runtime_id: i as u64 + 1,
                ancestors: [0; MAX_ANCESTORS],
                world_tf: ident([(i as f32) * 10.0, 0.0, 0.0]),
                lin_vel: [0.0; 4],
                ang_vel: [0.0; 4],
                radius: 20.0,
                size_tier: 0,
                is_ship: 1,
                is_special: 0,
            };
            assert_eq!(G.push(e), PushResult::Inserted);
        }
        // Duplicate of an existing ID is deduplicated, NOT treated as overflow.
        let dup = GridEntry {
            ctx_id: 1,
            portable_key: 1,
            runtime_id: 1,
            ancestors: [0; MAX_ANCESTORS],
            world_tf: ident([0.0, 0.0, 0.0]),
            lin_vel: [0.0; 4],
            ang_vel: [0.0; 4],
            radius: 20.0,
            size_tier: 0,
            is_ship: 1,
            is_special: 0,
        };
        assert_eq!(G.push(dup), PushResult::Duplicate);
        // One more unique entry trips `Full`.
        let extra = GridEntry { runtime_id: (MAX_ENTRIES + 1) as u64, portable_key: 99_999, ..dup };
        assert_eq!(G.push(extra), PushResult::Full);

        // Exceeding `MAX_BIG` fails `finalize()`.
        G.clear();
        assert!(G.register_sector(1));
        for i in 0..=MAX_BIG {
            assert_eq!(
                G.push(GridEntry {
                    ctx_id: 1,
                    portable_key: i as u64 + 1,
                    runtime_id: i as u64 + 1,
                    ancestors: [0; MAX_ANCESTORS],
                    world_tf: ident([(i as f32) * 500.0, 0.0, 0.0]),
                    lin_vel: [0.0; 4],
                    ang_vel: [0.0; 4],
                    radius: 300.0,
                    size_tier: i32::MAX,
                    is_ship: 0,
                    is_special: 0,
                }),
                PushResult::Inserted
            );
        }
        assert!(!G.finalize());
    }

    /// Compare-mode net avoidance direction and switch parsing behave as specified.
    #[test]
    fn compare_direction_and_switch_parsing() {
        assert_eq!(parse_mode(0, 0), 0);
        assert_eq!(parse_mode(1, b'0'), 0);
        assert_eq!(parse_mode(1, b'1'), 1);
        assert_eq!(parse_mode(1, b'2'), 2);
        assert_eq!(parse_mode(1, b'3'), 0);
        assert_eq!(parse_mode(2, b'1'), 0);

        let mut c1 = AvoidanceContact::default();
        c1.local_tf.pos = [200.0, 0.0, 0.0, 1.0];
        c1.radius = 25.0;
        let mut c2 = c1;
        c2.local_tf.pos = [200.0, 5.0, 0.0, 1.0]; // ~1.4 deg difference (< 5 deg)
        let d1 = net_avoidance_dir(&[c1], 25.0).unwrap();
        let d2 = net_avoidance_dir(&[c2], 25.0).unwrap();
        assert!(dot3([d1[0], d1[1], d1[2], 0.0], [d2[0], d2[1], d2[2], 0.0]) > COS_5_DEG);
    }

    /// Destroying a neighbor removes it on the next pass rebuild with zero stale cross-step state.
    #[test]
    fn grid_rebuild_drops_destroyed_neighbors_cleanly() {
        static G: PassGrid = PassGrid::new();
        G.clear();
        assert!(G.register_sector(2));
        assert_eq!(
            G.push(GridEntry {
                ctx_id: 2,
                portable_key: 1,
                runtime_id: 42,
                ancestors: [0; MAX_ANCESTORS],
                world_tf: ident([150.0, 0.0, 0.0]),
                lin_vel: [0.0; 4],
                ang_vel: [0.0; 4],
                radius: 25.0,
                size_tier: 0,
                is_ship: 1,
                is_special: 0,
            }),
            PushResult::Inserted
        );
        assert!(G.finalize());
        let q1 = G.query(2, 99, &ident([0.0, 0.0, 0.0]), [0.0; 4], 25.0, 2000.0, 0, false);
        assert_eq!(q1.count, 1);

        // Next pass: ship 42 destroyed -> absent from rebuild.
        G.clear();
        assert!(G.register_sector(2));
        assert!(G.finalize());
        let q2 = G.query(2, 99, &ident([0.0, 0.0, 0.0]), [0.0; 4], 25.0, 2000.0, 0, false);
        assert_eq!(q2.count, 0);
    }
}
