//! The frame thread stages and resolves claims in C's ring. Join and the UI use the same storage.
//! C owns the arrays for the lifetime of the gate. Cell views keep every read and write in place.
use core::ffi::c_char;

use x4::Cell;
use x4::c::{c_int, flag, get, put, refer, slice, slice_mut};

use super::{claims_encode, claims_resolve, claims_stage, hits_measure, sections_encode, types};
use types::{
    CLAIM_BYTES, Claim, Outcome, Policy, Projectile, Section, SectionBytes, Sections, Staged, Target, World,
};

/// C's `input_sections`: a pointer and a length per section kind.
#[repr(C)]
pub struct CSections {
    /// The pilot section in the blob, or NULL.
    pub pilot: *const u8,
    /// The hits section in the blob, or NULL.
    pub hits: *const u8,
    /// The orders section in the blob, or NULL.
    pub orders: *const u8,
    /// The octree section in the blob, or NULL.
    pub octree: *const u8,
    /// The stock section in the blob, or NULL.
    pub stock: *const u8,
    /// The ui section in the blob, or NULL.
    pub ui: *const u8,
    /// The ffi section in the blob, or NULL.
    pub ffi: *const u8,
    /// The hybrid section in the blob, or NULL.
    pub hybrid: *const u8,
    /// The join section in the blob, or NULL.
    pub join: *const u8,
    /// The chat section in the blob, or NULL.
    pub chat: *const u8,
    /// The navmesh section in the blob, or NULL.
    pub navmesh: *const u8,
    /// The save section in the blob, or NULL.
    pub save: *const u8,
    /// The mapview section in the blob, or NULL.
    pub mapview: *const u8,
    /// Recycling report pointer, null when absent.
    pub ids: *const u8,
    /// Length of the pilot section in bytes, 0 when absent.
    pub pilot_len: u32,
    /// Length of the hits section in bytes, 0 when absent.
    pub hits_len: u32,
    /// Length of the orders section in bytes, 0 when absent.
    pub orders_len: u32,
    /// Length of the octree section in bytes, 0 when absent.
    pub octree_len: u32,
    /// Length of the stock section in bytes, 0 when absent.
    pub stock_len: u32,
    /// Length of the ui section in bytes, 0 when absent.
    pub ui_len: u32,
    /// Length of the ffi section in bytes, 0 when absent.
    pub ffi_len: u32,
    /// Length of the hybrid section in bytes, 0 when absent.
    pub hybrid_len: u32,
    /// Length of the join section in bytes, 0 when absent.
    pub join_len: u32,
    /// Length of the chat section in bytes, 0 when absent.
    pub chat_len: u32,
    /// Length of the navmesh section in bytes, 0 when absent.
    pub navmesh_len: u32,
    /// Length of the save section in bytes, 0 when absent.
    pub save_len: u32,
    /// Length of the mapview section in bytes, 0 when absent.
    pub mapview_len: u32,
    /// Recycling report length in bytes.
    pub ids_len: u32,
}

// Fourteen pointers followed by fourteen lengths leave no tail padding.
const _: () = assert!(size_of::<CSections>() == 14 * (size_of::<*const u8>() + size_of::<u32>()));

/// The pointer of a decoded section: into the blob, or NULL when absent.
fn at(blob: *const u8, section: Section) -> *const u8 {
    if section.present() { blob.wrapping_add(section.at as usize) } else { core::ptr::null() }
}

/// C's `input_sections` for the sections found in `blob`.
fn c_sections(blob: *const u8, s: &Sections) -> CSections {
    CSections {
        pilot: at(blob, s.pilot),
        hits: at(blob, s.hits),
        orders: at(blob, s.orders),
        octree: at(blob, s.octree),
        stock: at(blob, s.stock),
        ui: at(blob, s.ui),
        ffi: at(blob, s.ffi),
        hybrid: at(blob, s.hybrid),
        join: at(blob, s.join),
        chat: at(blob, s.chat),
        navmesh: at(blob, s.navmesh),
        save: at(blob, s.save),
        mapview: at(blob, s.mapview),
        ids: at(blob, s.ids),
        pilot_len: s.pilot.len,
        hits_len: s.hits.len,
        orders_len: s.orders.len,
        octree_len: s.octree.len,
        stock_len: s.stock.len,
        ui_len: s.ui.len,
        ffi_len: s.ffi.len,
        hybrid_len: s.hybrid.len,
        join_len: s.join.len,
        chat_len: s.chat.len,
        navmesh_len: s.navmesh.len,
        save_len: s.save.len,
        mapview_len: s.mapview.len,
        ids_len: s.ids.len,
    }
}

