//! The Agent's other state (session/join/join_world/agent.h): an object's navigation Agent; the AGCB, PEND, AGTT and
//! ARES savers, PEND's admission and the five orders; the T+1 probe (the linear models FLIGHT covers read again
//! after the step of T+1, and the steering / spline rows of gate.join_t1_row). Every X4 read goes through the join's
//! reader, PEND's write through the joiner's join_poke (kept C). The probe's lists and counts (join_t1, join_t1x:
//! the tests read them by name), every counter, capacity and switch,
//! the read selector (tests replace it) and AGTT's field offsets (the AGENT admission reads them) stay C, reached
//! by import.
use x4::Address;
use x4::CText;
use x4::Row;
use x4::c::*;
use x4::image;

use super::c_api::{self, Tables};
use super::flight_read;
use super::health_read::{NAV_VTABLE, read_in_place};
use super::records::*;
use super::shapes_flight::{FLIGHT_LINEAR, STEER_VTABLE};
use super::steer_capture::{STEER_CONTACT, STEER_CONTACTS};

/// The object's controller (C's JOIN_CONTROLLER).
pub const CONTROLLER: usize = 0x200;
/// The controller's Agent (a NavigationController's or a PlayerController's).
const CONTROLLER_AGENT: usize = 0x40;
/// U::PlayerController's vtable: a pilot slot ship's controller (C's PSLOT_VTABLE, players/slots/pilot_slots).
pub const PSLOT_VTABLE: u32 = x4::data::player_controller::global::VTABLE.rva;
/// The Agent's flight control model (C's JOIN_AGENT_MODEL).
pub const AGENT_MODEL: usize = 0xf10;
/// The Agent's motion solver, 0 when it never stepped a steering or spline model (C's JOIN_AGENT_SOLVER).
pub const AGENT_SOLVER: usize = 0xf80;
/// The Agent's command and probe block (C's JOIN_AGCB_AT).
pub const AGCB_AT: usize = 0x6e0;
/// native_gate_join_probe_roles: the obstacle probe's rays in one bank (C's JOIN_PROBE_COUNT).
pub const PROBE_COUNT: usize = 18;
/// One bank of probe vectors, 16 bytes a ray (C's JOIN_PROBE_BANK).
pub const PROBE_BANK: usize = PROBE_COUNT * 16;
/// The two banks of probe vectors in AGCB's block (C's JOIN_PROBE_VECTORS).
pub const PROBE_VECTORS: usize = 0x50;
/// The two banks' cached hit targets, runtime IDs (C's JOIN_PROBE_TARGET).
pub const PROBE_TARGET: usize = 0x3b0;
/// The two banks' target-relative positions (C's JOIN_PROBE_POINT).
pub const PROBE_POINT: usize = 0x3c0;
/// AGCB's bytes up to the first pathing vector, which NAV or PBNK restore by role (C's JOIN_PROBE_BYTES).
pub const PROBE_BYTES: usize = AGCB_BYTES - 16;
const _: () = assert!(
    PROBE_POINT + 32 == super::nav_capture::NAV_PROBE_DUE && AGCB_AT + PROBE_BYTES == 0xad0,
    "AGCB ends at the pathing banks"
);
/// A component's pending view cache flags (C's JOIN_PEND_AT).
pub const PEND_AT: usize = 0x1e0;
/// View 0's pose pointer; view 1's is one stride further (C's JOIN_PEND_VIEW_POSE).
pub const PEND_VIEW_POSE: usize = 0x108;
/// The stride from view 0's pose pointer to view 1's.
const VIEW_STRIDE: usize = 0x80;
/// The Agent's result banks (C's JOIN_ARES_AT).
pub const ARES_AT: usize = 0xe10;
/// U::Path::SplineFlightControlModel's vtable (C's JOIN_SPLINE_VTABLE).
pub const SPLINE_VTABLE: u32 = x4::data::spline_flight_control_model::global::VTABLE.rva;
/// The spline model's state word, 8: no route, it brakes (C's JOIN_SPLINE_STATE).
pub const SPLINE_STATE: usize = 0x218;
/// A linear model's last update time.
const LINEAR_LAST: usize = 0x88;
/// A linear model's leg start time.
const LINEAR_START: usize = 0x80;
/// A linear model's "SetState since its leg started" byte.
const LINEAR_PENDING: usize = 0x6d;
/// A linear model's target bytes (0x40 of them).
const LINEAR_TARGET: usize = 0x20;
/// The target bytes the probe compares.
pub const TARGET_BYTES: usize = 0x40;
/// The steering model's stamp.
const STEER_STAMP: usize = 0x88;
/// The steering model's wanted motion (32 bytes, the row's hex).
const STEER_WANT: usize = 0x1d0;
/// The solver's remaining time.
const SOLVER_REM: usize = 8;
/// The solver's sub-step count.
const SOLVER_SUBS: usize = 0x18;
/// The solver's clock.
const SOLVER_CLOCK: usize = 0x40;
/// One T+1 row's bytes (C's sizeof join_t1x.rows[0]).
const T1X_ROW: usize = 300;

