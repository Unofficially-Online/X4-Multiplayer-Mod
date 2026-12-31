//! A slot's ready batch run record by record in the probe's frame (C's apply part): where a claimed function is,
//! a record's answer folded into the batch's hash, a finished batch into the frame's receipt, and the next record:
//! a Lua record out to the Lua core, or a claimed call decoded, skipped for a reason every client sees the same, or
//! run (in the slot's faction scope and its own inventory scope where it must) with an access violation caught.
use core::sync::atomic::Ordering::SeqCst;

use x4::guard::{Filter, catch};
use x4::{Address, CText, Row};

use super::arguments_decode::{Marks, decode};
use super::c_api::{self, Claim, RecordReader, What};
use super::claims_refuse;
use super::plot_size;
use super::state::STATE;
use super::types::{
    ARGS, FLAG_AFTER, FLAG_REACH, FLAG_SCOPED, HASH_SEED, KIND_CALL, KIND_LUA, KIND_PLOT, PLAYER_PAINT,
    PLOT_BOX_BYTES, PLOT_XFORM_BYTES, RECORD_HEAD, RET_BOOL, RET_REASON, RET_STRUCT_REASON, RET_U64,
    RET_VOID, RX_IDLE, RX_LUA, RX_READY, SLOTS, SLOTS_INVENTORY_ARG, SLOTS_TASK6_PAINT,
};

/// The longest reason text of a row (C's `char text[48]` with its zero).
const REASON_TEXT: usize = 47;
/// The claim that commits a plan (UIBUILD_PLAN_CLAIM).
const PLAN_CLAIM: &core::ffi::CStr = c"SetConstructionSequenceFromConstructionMap";

/// A claimed function taking one float (C's uibuild_float1_fn).
type Float1Fn = extern "C" fn(u64, f32);
/// A claimed function called with twelve integer arguments (C's uibuild_call_fn).
type CallFn = extern "C" fn(u64, u64, u64, u64, u64, u64, u64, u64, u64, u64, u64, u64) -> u64;

/// What the step answers and which of the caller's places it fills.
pub struct Step {
    /// 1 ran or skipped, 2 a Lua record, 0 done, -1 stopped.
    pub answer: i32,
    /// The Lua record's ID, bytes and count, written when `lua_set`.
    pub lua: u32,
    /// The Lua record's bytes.
    pub payload: Address,
    /// Their count.
    pub length: u32,
    /// The Lua record's place was filled (C writes *lua, *payload, *length for every Lua record).
    pub lua_set: bool,
    /// Why it stopped (answer -1).
    pub why: CText,
    /// 1: the Lua core runs the record in the slot's faction scope.
    pub scope: i32,
}

impl Step {
    /// Nothing filled yet.
    const fn new(answer: i32) -> Step {
        Step { answer, lua: 0, payload: Address::NULL, length: 0, lua_set: false, why: CText::NULL, scope: 0 }
    }

    /// Not run (gate.ui_build_step's answer when it does not step).
    pub fn stopped() -> Step {
        Step::stop(c"ui_build_step")
    }

    /// Stopped with `why`.
    fn stop(why: &'static core::ffi::CStr) -> Step {
        Step { why: CText::of(why), ..Step::new(-1) }
    }
}

/// Where claim `claim`'s function is in X4 (the test seam's entry when bound).
pub fn entry_of(claim: u32) -> Address {
    match STATE.fns.get().entry {
        Some(entry) => c_api::entry_address(entry(claim)),
        None => c_api::guard_entry(claim),
    }
}

/// A record's answer and outcome into the batch hash of the received batch at `rx`.
pub fn fold(rx: Address, result: u64, ran: u32) {
    let mut bytes = [0u8; 9];
    bytes[..8].copy_from_slice(&result.to_le_bytes());
    bytes[8] = ran as u8;
    let x = c_api::rx_mut(rx);
    x.hash = c_api::fnv(&bytes, x.hash);
}

