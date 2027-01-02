//! A claimed call or a Lua record into the open batch (C's uibuild_writer_start, uibuild_append,
//! uibuild_claim_decide, uibuild_add_lua): in a local phase the guard hands this family its claimed calls; a call
//! the slot rules refuse gets a neutral answer, an accepted one becomes a record of the open batch and the menu
//! gets the predicted answer (true, X4's own check-only answer, or a token for a build task). A batch that is full
//! goes out first.
use core::ffi::c_char;
use core::sync::atomic::Ordering::SeqCst;

use x4::{Address, CText};

use super::arguments_encode::encode;
use super::batch_flush::flush;
use super::c_api::{self, Claim, Writer};
use super::claims_refuse::{other_ship, slot_refusal};
use super::plot_size::{self, Halves};
use super::refusal_note::note;
use super::state::STATE;
use super::types::{
    ARGS, BATCH_MAX, FAMILY_BUILD, FLAG_AFTER, FLAG_REACH, FLAG_SCOPED, GUARD_MAX, HEAD, KIND_CALL, KIND_LUA,
    KIND_PLOT, LUA_MAX, PLOT_BOX_BYTES, PLOT_XFORM_BYTES, PRED_CHECK, PRED_TOKEN, PRED_TRUE, RECORD_HEAD,
    RECORDS_MAX, RET_REASON, RET_STRUCT_REASON, SLOTS_INVENTORY_ARG, SLOTS_TASK6_PAINT, TOKEN,
};

/// The claim that commits a plan (UIBUILD_PLAN_CLAIM).
const PLAN_CLAIM: &core::ffi::CStr = c"SetConstructionSequenceFromConstructionMap";
/// The text a refused reason-answering call gives the menu.
const REFUSED: &core::ffi::CStr = c"x4lan_refused";
/// A ship order's payment: its order (tag, record) and the money (u64) (UIBUILD_PAYMENT).
const PAYMENT: usize = 10;
/// The hidden struct's bytes C clears when the guard's entry does not say (a reason struct).
const STRUCT_REASON_BYTES: usize = 24;

/// `w` fresh on the record buffer, with the open batch's string literals as its pool.
pub fn writer_start(w: &mut Writer) {
    w.aim();
    w.n = 0;
    w.capacity = (BATCH_MAX - HEAD - RECORD_HEAD) as u32;
    w.why = CText::NULL;
    let strings = STATE.open_strings.get();
    w.strings = strings;
    STATE.open_string_at.with_mut(|at| {
        w.string_at[..strings as usize].copy_from_slice(&at[..strings as usize]);
    });
    let length = STATE.open_pool_length.get() as usize;
    STATE.open_pool.with_mut(|open| {
        for (to, &from) in w.pool()[..length].iter_mut().zip(&open[..length]) {
            *to = from as u8;
        }
    });
    w.pool_length = length as u32;
}