/// The sections C hands to encode, as byte slices.
fn section_bytes<'a>(c: &'a CSections) -> SectionBytes<'a> {
    SectionBytes {
        pilot: slice(c.pilot, c.pilot_len as usize),
        hits: slice(c.hits, c.hits_len as usize),
        orders: slice(c.orders, c.orders_len as usize),
        octree: slice(c.octree, c.octree_len as usize),
        stock: slice(c.stock, c.stock_len as usize),
        ui: slice(c.ui, c.ui_len as usize),
        ffi: slice(c.ffi, c.ffi_len as usize),
        hybrid: slice(c.hybrid, c.hybrid_len as usize),
        join: slice(c.join, c.join_len as usize),
        chat: slice(c.chat, c.chat_len as usize),
        navmesh: slice(c.navmesh, c.navmesh_len as usize),
        save: slice(c.save, c.save_len as usize),
        mapview: slice(c.mapview, c.mapview_len as usize),
        ids: slice(c.ids, c.ids_len as usize),
    }
}

/// Projectile keys retained across ticks and join snapshots.
pub fn consumed() -> &'static Cell<[u64; types::CONSUMED_CAP]> {
    refer(consumed_c().cast()).expect("hit_consumed")
}

/// Number of keys currently retained.
pub fn consumed_count() -> &'static Cell<u32> {
    refer(consumed_count_c().cast()).expect("hit_consumed_count")
}

/// Claims grouped by apply tick, including deferred claims.
pub fn stage_ring() -> &'static Cell<[[Staged; types::STAGED_MAX]; types::RING]> {
    refer(stage_ring_c().cast()).expect("hit_stage_ring")
}

/// Apply tick assigned to each ring row.
pub fn stage_tick() -> &'static Cell<[u64; types::RING]> {
    refer(stage_tick_c().cast()).expect("hit_stage_tick")
}

/// Occupied places in each ring row.
pub fn stage_count() -> &'static Cell<[u32; types::RING]> {
    refer(stage_count_c().cast()).expect("hit_stage_count")
}

/// Verdict counters read by the native hit status row.
pub fn counts() -> &'static Cell<[u64; types::RESULTS]> {
    refer(counts_c().cast()).expect("hit_counts")
}

/// Sum of all receipt mixes since arming.
pub fn receipt_total() -> &'static Cell<u64> {
    refer(receipt_total_c().cast()).expect("hit_receipt_total")
}

/// Claims dropped because their apply tick was full.
pub fn stage_overflow() -> &'static Cell<u64> {
    refer(stage_overflow_c().cast()).expect("hit_stage_overflow")
}

/// The receipt is visible to callbacks even when the caller has no space for outcomes.
pub struct Resolution<'a> {
    /// Sum of the receipt mixes, including claims that exceed the outcome buffer.
    pub receipt: &'a Cell<u64>,
    /// Number of outcomes the caller can hold.
    pub capacity: u32,
    /// Caller-owned array, unused when capacity is zero.
    out: *mut Outcome,
}

impl Resolution<'_> {
    /// Write one outcome after its counters, without borrowing the buffer across a callback.
    pub fn write(&self, index: u32, outcome: Outcome) {
        assert!(index < self.capacity && !self.out.is_null(), "hit_resolve outcome");
        put(self.out.wrapping_add(index as usize), outcome);
    }
}

/// Pass the actual ring entry across the callback without borrowing it during a possible reentry.
pub fn apply(world: &World, place: (usize, usize), point: &[i64; 3]) -> bool {
    world.apply.is_some() && apply_c(world, place.0, place.1, point.as_ptr()) != 0
}