/// The batch at `rx` through: its hash into the frame's receipt of `tick`.
fn done(tick: u64, rx: Address) {
    if STATE.frame_tick.get() != tick {
        STATE.frame_tick.set(tick);
        STATE.frame_batches.set(0);
        STATE.frame_hash.set(0);
    }
    STATE.frame_batches.set(STATE.frame_batches.get().wrapping_add(1));
    let x = c_api::rx_mut(rx);
    STATE.frame_hash.set(c_api::fnv(&x.hash.to_le_bytes(), STATE.frame_hash.get() ^ HASH_SEED));
    x.state = RX_IDLE;
}

/// Record `record` of the batch at `rx` skipped: outcome 2 folded, counted.
fn skipped(rx: Address, record: usize) {
    c_api::rx_mut(rx).ran[record] = 2;
    fold(rx, 0, 2);
    STATE.records_skipped.fetch_add(1, SeqCst);
}

/// Check all the map's contiguous native ship sales before giving Lua the one payment.
/// The batch check already proved record bounds and claim indices. The frame keeps
/// the exact hulls claimed even if X4 updates their ownership later in the step.
fn check_sale(slot: u32, tick: u64, rx: Address, what: &What) -> Option<Step> {
    let (mut at, mut next) = {
        let x = c_api::rx_mut(rx);
        (x.at as usize, x.record as usize + 1)
    };
    let first = next;
    if STATE.sale_tick.get() != tick {
        STATE.sale_tick.set(tick);
        STATE.sale_count.set(0);
    }
    let mut count = STATE.sale_count.get();
    let mut skip = CText::NULL;
    loop {
        let x = c_api::rx_mut(rx);
        if next >= x.records as usize || x.buf[at] != KIND_CALL {
            break;
        }
        let h = &x.buf[at..at + RECORD_HEAD];
        let id = u32::from(h[1]);
        let claim = c_api::claim(id);
        if !claim.name.is(c"SellPlayerShip") {
            break;
        }
        let n = u32::from(h[3]) | u32::from(h[4]) << 8;
        let mut r = RecordReader::over(rx, at + RECORD_HEAD, n, true);
        let mut args = [0u64; ARGS];
        let mut marks = Marks::NONE;
        if decode(c_api::claim_spec(id), &mut r, next as u32, &mut args, &mut marks) < 0 {
            c_api::rx_mut(rx).state = RX_IDLE;
            return Some(Step::stop(if r.why.is_null() { c"ui_ref_mismatch" } else { c"ui_build_record" }));
        }
        let scoped = STATE.factions.get() != 0 && slot >= 2;
        let object =
            if marks.gone == 0 && args[0] != 0 { c_api::component_of(args[0]) } else { Address::NULL };
        if STATE.sale_ships.with_mut(|ships| ships[..count].contains(&args[0])) {
            skip = CText::of(c"already_sold");
        } else if count >= SLOTS * super::types::RECORDS_CAP {
            skip = CText::of(c"sale_limit");
        } else if object.is_null() || args[1] == 0 || c_api::component_of(args[1]).is_null() {
            skip = CText::of(c"gone");
        } else if scoped && c_api::trade_wanted() == 0 {
            skip = CText::of(c"needs_trade");
        } else if claims_refuse::other_ship(claim, &args, slot) {
            skip = CText::of(c"other_slot_ship");
        } else {
            let own = if scoped { c_api::slot_faction(slot) } else { c_api::player_faction() };
            if own.is_null() || c_api::owner_of(object) != own {
                skip = CText::of(c"owner");
            } else {
                STATE.sale_ships.set_at(count, args[0]);
                count += 1;
            }
        }
        at += RECORD_HEAD + n as usize;
        next += 1;
    }
    if next == first {
        return None;
    }
    if skip.is_null() {
        STATE.sale_end.set_at(slot as usize - 1, next);
        return None;
    }
    for i in first - 1..next {
        c_api::rx_mut(rx).results[i] = 0;
        skipped(rx, i);
    }
    let x = c_api::rx_mut(rx);
    x.record = next as u32;
    x.at = at as u32;
    what.row().word("SellPlayerShip").ctext("skipped", skip);
    Some(Step::new(1))
}