/// An object's navigation Agent, NULL without one: a NavigationController's, or a pilot slot ship's (X4's
/// PlayerController or a slot's copy of it) (C's join_nav_agent).
pub fn nav_agent(object: Address) -> Address {
    let reader = c_api::reader();
    let Some(controller) = reader.read::<usize>(object.offset(CONTROLLER)).filter(|&c| c != 0) else {
        return Address::NULL;
    };
    let controller = Address::new(controller);
    let Some(vtable) = reader.read::<usize>(controller) else {
        return Address::NULL;
    };
    let vtable = c_api::canonical_vtable(vtable);
    if vtable != image::address(NAV_VTABLE).value() && vtable != image::address(PSLOT_VTABLE).value() {
        return Address::NULL;
    }
    reader.read::<usize>(controller.offset(CONTROLLER_AGENT)).map_or(Address::NULL, Address::new)
}

/// native_gate_join_probe_roles: the two probe banks swapped when the read selector is 1, which packs physical to
/// role order and unpacks role to physical order (C's join_probe_order).
pub fn probe_order(block: &mut [u8], read: u32) {
    if read == 0 {
        return;
    }
    for (at, stride) in [(PROBE_VECTORS, PROBE_BANK), (PROBE_TARGET, 8), (PROBE_POINT, 16)] {
        let (first, second) = block[at..at + 2 * stride].split_at_mut(stride);
        first.swap_with_slice(second);
    }
}

/// The two cached hit targets as portable keys (no `mine`) or this client's runtime IDs; zero stays no target, so
/// no raw runtime ID names an unrelated object on the other client (C's join_probe_targets).
pub fn probe_targets(block: &mut [u8], mine: Option<Tables>) {
    for i in 0..2 {
        let slot = &mut block[PROBE_TARGET + 8 * i..PROBE_TARGET + 8 * i + 8];
        let id = u64::from_ne_bytes(slot.try_into().expect("a target ID"));
        if id == 0 {
            continue;
        }
        let id = match mine {
            Some(mine) => c_api::runtime_of(mine, id),
            None => super::nav_capture::nav_key(id),
        };
        slot.copy_from_slice(&id.to_ne_bytes());
    }
}

/// AGCB's record of a controller's Agent (C's join_capture_agcb): true recorded or nothing to record, false out of
/// memory or, with native_gate_join_probe_roles, unreadable selectors (with C's note).
pub fn capture_agcb(t: Tables, controller: Address, portable: u64) -> bool {
    let reader = c_api::reader();
    let mut r = AgcbRecord { portable, block: [0; AGCB_BYTES] };
    let roles = c_api::probe_roles_on.get() != 0;
    let bytes = if roles { PROBE_BYTES } else { AGCB_BYTES };
    let agent = reader.read::<usize>(controller.offset(CONTROLLER_AGENT)).unwrap_or(0);
    let ok = agent != 0 && reader.read_into(Address::new(agent + AGCB_AT), &mut r.block[..bytes]);
    if ok && roles {
        let Some((read, _)) = super::route_capture::param_selectors() else {
            return c_api::note_text(c"agcb,check=selectors");
        };
        probe_order(&mut r.block, read);
        probe_targets(&mut r.block, None);
        t.add_flags(FLAG_PROBE_ROLES);
    }
    if ok && !t.push_agcb(&r) {
        return c_api::note_text(c"memory");
    }
    true
}

/// The saver: PEND's nonzero flags words of every identity with a portable ID, sorted by C's qsort and one per
/// portable ID (the first of equal ones) (C's join_capture_pend). A table that cannot grow ends it unsorted.
pub fn capture_pend(t: Tables) {
    let reader = c_api::reader();
    c_api::pend_capacity_reset();
    for i in 0..t.id_count() {
        let (runtime, portable) = t.id(i);
        let object = c_api::object(runtime);
        if object.is_null() || portable == 0 {
            continue;
        }
        let word = reader.read::<u32>(object.offset(PEND_AT)).unwrap_or(0);
        if word == 0 {
            continue;
        }
        if !t.push_pend(&PendRecord { portable, word, pad: 0 }) {
            return;
        }
    }
    if t.pend_mut().len() > 1 {
        t.sort_pend();
    }
    let pend = t.pend_mut();
    let (mut k, mut i) = (0usize, 0usize);
    while i < pend.len() {
        if k == 0 || pend[k - 1].portable != pend[i].portable {
            pend[k] = pend[i];
            k += 1;
        }
        i += 1;
    }
    t.set_pend_count(k as u32);
}