/// A whole record (`kind`, `id`, `flags`, `length` bytes at `payload`; the literals of `strings`) into the open
/// batch: 1 in, -1 no room in the open batch (flush and retry), 0 it can never fit.
pub fn append(
    kind: u32,
    id: u32,
    flags: u32,
    payload: Address,
    length: u32,
    strings: Option<&Writer>,
) -> i32 {
    if STATE.open_sale.get().pending()
        && (kind != u32::from(KIND_CALL) || !c_api::claim(id).name.is(c"SellPlayerShip"))
    {
        return -1; // Close the selection first. Unrelated records keep their own batch.
    }
    let room = BATCH_MAX - HEAD;
    let length = length as usize;
    if RECORD_HEAD + length > room {
        return 0;
    }
    let records = STATE.open_records.get() as usize;
    let at = STATE.open_length.get() as usize;
    if records >= RECORDS_MAX || at + RECORD_HEAD + length > room {
        return -1;
    }
    // A ship's order leaves room for its payment, the menu's next call: a payment names its order by the place in
    // this batch, so behind a flush it is refused and the order stands unpaid.
    if kind == u32::from(KIND_CALL)
        && c_api::claim(id).pred == PRED_TOKEN
        && records != 0
        && (records + 1 >= RECORDS_MAX || at + RECORD_HEAD + length + RECORD_HEAD + PAYMENT > room)
    {
        return -1;
    }
    let data = c_api::bytes_at(payload, length);
    STATE.open.with_mut(|open| {
        let r = &mut open[at..at + RECORD_HEAD + length];
        r[0] = kind as u8;
        r[1] = id as u8;
        r[2] = flags as u8;
        r[3] = length as u8;
        r[4] = (length >> 8) as u8;
        r[RECORD_HEAD..].copy_from_slice(data);
    });
    STATE.open_length.set((at + RECORD_HEAD + length) as u32);
    STATE.open_claim.set_at(records, if kind == u32::from(KIND_CALL) { id.wrapping_add(1) as u8 } else { 0 });
    STATE.tokens.set_at(records, 0);
    STATE.open_records.set(records as u32 + 1);
    if let Some(w) = strings {
        let length = w.pool_length as usize;
        let pool = w.pool_view(length);
        STATE.open_pool.with_mut(|open| {
            for (to, &from) in open[..length].iter_mut().zip(pool) {
                *to = from as c_char;
            }
        });
        STATE.open_pool_length.set(w.pool_length);
        let n = w.strings as usize;
        STATE.open_string_at.with_mut(|at| at[..n].copy_from_slice(&w.string_at[..n]));
        STATE.open_strings.set(w.strings);
    }
    1
}

/// The neutral answer of `claim` (guard index `index`) for the menu: 0; a reason call's "x4lan_refused"; a reason
/// struct's hidden struct (argument 0) cleared with "x4lan_refused" as its text.
fn neutral_of(claim: &Claim, index: u32, frame: Address) -> u64 {
    if claim.ret == RET_REASON {
        return REFUSED.as_ptr() as u64;
    }
    if claim.ret != RET_STRUCT_REASON {
        return 0;
    }
    let out = c_api::arg(frame, 0);
    if out != 0 {
        let size = match c_api::guard_size(index) {
            0 => STRUCT_REASON_BYTES,
            size => size as usize,
        };
        c_api::struct_reason_out(Address::new(out as usize), size, REFUSED.as_ptr() as u64);
    }
    out
}

/// The guard's arguments in `frame`, all ARGS of them.
fn arguments(frame: Address) -> [u64; ARGS] {
    core::array::from_fn(|i| c_api::arg(frame, i))
}

/// The resize of `station`'s plot just written to `w` as a wish: the halves to reach stand in the record in the place
/// of the additions. They, and the plot as it stands; None: it goes out as X4's own call (one that allows no smaller
/// plot is no slider's).
fn plot_wish(station: u64, w: &mut Writer) -> Option<(Halves, Halves)> {
    let end = (w.n as usize).checked_sub(1)?;
    let from = end.checked_sub(size_of::<Halves>())?;
    let stands = plot_stands(station)?;
    let bytes = w.bytes();
    if bytes[end] == 0 {
        return None;
    }
    let mut change = [0.0; 6];
    for (half, bytes) in change.iter_mut().zip(bytes[from..end].chunks_exact(4)) {
        *half = f32::from_le_bytes(bytes.try_into().ok()?);
    }
    let want = plot_size::ask(station, &change, &stands, c_api::tick());
    for (bytes, half) in bytes[from..end].chunks_exact_mut(4).zip(want) {
        bytes.copy_from_slice(&half.to_le_bytes());
    }
    Some((want, stands))
}

/// The halves of `station`'s plot as it stands; None before X4's two functions are bound.
pub fn plot_stands(station: u64) -> Option<Halves> {
    let fns = STATE.fns.get();
    let (mut size, mut center) = ([0.0_f32; 3], [0.0_f32; 3]);
    c_api::coord_call(fns.plot_size?, size.as_mut_ptr() as u64, station);
    c_api::coord_call(fns.plot_center?, center.as_mut_ptr() as u64, station);
    Some(core::array::from_fn(|n| {
        let (half, off) = (size[n % 3] * 0.5, center[n % 3]);
        if n < 3 { half + off } else { half - off }
    }))
}