/// The next record of slot `slot`'s ready batch at tick `tick`; its row into `what` where C writes one.
pub fn step(slot: u32, tick: u64, what: &What) -> Step {
    if !(1..=SLOTS as u32).contains(&slot)
        || c_api::rx_mut(c_api::rx_address(slot as usize - 1)).state != RX_READY
    {
        return Step::stop(c"ui_build_step");
    }
    let rx = c_api::rx_address(slot as usize - 1);
    let x = c_api::rx_mut(rx);
    if x.record >= x.records {
        what.row().word("batch").uint("seq", u32::from(x.seq)).uint("records", x.records);
        done(tick, rx);
        return Step::new(0);
    }
    let at = x.at as usize;
    let head = &x.buf[at..at + RECORD_HEAD];
    let (kind, id, flags) = (head[0], u32::from(head[1]), u32::from(head[2]));
    let n = u32::from(head[3]) | u32::from(head[4]) << 8;
    let record = x.record as usize;
    let data = at + RECORD_HEAD;
    x.at += RECORD_HEAD as u32 + n;
    if record == 0 || kind == KIND_LUA {
        STATE.sale_end.set_at(slot as usize - 1, 0);
    }
    if kind == KIND_LUA {
        if id == 2
            && let Some(step) = check_sale(slot, tick, rx, what)
        {
            return step;
        }
        let x = c_api::rx_mut(rx);
        let mut step =
            Step { lua: id, payload: c_api::buf_address(rx, data), length: n, lua_set: true, ..Step::new(2) };
        x.state = RX_LUA;
        if STATE.factions.get() != 0 && slot >= 2 {
            if id == 3 {
                // SetComponentName enforces ownership via K.other_ship and needs no faction swap
                return step;
            }
            if flags & FLAG_SCOPED != 0 && (id <= 2 || id == 4) && c_api::trade_wanted() != 0 {
                // the slot's faction pays, or signals shipyard hull repairs in its faction scope
                step.scope = 1;
                return step;
            }
            // refused at capture; a client that sent one anyway: skipped everywhere
            x.state = RX_READY;
            skipped(rx, record);
            let x = c_api::rx_mut(rx);
            x.record += 1;
            what.row().word("lua").append_uint(id).text("skipped", "factions");
            step.answer = 1;
        }
        return step;
    }
    if kind == KIND_PLOT {
        return plot_run(slot, record, rx, data, n, what);
    }
    let claim = c_api::claim(id);
    let mut a = [0u64; ARGS];
    let mut marks = Marks::NONE;
    STATE.arena_used.set(0);
    let mut r = RecordReader::over(rx, data, n, true);
    if decode(c_api::claim_spec(id), &mut r, record as u32, &mut a, &mut marks) < 0 {
        x.state = RX_IDLE;
        return Step::stop(if r.why.is_null() { c"ui_ref_mismatch" } else { c"ui_build_record" });
    }
    if flags & FLAG_REACH != 0 && slot == c_api::capture_slot() {
        plot_size::landed(a[0], c_api::tick());
    }
    call_run(slot, id, claim, flags, record, &a, &marks, rx, what)
}

/// The halves to reach in the arguments `a` become what X4 has to add; true when there is nothing to add.
fn plot_reached(a: &[u64; ARGS]) -> bool {
    let Some(stands) = super::calls_capture::plot_stands(a[0]) else { return true };
    let at = |n: usize| Address::new(a[1 + n / 3] as usize).offset(4 * (n % 3));
    let change = plot_size::reach(&core::array::from_fn(|n| at(n).load_plain::<f32>()), &stands);
    for (n, half) in change.iter().enumerate() {
        at(n).store_plain(*half);
    }
    change == [0.0; 6]
}