/// The session's PEND word of `portable` (a lower-bound search of the sorted records), 0 when it has none.
fn pend_word(pend: &[PendRecord], portable: u64) -> u32 {
    let at = pend.partition_point(|r| r.portable < portable);
    pend.get(at).filter(|r| r.portable == portable).map_or(0, |r| r.word)
}

/// The joiner (native_gate_join_pend): every component takes the session's PEND word, never one whose views lack
/// a pose (C's join_admit_pend); the counts written / equal / unposed / missing into C's (0 with the switch off).
pub fn admit_pend(s: Tables, mine: Tables) {
    let reader = c_api::reader();
    let (mut written, mut equal, mut unposed, mut missing) = (0u64, 0u64, 0u64, 0u64);
    if c_api::pend_on() {
        let pend = s.pend();
        for i in 0..mine.id_count() {
            let (runtime, portable) = mine.id(i);
            let object = c_api::object(runtime);
            if object.is_null() || portable == 0 {
                continue;
            }
            let Some(have) = reader.read::<u32>(object.offset(PEND_AT)) else {
                missing += 1;
                continue;
            };
            let want = pend_word(pend, portable);
            if have == want {
                equal += 1;
                continue;
            }
            let pose = |at: usize| reader.read::<usize>(object.offset(at)).filter(|&p| p != 0);
            if pose(PEND_VIEW_POSE).is_none() || pose(PEND_VIEW_POSE + VIEW_STRIDE).is_none() {
                unposed += 1;
                continue;
            }
            if c_api::poke(object.offset(PEND_AT), &want.to_ne_bytes()) != 0 {
                written += 1;
            } else {
                equal += 1;
            }
        }
    }
    c_api::pend_counts(written, equal, unposed, missing);
}

/// PEND records' order: by portable key (C's join_pend_cmp).
pub fn pend_order(a: &PendRecord, b: &PendRecord) -> i32 {
    a.portable.cmp(&b.portable) as i32
}

/// PBNK records' order: by portable key (C's join_pbnk_cmp).
pub fn pbnk_order(a: &PbnkRecord, b: &PbnkRecord) -> i32 {
    a.portable.cmp(&b.portable) as i32
}

/// AGCB records' order: by portable key (C's join_agcb_cmp).
pub fn agcb_order(a: &AgcbRecord, b: &AgcbRecord) -> i32 {
    a.portable.cmp(&b.portable) as i32
}

/// AGTT records' order: by portable key (C's join_agtt_cmp).
pub fn agtt_order(a: &AgttRecord, b: &AgttRecord) -> i32 {
    a.portable.cmp(&b.portable) as i32
}

/// ARES records' order: by portable key (C's join_ares_cmp).
pub fn ares_order(a: &AresRecord, b: &AresRecord) -> i32 {
    a.portable.cmp(&b.portable) as i32
}

/// ARES's saver (C's join_ares_push): result banks by role through the read selector, bank IDs portable. True also
/// when the selector is not 0 / 1 or a bank is unreadable (nothing pushed); false when the table cannot grow.
pub fn ares_push(t: Tables, agent: Address, portable: u64) -> bool {
    let reader = c_api::reader();
    let selector = c_api::read_selector();
    if selector > 1 {
        return true;
    }
    let mut r = AresRecord { portable, refs: [0; 2], flags: 0, reserved: 0, bank: [[0; ARES_BANK]; 2] };
    for role in 0..2 {
        let b = (if role == 0 { selector } else { 1 - selector }) as usize;
        if !reader.read_into(agent.offset(ARES_AT + ARES_BANK * b), &mut r.bank[role]) {
            return true;
        }
        let runtime = u64::from_ne_bytes(r.bank[role][..8].try_into().expect("8 bytes"));
        r.bank[role][..8].fill(0);
        if runtime != 0 {
            r.refs[role] = c_api::portable_key(runtime);
            if r.refs[role] == 0 {
                r.flags |= 1 << role;
            }
        }
    }
    t.push_ares(&r)
}