x4::c_api! {
    module "determinism/physics/hit_claims" prefix x4hitc;
    functions {
        fn input_mux_decode(b: *const u8, n: usize, out: *mut CSections, why: *mut *const c_char) -> c_int = {
            assert!(!out.is_null() && !why.is_null(), "input_mux_decode outputs");
            let mut sections = Sections::default();
            if n > types::MUX_MAX_BYTES {
                put(out, c_sections(b, &sections));
                put(why, c"too_long".as_ptr());
                return 0;
            }
            assert!(n == 0 || !b.is_null(), "input_mux_decode blob");
            let decoded = sections_encode::mux_decode(slice(b, n), &mut sections);
            put(out, c_sections(b, &sections));
            put(why, decoded.why.as_ptr());
            flag(decoded.ok)
        };
        fn input_mux_encode(input: *const CSections, out: *mut u8, capacity: usize) -> usize = {
            let sections = refer(input).expect("input_mux_encode sections");
            sections_encode::mux_encode(&section_bytes(sections), slice_mut(out, capacity))
        };
        fn hit_projectile_key(tick: u64, shooter: u64, weapon: u32, ordinal: u32) -> u64 =
            claims_encode::projectile_key(tick, shooter, weapon, ordinal);
        fn hit_claim_encode(claim: *const Claim, out: *mut u8) = {
            assert!(!out.is_null(), "hit_claim_encode output");
            let mut bytes = [0u8; CLAIM_BYTES];
            claims_encode::claim_encode(refer(claim).expect("hit_claim_encode claim"), &mut bytes);
            put(out.cast::<[u8; CLAIM_BYTES]>(), bytes);
        };
        fn hit_claim_decode(bytes: *const u8, claim: *mut Claim) -> c_int = {
            assert!(!claim.is_null() && !bytes.is_null(), "hit_claim_decode buffers");
            let mut decoded = Claim::default();
            let ok = claims_encode::claim_decode(&get(bytes.cast::<[u8; CLAIM_BYTES]>()), &mut decoded);
            put(claim, decoded);
            flag(ok)
        };
        fn hit_payload_encode(claims: *const Claim, count: u32, out: *mut u8, capacity: usize) -> usize = {
            if count == 0 || count as usize > types::CLAIMS_MAX || capacity == 0 {
                return 0;
            }
            assert!(!out.is_null() && !claims.is_null(), "hit_payload_encode buffers");
            claims_encode::payload_encode(slice(claims, count as usize), slice_mut(out, capacity))
        };
        fn hit_payload_fit(claims: *const Claim, count: u32, capacity: usize) -> u32 = {
            if count == 0 {
                return 0;
            }
            assert!(!claims.is_null(), "hit_payload_fit claims");
            claims_encode::payload_fit(slice(claims, (count as usize).min(types::CLAIMS_MAX)), capacity) as u32
        };
        fn hit_payload_decode(section: *const u8, length: u32, claims: *mut Claim, count: *mut u32) -> c_int = {
            if length == 0 {
                return 0;
            }
            assert!(!section.is_null(), "hit_payload_decode section");
            let entries = usize::from(get(section));
            if !(1..=types::CLAIMS_MAX).contains(&entries) {
                return 0;
            }
            assert!(!claims.is_null(), "hit_payload_decode claims");
            match claims_encode::payload_decode(slice(section, length as usize), slice_mut(claims, entries)) {
                Some(n) => {
                    assert!(!count.is_null(), "hit_payload_decode count");
                    put(count, n);
                    1
                }
                None => 0,
            }
        };
        fn hit_stage(slot: u32, claims: *const Claim, count: u32, r: u64, delay: u32, lookahead: u32) -> u32 = {
            let Some(sealed) = claims_stage::sealed_tick(slot, r, delay, lookahead) else { return 0 };
            assert!(count == 0 || !claims.is_null(), "hit_stage claims");
            claims_stage::stage(slot, slice(claims, count as usize), r, delay, sealed)
        };
        fn hit_resolve(
            world: *const World, t: u64, slots: u32, delay: u32, lookahead: u32, policy: c_int, out: *mut Outcome,
            capacity: u32, receipt: *mut u64
        ) -> u32 = {
            let output = Resolution {
                receipt: refer(receipt.cast()).expect("hit_resolve receipt"),
                capacity,
                out,
            };
            claims_resolve::claims_resolve(refer(world), t, slots, delay, lookahead, Policy(policy), output)
        };
        fn hit_reset() = claims_resolve::reset();
        fn hit_was_consumed(key: u64) -> c_int = flag(claims_stage::was_consumed(key));
        fn hit_defer_ticks(lookahead: u32) -> u32 = claims_resolve::defer_ticks(lookahead);
        fn hit_world_point(target: *const Target, point: *const i16, out: *mut i64) = {
            let target = refer(target).expect("hit_world_point target");
            let point = refer(point.cast::<[i16; 3]>()).expect("hit_world_point point");
            let world = hits_measure::world_point(target, point);
            assert!(!out.is_null(), "hit_world_point output");
            put(out.cast::<[i64; 3]>(), world);
        };
        fn hit_within(a: *const i64, b: *const i64, bound: i64) -> c_int = {
            if !hits_measure::valid_bound(bound) {
                return 0;
            }
            let a = refer(a.cast::<[i64; 3]>()).expect("hit_within first point");
            let b = refer(b.cast::<[i64; 3]>()).expect("hit_within second point");
            flag(hits_measure::within(a, b, bound))
        };
    }
    imports {
        fn consumed_c() -> *mut u64 = "hit_consumed";
        fn consumed_count_c() -> *mut u32 = "&hit_consumed_count";
        fn stage_ring_c() -> *mut Staged = "hit_stage_ring[0]";
        fn stage_tick_c() -> *mut u64 = "hit_stage_tick";
        fn stage_count_c() -> *mut u32 = "hit_stage_count";
        fn counts_c() -> *mut u64 = "hit_counts";
        fn receipt_total_c() -> *mut u64 = "&hit_receipt_total";
        fn stage_overflow_c() -> *mut u64 = "&hit_stage_overflow";
        fn apply_c(world: &World, row: usize, index: usize, point: *const i64) -> c_int =
            "world->apply(world->context, &hit_stage_ring[row][index], point)";
        fn lockstep_seed(domain: u64, tick: u64, actor: u64, stream: u64, ordinal: u64, detail: u64) -> u64 =
            "lockstep_seed(domain, tick, actor, stream, ordinal, detail)";
    }
    constants {
        INPUT_MUX_TAG = types::MUX_TAG;
        INPUT_MUX_VERSION = types::MUX_VERSION;
        INPUT_MUX_MAX = types::MUX_MAX_BYTES;
        INPUT_KIND_PILOT = types::KIND_PILOT;
        INPUT_KIND_CHAT = types::KIND_CHAT;
        INPUT_CHAT_VERSION = types::CHAT_VERSION;
        INPUT_KIND_HITS = types::KIND_HITS;
        INPUT_KIND_JOIN = types::KIND_JOIN;
        INPUT_JOIN_VERSION = types::JOIN_VERSION;
        INPUT_KIND_SAVE = types::KIND_SAVE;
        INPUT_SAVE_VERSION = types::SAVE_VERSION;
        INPUT_SAVE_BYTES = types::SAVE_BYTES;
        INPUT_KIND_NAVMESH = types::KIND_NAVMESH;
        INPUT_NAVMESH_BYTES = types::NAVMESH_BYTES;
        INPUT_KIND_OCTREE = types::KIND_OCTREE;
        INPUT_OCTREE_BYTES = types::OCTREE_BYTES;
        INPUT_KIND_ORDERS = types::KIND_ORDERS;
        INPUT_KIND_STOCK = types::KIND_STOCK;
        INPUT_STOCK_VERSION = types::STOCK_VERSION;
        INPUT_KIND_UI = types::KIND_UI;
        INPUT_UI_VERSION = types::UI_VERSION;
        INPUT_KIND_FFI = types::KIND_FFI;
        INPUT_FFI_VERSION = types::FFI_VERSION;
        INPUT_KIND_HYBRID = types::KIND_HYBRID;
        INPUT_HYBRID_VERSION = types::HYBRID_VERSION;
        INPUT_KIND_IDS = types::KIND_IDS;
        INPUT_IDS_VERSION = types::IDS_VERSION;
        INPUT_KIND_MAPVIEW = types::KIND_MAPVIEW;
        INPUT_MAPVIEW_VERSION = types::MAPVIEW_VERSION;
        INPUT_MAPVIEW_OP = types::MAPVIEW_OP_BYTES;
        INPUT_MAPVIEW_MAX = types::MAPVIEW_MAX_BYTES;
        PILOT_RECORD_BYTES = types::PILOT_RECORD_BYTES;
        PILOT_RECORD_VERSION = types::PILOT_RECORD_VERSION;
        HIT_CLAIM_BYTES = types::CLAIM_BYTES;
        HIT_CLAIM_VERSION = types::CLAIM_VERSION;
        HIT_CLAIMS_MAX = types::CLAIMS_MAX;
        HIT_CLAIMS_OLD_MAX = types::CLAIMS_OLD_MAX;
        HIT_LOT_VERSION = types::LOT_VERSION;
        HIT_LOT_HEAD = types::LOT_HEAD;
        HIT_LOT_TARGET = types::LOT_TARGET;
        HIT_LOT_CLAIM = types::LOT_CLAIM;
        HIT_LOT_SPREAD = types::LOT_SPREAD;
        HIT_INCOMING = types::INCOMING;
        HIT_OUTGOING = types::OUTGOING;
        HIT_WINDOW = types::WINDOW_TICKS;
        HIT_RING = types::RING;
        HIT_SLOTS = types::SLOTS;
        HIT_STAGED_MAX = types::STAGED_MAX;
        HIT_CONSUMED_CAP = types::CONSUMED_CAP;
        HIT_POINT_UNIT_MM = types::POINT_UNIT_MM;
        HIT_TOLERANCE_MM = types::TOLERANCE_MM;
        HIT_POINT_MARGIN_MM = types::POINT_MARGIN_MM;
        HIT_DEFER_TICKS = types::DEFER_TICKS;
        HIT_STAGED_DEFERRED = types::STAGED_DEFERRED;
        HIT_DOMAIN = types::DOMAIN;
        HIT_PROJECTILE_DOMAIN = types::PROJECTILE_DOMAIN;
        HIT_POLICY_SHOOTER = types::Policy::SHOOTER.0;
        HIT_POLICY_VICTIM = types::Policy::VICTIM.0;
        HIT_POLICY_FIRST = types::Policy::FIRST.0;
        HIT_ACCEPTED = types::Verdict::ACCEPTED.0;
        HIT_REFUSED_LATE = types::Verdict::REFUSED_LATE.0;
        HIT_REFUSED_FAR = types::Verdict::REFUSED_FAR.0;
        HIT_REFUSED_PROJECTILE = types::Verdict::REFUSED_PROJECTILE.0;
        HIT_REFUSED_CONSUMED = types::Verdict::REFUSED_CONSUMED.0;
        HIT_REFUSED_TARGET = types::Verdict::REFUSED_TARGET.0;
        HIT_REFUSED_OWNER = types::Verdict::REFUSED_OWNER.0;
        HIT_REFUSED_SELF = types::Verdict::REFUSED_SELF.0;
        HIT_REFUSED_POINT = types::Verdict::REFUSED_POINT.0;
        HIT_REFUSED_DISTANCE = types::Verdict::REFUSED_DISTANCE.0;
        HIT_REFUSED_PVP = types::Verdict::REFUSED_PVP.0;
        HIT_REFUSED_APPLY = types::Verdict::REFUSED_APPLY.0;
        HIT_DEFERRED = types::Verdict::DEFERRED.0;
        HIT_RESULTS = types::RESULTS;
    }
    layouts {
        type input_sections = CSections { pilot: pilot, hits: hits, orders: orders, octree: octree, stock: stock, ui: ui, ffi: ffi, hybrid: hybrid, join: join, chat: chat, navmesh: navmesh, save: save, mapview: mapview, ids: ids, pilot_len: pilot_len, hits_len: hits_len, orders_len: orders_len, octree_len: octree_len, stock_len: stock_len, ui_len: ui_len, ffi_len: ffi_len, hybrid_len: hybrid_len, join_len: join_len, chat_len: chat_len, navmesh_len: navmesh_len, save_len: save_len, mapview_len: mapview_len, ids_len: ids_len };
        type hit_claim = Claim { kind: kind, flags: flags, observe16: observe16, projectile: projectile, target: target, point: point };
        type hit_staged = Staged { claim: claim, observe: observe, apply: apply, slot: slot, index: index };
        type hit_projectile = Projectile { shooter: shooter, position: position, velocity: velocity };
        type hit_target = Target { position: position, velocity: velocity, radius: radius, rows: rows };
        type hit_world = World { context: context, projectile: projectile, target: target, slot_ship: slot_ship, apply: apply };
        type hit_outcome = Outcome { projectile: projectile, target: target, receipt: receipt, slot: slot, index: index, result: result };
    }
}