/// A native HoloMap build-plot move record decoded, skipped or run; its row into `what`.
fn plot_run(slot: u32, record: usize, rx: Address, data: usize, n: u32, what: &What) -> Step {
    STATE.arena_used.set(0);
    let mut r = RecordReader::over(rx, data, n, true);
    let mut gone = 0;
    let (a1, station_id) = super::record_read::component(&mut r, record as u32, &mut gone);
    let (a2, sector_id) =
        if a1 < 0 { (a1, 0) } else { super::record_read::component(&mut r, record as u32, &mut gone) };
    if a1 < 0 || a2 < 0 {
        c_api::rx_mut(rx).state = RX_IDLE;
        return Step::stop(if r.why.is_null() { c"ui_ref_mismatch" } else { c"ui_build_record" });
    }
    let mut plot_box = [0u8; PLOT_BOX_BYTES];
    let mut transform = [0u8; PLOT_XFORM_BYTES];
    super::record_read::bytes(&mut r, Some(&mut plot_box), PLOT_BOX_BYTES as u32);
    super::record_read::bytes(&mut r, Some(&mut transform), PLOT_XFORM_BYTES as u32);
    if !r.why.is_null() || r.at != n {
        c_api::rx_mut(rx).state = RX_IDLE;
        return Step::stop(c"ui_build_record");
    }
    let mut scoped = STATE.factions.get() != 0 && slot >= 2;
    let mut skip = CText::NULL;
    if scoped && c_api::trade_wanted() == 0 {
        skip = CText::of(c"needs_trade");
    } else if gone == 1 || station_id == 0 || sector_id == 0 {
        skip = CText::of(c"gone");
    } else if gone == 2 {
        skip = CText::of(c"depends");
    } else {
        let object = c_api::component_of(station_id);
        let own = if scoped { c_api::slot_faction(slot) } else { c_api::player_faction() };
        if object.is_null() || c_api::component_of(sector_id).is_null() {
            skip = CText::of(c"gone");
        } else if own.is_null() || c_api::owner_of(object) != own {
            skip = CText::of(c"owner");
        }
    }
    if skip.is_null() && scoped {
        let entered = c_api::scope_enter(slot);
        if entered < 0 {
            skip = CText::of(c"scope");
        } else if entered == 0 {
            scoped = false;
        }
    }
    c_api::rx_mut(rx).record += 1;
    if !skip.is_null() {
        skipped(rx, record);
        what.row().word("MoveBuildPlot").ctext("skipped", skip);
        return Step::new(1);
    }
    let fault = catch(Filter::AccessViolation, || {
        c_api::plot_run(station_id, sector_id, plot_box.as_ptr(), transform.as_ptr());
    })
    .is_err();
    if scoped && c_api::scope_leave() == 0 && !fault {
        return Step::stop(c"ui_trade_scope");
    }
    if fault {
        return Step::stop(c"ui_fault");
    }
    let x = c_api::rx_mut(rx);
    x.results[record] = 1;
    x.ran[record] = 1;
    fold(rx, 1, 1);
    STATE.records_ran.fetch_add(1, SeqCst);
    c_api::command_note(slot, station_id);
    what.row().word("MoveBuildPlot");
    Step::new(1)
}