/// The saver: the AGTT record of the AGENT record just pushed, read from the same Agent (an unreadable field 0),
/// then its ARES record (C's join_agtt_push). False when a table cannot grow.
pub fn agtt_push(t: Tables, agent: Address, portable: u64) -> bool {
    let reader = c_api::reader();
    let mut r = AgttRecord { portable, v: [0; AGTT_FIELDS], fly: 0, flag: [0; AGTT_FLAGS] };
    for (k, v) in r.v.iter_mut().enumerate() {
        let at = c_api::agtt_at(k as u32) as usize;
        if at != 0 && !read_in_place(reader, agent.offset(at), v) {
            *v = 0;
        }
    }
    if !read_in_place(reader, agent.offset(c_api::AGTT_FLY_AT), &mut r.fly) {
        r.fly = 0;
    }
    for (k, flag) in r.flag[..AGTT_WAY].iter_mut().enumerate() {
        if !read_in_place(reader, agent.offset(c_api::agtt_flag_at(k)), flag) {
            *flag = 0;
        }
    }
    t.push_agtt(&r) && ares_push(t, agent, portable)
}

/// The probe's view of one linear model after T+1: (last update, leg start, pending byte, target), None when the
/// object, its Agent, its model or a field is missing or the model is not a linear one.
fn linear_model(runtime: u64) -> Option<(f64, f64, u8, [u8; TARGET_BYTES])> {
    let reader = c_api::reader();
    let object = c_api::object(runtime);
    let agent = if object.is_null() { Address::NULL } else { nav_agent(object) };
    if agent.is_null() {
        return None;
    }
    let model = Address::new(reader.read::<usize>(agent.offset(AGENT_MODEL)).filter(|&m| m != 0)?);
    if reader.read::<usize>(model)? != image::address(FLIGHT_LINEAR).value() {
        return None;
    }
    let last = reader.read::<f64>(model.offset(LINEAR_LAST))?;
    let start = reader.read::<f64>(model.offset(LINEAR_START))?;
    let pending = reader.read::<u8>(model.offset(LINEAR_PENDING))?;
    let mut target = [0; TARGET_BYTES];
    reader.read_into(model.offset(LINEAR_TARGET), &mut target).then_some((last, start, pending, target))
}

/// The steering and spline rows at the probe (C's join_t1x_probe): one row per listed Agent (what the model asked
/// for, its avoidance cache, the solver's clock), a field a failed read left partly written printed as C's.
fn t1x_probe() {
    let reader = c_api::reader();
    for i in 0..c_api::t1x_count() {
        let object = c_api::object(c_api::t1x_runtime(i));
        let agent = if object.is_null() { Address::NULL } else { nav_agent(object) };
        let (mut model, mut solver, mut vtable) = (0usize, 0usize, 0usize);
        let mut v = [0usize; 3];
        let (mut rem, mut clock, mut stamp, mut contacts, mut room) = (0u64, 0u64, 0u64, 0u64, 0u64);
        let (mut subs, mut state) = (0u32, 0u32);
        let mut want = [0u8; 32];
        let mut hex = [0u8; 65];
        hex[0] = b'-';
        if !agent.is_null()
            && (!read_in_place(reader, agent.offset(AGENT_MODEL), &mut model)
                || !read_in_place(reader, agent.offset(AGENT_SOLVER), &mut solver))
        {
            model = 0;
            solver = 0;
        }
        if model != 0 && !read_in_place(reader, Address::new(model), &mut vtable) {
            vtable = 0;
        }
        let solved = Address::new(solver);
        if solver != 0
            && (!read_in_place(reader, solved.offset(SOLVER_REM), &mut rem)
                || !read_in_place(reader, solved.offset(SOLVER_SUBS), &mut subs)
                || !read_in_place(reader, solved.offset(SOLVER_CLOCK), &mut clock))
        {
            solver = 0;
        }
        let in_image = vtable >= image::base() as usize;
        let kind = if in_image { image::rva900_of(Address::new(vtable)) as u32 } else { 0 };
        let model = Address::new(model);
        if kind == STEER_VTABLE {
            if !read_in_place(reader, model.offset(STEER_STAMP), &mut stamp) {
                stamp = 0;
            }
            let cache = model.offset(STEER_CONTACTS);
            if !flight_read::flight_vector(cache, STEER_CONTACT, &mut v, &mut contacts, &mut room) {
                contacts = 0;
            }
            if reader.read_into(model.offset(STEER_WANT), &mut want) {
                for (b, byte) in want.iter().enumerate() {
                    Row::begin(&mut hex[2 * b..2 * b + 3]).append_hex_digits(u32::from(*byte), 2);
                }
            }
        } else if kind == SPLINE_VTABLE && !read_in_place(reader, model.offset(SPLINE_STATE), &mut state) {
            state = 0;
        }
        let text = &hex[..hex.iter().position(|&c| c == 0).unwrap_or(hex.len())];
        let mut row = Row::begin(slice_mut(c_api::t1x_next_row().cast::<u8>(), T1X_ROW));
        row.append_text("id=").append_hex64(c_api::t1x_portable(i));
        row.append_text(" kind=").append_hex(kind);
        row.append_text(" solver=").append_int(i32::from(solver != 0));
        row.append_text(" rem=").append_hex64(rem);
        row.append_text(" subs=").append_uint(subs);
        row.append_text(" clock=").append_hex64(clock);
        row.append_text(" stamp=").append_hex64(stamp);
        row.append_text(" contacts=").append_u64(contacts);
        row.append_text(" state=").append_uint(state);
        row.append_text(" want=").append_chars(text);
    }
}