/// The claimed call at guard index `index` with its arguments in `frame`, in a local phase (the guard's rule):
/// Some(the menu's answer) when this family handled it, None when the guard decides.
pub fn claim_decide(index: u32, frame: Address) -> Option<u64> {
    let claim_ref =
        if (index as usize) < GUARD_MAX { STATE.claim_at.at(index as usize) } else { c_api::NO_CLAIM };
    let claim = c_api::claim_of(claim_ref)?;
    if STATE.armed.get() == 0 || c_api::families() & claim.family == 0 {
        return None;
    }
    let neutral = neutral_of(claim, index, frame);
    let refuse = |why: CText| {
        note(claim.name, why);
        Some(neutral)
    };
    let sale = claim.name.is(c"SellPlayerShip");
    if sale {
        let mut quote = STATE.open_sale.get();
        let matched = quote.take(c_api::arg(frame, 0), c_api::arg(frame, 1));
        STATE.open_sale.set(quote);
        if !matched {
            return refuse(CText::of(c"unquoted_ship"));
        }
    }
    let slot = c_api::capture_slot();
    let argument = if claim.slots == SLOTS_INVENTORY_ARG || claim.slots == SLOTS_TASK6_PAINT {
        c_api::arg(frame, usize::from(claim.arg))
    } else {
        0
    };
    let mut why = CText::NULL;
    if slot_refusal(claim, slot, argument, &mut why) {
        return refuse(why);
    }
    if other_ship(claim, &arguments(frame), slot) {
        return refuse(CText::of(c"other_slot_ship"));
    }
    // A plan only for a station of the slot's own faction (coop: the player faction; checked again at the apply).
    let plan = claim.name.is(PLAN_CLAIM);
    if plan {
        let object = c_api::component_of(c_api::arg(frame, 0));
        let own = if STATE.factions.get() != 0 && slot >= 2 {
            c_api::slot_faction(slot)
        } else {
            c_api::player_faction()
        };
        if object.is_null() || own.is_null() || c_api::owner_of(object) != own {
            return refuse(CText::of(if object.is_null() { c"unmapped" } else { c"owner" }));
        }
    }
    // What the menu reads at once, decided before anything is queued: X4's answer with the check-only flag set.
    let mut answer = neutral;
    if claim.pred == PRED_CHECK {
        let mut a = arguments(frame);
        let check_only = c_api::guard_check_only(index);
        let Some(flag) = usize::try_from(check_only).ok().filter(|&k| k < ARGS) else {
            return refuse(CText::of(c"checkonly"));
        };
        a[flag] = 1;
        answer = c_api::tramp_call(index, &a);
        STATE.checks.fetch_add(1, SeqCst);
    }
    let id = c_api::claim_index(claim);
    let mut w = Writer::unstarted();
    for attempt in 0..2 {
        writer_start(&mut w);
        if !encode(claim, frame, &mut w) {
            return refuse(w.why);
        }
        // a plot's size goes out as the size to reach, not as X4's addition to what the menu read
        let station = c_api::arg(frame, 0);
        let wish = if claim.name.is(c"ExtendBuildPlot") { plot_wish(station, &mut w) } else { None };
        let reach = if wish.is_some() { FLAG_REACH } else { 0 };
        let mut flags = 0;
        let records = STATE.open_records.get();
        if !claim.after.is_null() && records != 0 {
            let k = STATE.open_claim.at(records as usize - 1);
            if k != 0 && c_api::claim(u32::from(k) - 1).name.bytes() == claim.after.bytes() {
                flags |= FLAG_AFTER;
            }
        }
        let appended = append(u32::from(KIND_CALL), id, flags | reach, w.record(), w.n, Some(&w));
        if appended > 0 {
            if let Some((want, stands)) = &wish {
                plot_size::sent(station, want, stands, c_api::tick());
            }
            break;
        }
        if sale || appended == 0 || attempt != 0 || records == 0 {
            return refuse(CText::of(c"too_long"));
        }
        // the open batch is full: it goes out first, this call starts the next one (a reference into it is lost:
        // refuse)
        let _ = flush();
        let spec = claim.spec.bytes().expect("uibuild_claim spec");
        if spec.iter().any(|&l| l == b't' || l == b'B') || flags != 0 {
            return refuse(CText::of(c"split"));
        }
    }
    STATE.captured.fetch_add(1, SeqCst);
    if plan {
        STATE.plan_captured.fetch_add(1, SeqCst);
    }
    let record = STATE.open_records.get() - 1;
    Some(match claim.pred {
        PRED_TRUE => 1,
        PRED_CHECK => answer,
        PRED_TOKEN => {
            let token = TOKEN | u64::from(STATE.seq.get()) << 8 | u64::from(record);
            STATE.tokens.set_at(record as usize, token);
            token
        }
        _ => 0,
    })
}