/// The decoded call of record `record` (claim `id`) skipped or run; its row into `what`.
#[allow(clippy::too_many_arguments)]
fn call_run(
    slot: u32,
    id: u32,
    claim: &Claim,
    flags: u32,
    record: usize,
    a: &[u64; ARGS],
    marks: &Marks,
    rx: Address,
    what: &What,
) -> Step {
    let plan = claim.name.is(PLAN_CLAIM);
    let mut scoped = STATE.factions.get() != 0 && slot >= 2;
    let argument = if claim.slots == SLOTS_INVENTORY_ARG || claim.slots == SLOTS_TASK6_PAINT {
        a[usize::from(claim.arg)]
    } else {
        0
    };
    let mut skip = CText::NULL;
    // the skip reasons in C's order: the slot's refusal (its why), gone, depends, another slot's ship, the AFTER
    // condition, ReserveBuildPlot's faction
    if !claims_refuse::slot_refusal(claim, slot, argument, &mut skip) {
        if marks.gone == 1 {
            skip = CText::of(c"gone");
        } else if marks.gone == 2 {
            skip = CText::of(c"depends");
        } else if claims_refuse::other_ship(claim, a, slot) {
            skip = CText::of(c"other_slot_ship");
        } else if let Some(why) = claims_refuse::unit_refused(claim, a[0], slot) {
            skip = CText::of(why);
        } else if claim.name.is(c"SellPlayerShip")
            && (record >= STATE.sale_end.at(slot as usize - 1) || c_api::rx_mut(rx).ran[record - 1] != 1)
        {
            skip = CText::of(c"unpaid");
        } else if flags & FLAG_AFTER != 0 && !after_ran(rx, record) {
            skip = CText::of(c"condition");
        } else if claim.name.is(c"ReserveBuildPlot") && !plot_faction_ok(slot, scoped, a[1]) {
            // the plot's faction: "player", in factions mode slot k's own
            skip = CText::of(c"faction");
        }
    }
    // Factions mode, slots 2+: the call runs with X4's player faction = the slot's (the trade family's scope).
    if skip.is_null() && scoped {
        let entered = c_api::scope_enter(slot);
        if entered < 0 {
            skip = CText::of(c"scope");
        } else if entered == 0 {
            scoped = false;
        }
    }
    c_api::rx_mut(rx).record += 1;
    if !skip.is_null() {
        skipped(rx, record);
        if plan {
            STATE.plan_skipped.fetch_add(1, SeqCst);
        }
        what.row().word_ctext(claim.name).ctext("skipped", skip);
        return Step::new(1);
    }
    if claim.name.is(c"SellPlayerShip") {
        let count = STATE.sale_count.get();
        STATE.sale_ships.set_at(count, a[0]);
        STATE.sale_count.set(count + 1);
    }
    // The plot's size and centre as they are now: the menu read them before its ExtendBuildPlot ran.
    let fns = STATE.fns.get();
    if claim.name.is(c"PayBuildPlotSize")
        && flags & FLAG_AFTER != 0
        && let (Some(size), Some(center)) = (fns.plot_size, fns.plot_center)
    {
        c_api::coord_call(size, a[1], a[0]);
        c_api::coord_call(center, a[2], a[0]);
    }
    // A plot that has the asked size already: X4 has nothing to add.
    let reached = flags & FLAG_REACH != 0 && plot_reached(a);
    let entry = if plan { Address::NULL } else { entry_of(id) };
    let mut plan_skip = CText::NULL;
    let mut plan_ran = 0;
    // An inventory mod (or build task with a paintmod) of slots 2+: X4's "the player" is the slot's own for the
    // call. A scope that cannot be entered stops the replay: the record never runs on slot 1's inventory on some
    // clients. For AddBuildTask6 with paint, also mirror slot k's active default paint theme into slot k's player
    // entity (+0x6bb8) so X4's free-default-paint check matches slot k's theme.
    let own = slot >= 2 && claims_refuse::inventory_claim(claim, argument);
    let task6_paint = own && claim.slots == SLOTS_TASK6_PAINT;
    let p1 = if task6_paint { c_api::player_object() } else { Address::NULL };
    let paint_theme = if task6_paint {
        c_api::slot_paint_theme(slot).unwrap_or_else(|| {
            if !p1.is_null() {
                p1.offset(PLAYER_PAINT).read::<Address>().unwrap_or(Address::NULL)
            } else {
                Address::NULL
            }
        })
    } else {
        Address::NULL
    };
    if own {
        let entered = match STATE.own_enter.get() {
            Some(enter) => enter(slot),
            None => c_api::call_enter(slot),
        };
        if entered == 0 {
            if scoped {
                let _ = c_api::scope_leave();
            }
            return Step::stop(c"ui_build_inventory_scope");
        }
        STATE.own_scopes.fetch_add(1, SeqCst);
    }
    let (pk, saved_paint_theme, paint_swapped) = if task6_paint {
        let pk = c_api::player_object();
        if !pk.is_null() && pk != p1 {
            if let Some(saved) = pk.offset(PLAYER_PAINT).read::<Address>() {
                pk.offset(PLAYER_PAINT).store_plain(paint_theme);
                (pk, saved, true)
            } else {
                (Address::NULL, Address::NULL, false)
            }
        } else {
            (Address::NULL, Address::NULL, false)
        }
    } else {
        (Address::NULL, Address::NULL, false)
    };
    let float_call = c_api::claim_spec(id).contains(&b'f');
    let expected = if plan || reached { 0 } else { c_api::expect_push(slot, claim.name) };
    let ran = catch(Filter::AccessViolation, || {
        if reached {
            Some(1)
        } else if plan {
            // X4's commit path with the carried plan
            Some(c_api::plan_apply(slot, a[0], &mut plan_skip, &mut plan_ran))
        } else if float_call {
            let call = entry.as_c_fn::<Float1Fn>()?;
            call(a[0], f32::from_bits(marks.float_bits.unwrap_or(0)));
            Some(0)
        } else {
            let call = entry.as_c_fn::<CallFn>()?;
            Some(call(a[0], a[1], a[2], a[3], a[4], a[5], a[6], a[7], a[8], a[9], a[10], a[11]))
        }
    });
    if paint_swapped {
        pk.offset(PLAYER_PAINT).store_plain(saved_paint_theme);
    }
    // a NULL entry is C's call through NULL: an access violation the __except takes
    let (result, fault) = match ran {
        Ok(Some(result)) => (result, false),
        Ok(None) | Err(_) => (0, true),
    };
    if expected != 0 && (fault || result & 0xff == 0) {
        c_api::expect_cancel(expected);
    }
    if own {
        let left = match STATE.own_leave.get() {
            Some(leave) => leave(slot),
            None => c_api::call_leave(slot),
        };
        if left == 0 && !fault {
            if scoped {
                let _ = c_api::scope_leave();
            }
            return Step::stop(c"ui_build_inventory_scope");
        }
    }
    if scoped && c_api::scope_leave() == 0 && !fault {
        return Step::stop(c"ui_trade_scope");
    }
    if fault {
        return Step::stop(c"ui_fault");
    }
    if plan {
        return plan_row(claim, record, result, plan_ran != 0, plan_skip, a[0], rx, what);
    }
    let (value, reason) = answer_of(claim.ret, result, a[0]);
    let x = c_api::rx_mut(rx);
    x.results[record] = value;
    x.ran[record] = 1;
    fold(rx, receipt_value(claim.pred, value), 1);
    STATE.records_ran.fetch_add(1, SeqCst);
    for (&kind, &runtime) in c_api::claim_spec(id).iter().zip(a) {
        if matches!(kind, b'I' | b'i') {
            c_api::command_note(slot, runtime);
        }
    }
    let mut text = [0u8; REASON_TEXT];
    let length = reason.map_or(0, |reason| {
        for (out, &byte) in text.iter_mut().zip(reason) {
            *out = if byte == b' ' || byte == b',' { b'_' } else { byte };
        }
        reason.len()
    });
    let mut row = what.row();
    if claim.ret == RET_REASON || claim.ret == RET_STRUCT_REASON {
        row.key_join_ctext(claim.name, "");
        if length != 0 {
            row.append_chars(&text[..length]);
        } else {
            row.append_text("ok");
        }
    } else if claim.ret == RET_VOID {
        row.word_ctext(claim.name);
    } else {
        row.key_join_ctext(claim.name, "").append_u64(value);
    }
    Step::new(1)
}