/// The T+1 probe, every step (C's join_t1_probe): at T+1 each listed linear model counted (probed / stepped / new
/// leg / pending / re-targeted / missing), then the steering rows; past T the list dropped, the probe disarmed.
pub fn t1_probe(completed: u64, now: f64) {
    if !c_api::t1_armed() || completed <= c_api::t1_tick() {
        return;
    }
    if completed == c_api::t1_tick().wrapping_add(1) {
        let mut n = T1Counts::default();
        for i in 0..c_api::t1_count() {
            let Some((last, start, pending, target)) = linear_model(c_api::t1_runtime(i)) else {
                n.missing += 1;
                continue;
            };
            n.probed += 1;
            if last == now {
                n.stepped += 1;
                if start == now {
                    n.newleg += 1;
                }
            }
            if pending != 0 {
                n.pending += 1;
            }
            if target[..] != *c_api::t1_target(i, TARGET_BYTES) {
                n.retarget += 1;
            }
        }
        c_api::t1_add_counts(&n);
        t1x_probe();
    }
    c_api::t1_drop();
}

/// The probe's counts of one T+1 step, added to C's join_t1.
#[derive(Default)]
pub struct T1Counts {
    /// Listed models read.
    pub probed: u64,
    /// Read models updated at T+1.
    pub stepped: u64,
    /// Updated models whose leg started at T+1.
    pub newleg: u64,
    /// Read models with a SetState since their leg started.
    pub pending: u64,
    /// Read models with another target than at T.
    pub retarget: u64,
    /// Listed models without an object, Agent, linear model or a readable field.
    pub missing: u64,
}

/// The maximum number of active solver rows on either side.
pub const T1X: u32 = 32;

/// The linear model's runtime ID and the target saved before the next step.
#[repr(C)]
pub struct T1Item {
    /// Owner's runtime ID.
    pub runtime: u64,
    /// The first target bytes, including the original padding.
    pub target: [u8; TARGET_BYTES],
}

/// Record an active steering or spline solver in encounter order, up to the fixed row limit.
pub fn t1x_add(runtime: u64, portable: u64) {
    let i = c_api::t1x_count();
    if i < T1X {
        c_api::t1x_set_runtime_c(i, runtime);
        c_api::t1x_set_portable_c(i, portable);
        c_api::t1x_publish_c(i + 1);
    }
}

/// Lua asks for a one-based row and gets the original buffer or NULL.
pub fn t1x_row(i: u32) -> CText {
    if i >= 1 && i <= c_api::t1x_rows_c() { c_api::t1x_row_c(i - 1) } else { CText::NULL }
}

/// Release the linear list before clearing both C-owned probe tables, including their old rows.
pub fn reset_probe() {
    c_api::t1_free_c();
    c_api::t1_clear_c();
    c_api::t1x_clear_c();
}

/// Copy the target before growing the list, including when the input aliases its old storage.
pub fn t1_add(runtime: u64, bytes: &[u8]) -> c_int {
    let mut target = [0; TARGET_BYTES];
    target.copy_from_slice(&bytes[..TARGET_BYTES]);
    c_api::push_t1_c(&T1Item { runtime, target })
}

/// Publish the step and linear count, then arm the probe if either list is populated.
pub fn arm_probe(tick: u64) {
    c_api::t1_set_tick_c(tick);
    c_api::t1_set_listed_c(c_api::t1_count());
    c_api::t1_set_armed_c(flag(c_api::t1_count() != 0 || c_api::t1x_count() != 0));
}