/// Lua record `id` (`length` codec bytes at `payload`) into the open batch: true when in, else `why`. In factions
/// mode slots 2+ may rename (`id == 3`) and make scoped money/repair calls (`id <= 2 || id == 4`).
pub fn add_lua(id: u32, payload: Address, length: u32, scoped: bool, why: &mut CText) -> bool {
    if STATE.armed.get() == 0 || id == 0 || id > LUA_MAX || c_api::families() & c_api::lua_family(id) == 0 {
        *why = CText::of(c"family");
        return false;
    }
    if STATE.factions.get() != 0
        && c_api::capture_slot() >= 2
        && id != 3
        && !(scoped && (id <= 2 || id == 4) && c_api::trade_wanted() != 0)
    {
        *why = CText::of(c"factions");
        return false;
    }
    let flags = if scoped { FLAG_SCOPED } else { 0 };
    for attempt in 0..2 {
        let appended = append(u32::from(KIND_LUA), id, flags, payload, length, None);
        if appended > 0 {
            STATE.captured.fetch_add(1, SeqCst);
            return true;
        }
        if appended == 0 || attempt != 0 || STATE.open_records.get() == 0 {
            break;
        }
        let _ = flush();
    }
    *why = CText::of(c"too_long");
    false
}

/// A native HoloMap build-plot move (BuildPlotPlacementMapBehavior::apply_build_plot_placement) captured in a
/// local UI phase: station, target sector, plot box (48B) and sector-relative transform (64B) into the open batch.
pub fn capture_plot(station: u64, sector: u64, plot_box: Address, transform: Address) -> bool {
    if STATE.armed.get() == 0 || c_api::families() & FAMILY_BUILD == 0 {
        return false;
    }
    let name = CText::of(c"MoveBuildPlot");
    let slot = c_api::capture_slot();
    if STATE.factions.get() != 0 && slot >= 2 && c_api::trade_wanted() == 0 {
        note(name, CText::of(c"needs_trade"));
        return false;
    }
    let object = c_api::component_of(station);
    let own = if STATE.factions.get() != 0 && slot >= 2 {
        c_api::slot_faction(slot)
    } else {
        c_api::player_faction()
    };
    if object.is_null() || own.is_null() || c_api::owner_of(object) != own {
        note(name, CText::of(if object.is_null() { c"unmapped" } else { c"owner" }));
        return false;
    }
    if sector == 0 || c_api::component_of(sector).is_null() {
        note(name, CText::of(c"unmapped"));
        return false;
    }
    let box_bytes = c_api::bytes_at(plot_box, PLOT_BOX_BYTES);
    let xform_bytes = c_api::bytes_at(transform, PLOT_XFORM_BYTES);
    let mut w = Writer::unstarted();
    for attempt in 0..2 {
        writer_start(&mut w);
        super::record_write::component(&mut w, station, false);
        super::record_write::component(&mut w, sector, false);
        super::record_write::put(&mut w, box_bytes);
        super::record_write::put(&mut w, xform_bytes);
        if !w.why.is_null() {
            note(name, w.why);
            return false;
        }
        let appended = append(u32::from(KIND_PLOT), 0, 0, w.record(), w.n, Some(&w));
        if appended > 0 {
            STATE.captured.fetch_add(1, SeqCst);
            return true;
        }
        if appended == 0 || attempt != 0 || STATE.open_records.get() == 0 {
            break;
        }
        let _ = flush();
    }
    note(name, CText::of(c"too_long"));
    false
}