/// The record before `record` ran and answered nonzero (an AFTER record runs only then).
fn after_ran(rx: Address, record: usize) -> bool {
    let x = c_api::rx_mut(rx);
    record != 0 && x.ran[record - 1] == 1 && x.results[record - 1] != 0
}

/// ReserveBuildPlot's faction argument at `given` is the slot's ("player", or in factions mode slot k's own ID).
fn plot_faction_ok(slot: u32, scoped: bool, given: u64) -> bool {
    let mut own = [0u8; 64];
    let want: &[u8] = if scoped {
        let id = STATE.faction_id.load()[slot as usize - 1];
        let length = id.iter().position(|&c| c == 0).unwrap_or(id.len());
        for (out, &c) in own.iter_mut().zip(&id[..length]) {
            *out = c as u8;
        }
        &own[..length]
    } else {
        b"player"
    };
    !want.is_empty() && c_api::text_at(given).is_some_and(|given| given == want)
}

/// A plan commit's outcome (ui_construct's apply) and its row.
#[allow(clippy::too_many_arguments)]
fn plan_row(
    claim: &Claim,
    record: usize,
    result: u64,
    ran: bool,
    skip: CText,
    station: u64,
    rx: Address,
    what: &What,
) -> Step {
    if !ran {
        skipped(rx, record);
        STATE.plan_skipped.fetch_add(1, SeqCst);
        let skip = if skip.is_null() { CText::of(c"plan") } else { skip };
        what.row().word_ctext(claim.name).ctext("skipped", skip);
        return Step::new(1);
    }
    let x = c_api::rx_mut(rx);
    x.results[record] = result;
    x.ran[record] = 1;
    fold(rx, result, 1);
    STATE.records_ran.fetch_add(1, SeqCst);
    // the station and the base the plan was made against: the open station menu reloads the plan once the
    // planned sequence is no longer that base (native_gate_ui_build_core.lua K.plan_settle; X4's build storage
    // script takes the new build task over at its next turn, not at this commit)
    let mut row: Row<'static> = what.row();
    row.word_ctext(claim.name)
        .uint("task", u32::from(result != 0))
        .hex64("plan", result)
        .hex64("base", c_api::plan_base())
        .u64("station", station);
    Step::new(1)
}

/// A call's answer by its kind: (the value folded, the reason text). BOOL: the low byte; REASON: 1 for an empty
/// reason; STRUCT_REASON: the reason is the first 8 bytes of the hidden struct at `hidden`.
fn answer_of(ret: u8, result: u64, hidden: u64) -> (u64, Option<&'static [u8]>) {
    match ret {
        RET_BOOL => (result & 0xff, None),
        RET_U64 => (result, None),
        RET_REASON => reason_answer(result),
        RET_STRUCT_REASON => reason_answer(c_api::load_u64(hidden)),
        _ => (1, None),
    }
}

/// A reason pointer's answer: 1 for an empty reason, 0 otherwise (NULL too), with its text (at most REASON_TEXT).
fn reason_answer(reason: u64) -> (u64, Option<&'static [u8]>) {
    let text = c_api::reason_text(reason, REASON_TEXT);
    (u64::from(text.is_some_and(<[u8]>::is_empty)), text)
}

/// Task IDs depend on earlier allocations in this process. Retain the local ID for transfers in the batch
/// and fold only the success bit into the shared receipt.
fn receipt_value(prediction: u8, value: u64) -> u64 {
    if prediction == super::types::PRED_TOKEN { u64::from(value != 0) } else { value }
}

/// Distinct local handles can represent the same successful batch.
#[cfg(test)]
mod tests {
    use super::super::types::PRED_TOKEN;
    use super::receipt_value;

    /// Preserve failure and ordinary return values while normalizing successful task creation.
    #[test]
    fn task_receipt() {
        assert_eq!(receipt_value(PRED_TOKEN, 548648), receipt_value(PRED_TOKEN, 537644));
        assert_eq!(receipt_value(PRED_TOKEN, 1), 1);
        assert_eq!(receipt_value(PRED_TOKEN, 0), 0);
        assert_eq!(receipt_value(0, 537644), 537644);
    }
}
