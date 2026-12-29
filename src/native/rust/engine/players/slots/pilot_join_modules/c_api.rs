//! The C wire record is authoritative for size, offsets and padding. These imports access it in place and
//! use pilot_join's own text codecs whichever implementation of pilot_join is selected.
use core::ffi::CStr;

use x4::c::*;
use x4::{Address, CText};

use super::state::STATE;
use super::types::{
    AT_POST, CONSUMED_CAP, DOCKED, FireSlot, GUNS, Gun, HELD_BYTES, HIT_BYTES, HIT_RING_SIZE, Lease,
    POST_MAX, SEATED, SECTION_MAX, SLOTS, STAGED_MAX, START_TRAVEL, UI_RING_SIZE, UiEntry, VERSION, WALKING,
};
use super::{answer, modules_apply, modules_check, modules_decode, modules_encode};

/// The saver's caller supplies the original buffer, capacity and signed starting position.
pub struct Output {
    /// The start of pilot_state.
    out: *mut c_char,
    /// Bytes available including the final zero.
    capacity: usize,
    /// Bytes used before the next label.
    n: c_int,
}

impl Output {
    /// C formats the label before testing the resulting length, even for the dump's initial position of -1.
    pub fn label(&mut self, format: &'static CStr, a: usize, b: usize) -> Option<()> {
        let added = write_label(self.out, self.capacity, self.n, CText::of(format), a as u32, b as u32);
        self.n = self.n.wrapping_add(added);
        self.finish().map(|_| ())
    }

    /// Use pilot_join's single zero for an entirely empty record.
    pub fn compact(&mut self, data: &[u8]) -> Option<()> {
        self.n = hex_put(self.out, self.capacity, self.n, data.as_ptr(), data.len());
        (self.n >= 0).then_some(())
    }

    /// Encode every byte even when the payload is all zero.
    pub fn raw(&mut self, data: &[u8]) -> Option<()> {
        self.n = hex_raw(self.out, self.capacity, self.n, data.as_ptr(), data.len());
        (self.n >= 0).then_some(())
    }

    /// Require a nonempty result with room for the terminator.
    pub fn finish(&self) -> Option<i32> {
        (self.n > 0 && (self.n as usize) < self.capacity).then_some(self.n)
    }
}

/// Leave the original value pointer and length intact until pilot_join actually reads the hex.
pub struct Value {
    /// The value immediately after the equals sign, not necessarily terminated here.
    text: *const c_char,
    /// Number of characters before the next separator.
    pub chars: usize,
}

impl Value {
    /// Decode in place, preserving the selected codec's length checks and partial writes.
    pub fn decode(&self, data: &mut [u8]) -> bool {
        hex_get(self.text, self.chars, data.as_mut_ptr(), data.len()) != 0
    }
}

/// Short names are ignored without a read. Every other name requires both prefix bytes.
fn entry_get(name: *const c_char, length: usize, text: *const c_char, chars: usize) -> c_int {
    if length < 2 {
        return -1;
    }
    assert!(!name.is_null(), "pilot join module entry name");
    modules_decode::get(slice(name.cast(), length), &Value { text, chars }).map_or(-1, answer)
}

/// The name is followed by '=' in the original string. Require the CRT to consume exactly the name.
pub fn ui_indices(name: &[u8]) -> Option<(usize, usize)> {
    let (mut k, mut i, mut used) = (0, 0, 0);
    let scanned = scan_ui(name.as_ptr().cast(), &mut k, &mut i, &mut used);
    (scanned == 2 && used as usize == name.len()).then_some((k as usize, i as usize))
}

/// Parse the entire hr name with the same unsigned conversion as the saver expects.
pub fn hit_index(name: &[u8]) -> Option<usize> {
    let (mut i, mut used) = (0, 0);
    let scanned = scan_hit(name.as_ptr().cast(), &mut i, &mut used);
    (scanned == 1 && used as usize == name.len()).then_some(i as usize)
}

/// The packed m5 including all zero-filled gaps and the neighbours' copied bytes.
pub fn saved() -> &'static [u8] {
    slice(saved_bytes(), record_size())
}

/// The one m5 record edited by the parser and C tests.
pub fn received() -> &'static mut [u8] {
    slice_mut(received_bytes(), record_size())
}

/// Slot one's complete held-key banks.
pub fn held_keys() -> &'static mut [u8] {
    assert_eq!(held_size(), HELD_BYTES);
    slice_mut(held_bytes(), HELD_BYTES)
}

/// The slot's fixed-width post field, including any bytes after its terminator.
pub fn post(i: usize) -> &'static [u8] {
    assert!(i < SLOTS);
    slice(post_bytes(i), POST_MAX + 1)
}

/// A local slot during the saver's lease copy.
pub fn local_fire(i: usize) -> &'static FireSlot {
    assert!(i < SLOTS);
    refer(fire_at(i)).expect("pfire_slots")
}

/// The received lease at the point of each lookup.
pub fn lease(i: usize) -> &'static Lease {
    assert!(i < SLOTS);
    refer(lease_at(i)).expect("pjoin_m5_rx.fire")
}

/// Publish all local leases in a single copy, including the cleared slots.
pub fn fire_restore() {
    copy_fire(STATE.fire.as_ptr().cast());
}

/// A staged UI section as bytes, including its tail padding.
pub fn local_ui(k: usize, i: usize) -> &'static [u8] {
    assert!(k < SLOTS && i < UI_RING_SIZE);
    slice(ui_at(k, i), size_of::<UiEntry>())
}

/// Decode directly into a received entry so failed decodes leave C's partial contents.
pub fn ui_bytes(k: usize, i: usize) -> &'static mut [u8] {
    slice_mut(STATE.ui[k][i].as_ptr().cast(), size_of::<UiEntry>())
}

/// The first count claims of a live ring row. Bytes preserve hit_claim's internal padding.
pub fn local_hits(i: usize, count: u32) -> &'static mut [u8] {
    assert!(i < HIT_RING_SIZE && count as usize <= STAGED_MAX);
    slice_mut(hit_at(i), count as usize * HIT_BYTES)
}

/// The used prefix of the local consumed-key table.
pub fn local_keys(count: u32) -> &'static mut [u8] {
    assert!(count as usize <= CONSUMED_CAP);
    slice_mut(keys_at(), count as usize * 8)
}

x4::c_api! {
    module "players/slots/pilot_join_modules" prefix x4pjoinm5;
    functions {
        fn pjoin_m5_put(out: *mut c_char, capacity: usize, n: c_int, t: u64) -> c_int =
            modules_encode::put(Output { out, capacity, n }, t).unwrap_or(-1);
        fn pjoin_m5_reset() = modules_decode::reset();
        fn pjoin_m5_get(name: *const c_char, length: usize, value: *const c_char, chars: usize) -> c_int =
            entry_get(name, length, value, chars);
        fn pjoin_m5_complete(t: u64) -> c_int = answer(modules_decode::complete(t));
        fn pjoin_m5_check() -> c_int = answer(modules_check::check());
        fn pjoin_m5_adopt_ships() -> c_int = answer(modules_apply::adopt_ships());
        fn pjoin_m5_apply() = modules_apply::apply();
        fn pjoin_m5_foot_state() -> u32 = modules_decode::foot_state();
    }
    imports {
        fn resume_why(why: CText) = "(void)(pjoin_resume_why = why)";
        fn write_label(out: *mut c_char, capacity: usize, n: c_int, format: CText,
                       a: c_uint, b: c_uint) -> c_int =
            "snprintf(out + n, capacity - (size_t)n, format, a, b)";
        fn hex_put(out: *mut c_char, capacity: usize, n: c_int, data: *const u8, size: usize) -> c_int =
            "pjoin_hex_put(out, capacity, n, data, size)";
        fn hex_raw(out: *mut c_char, capacity: usize, n: c_int, data: *const u8, size: usize) -> c_int =
            "pjoin_hex_raw(out, capacity, n, data, size)";
        fn hex_get(hex: *const c_char, chars: usize, data: *mut u8, size: usize) -> c_int =
            "pjoin_hex_get(hex, chars, data, size)";
        fn scan_ui(name: *const c_char, k: &mut c_uint, i: &mut c_uint, used: &mut c_int) -> c_int =
            "sscanf(name, \"ur%u_%u%n\", k, i, used)";
        fn scan_hit(name: *const c_char, i: &mut c_uint, used: &mut c_int) -> c_int =
            "sscanf(name, \"hr%u%n\", i, used)";
        fn record_size() -> usize = "sizeof(pjoin_m5)";
        fn saved_clear() = "memset(pjoin_m5_buffer(), 0, sizeof(pjoin_m5))";
        fn saved_bytes() -> *const u8 = "(const unsigned char *)pjoin_m5_buffer()";
        fn received_bytes() -> *mut u8 = "(unsigned char *)&pjoin_m5_rx";
        fn tx_version(value: u32) = "(void)(pjoin_m5_buffer()->version = value)";
        fn tx_armed(value: u32) = "(void)(pjoin_m5_buffer()->armed = value)";
        fn tx_delay(value: u32) = "(void)(pjoin_m5_buffer()->death_delay = value)";
        fn tx_suit(value: u32) = "(void)(pjoin_m5_buffer()->death_suit = value)";
        fn tx_dead(value: u32) = "(void)(pjoin_m5_buffer()->death_dead = value)";
        fn tx_released(value: u32) = "(void)(pjoin_m5_buffer()->death_released = value)";
        fn tx_retired(value: u32) = "(void)(pjoin_m5_buffer()->death_retired = value)";
        fn tx_suited(on: u32) = "(void)(pjoin_m5_buffer()->vehicle_suit = on)";
        fn suited() -> c_int = "pveh_in_suit";
        fn tx_vehicle(until: u64) = "(void)(pjoin_m5_buffer()->vehicle_until[0] = until)";
        fn tx_aboard(until: u64) = "(void)(pjoin_m5_buffer()->vehicle_until[1] = until)";
        fn tx_dropped() = "(void)(pjoin_m5_buffer()->dropped = pilot_dropped)";
        fn tx_drop_from(i: usize) = "(void)(pjoin_m5_buffer()->drop_from[i] = pilot_drop_from[i])";
        fn vehicle_until() -> u64 = "pveh_allow_until";
        fn aboard_until() -> u64 = "pveh_aboard_until";
        fn mark_missile(bit: u32) = "(void)(pjoin_m5_buffer()->missiles |= bit)";
        fn tx_foot(value: u32) = "(void)(pjoin_m5_buffer()->foot_state = value)";
        fn tx_walking(value: u32) = "(void)(pjoin_m5_buffer()->walking = value)";
        fn death_armed() -> c_int = "pdeath_armed";
        fn fire_armed() -> c_int = "pfire_armed";
        fn foot_armed() -> c_int = "pfoot_armed";
        fn foot_slots_armed() -> c_int = "pfslot_armed";
        fn ui_armed() -> c_int = "uirep_armed";
        fn hits_armed() -> c_int = "hitn_armed";
        fn hits_forgotten() -> c_int = "join_hits_forgotten()";
        fn room_attention() -> c_int = "prat_on";
        fn room_first() -> c_int = "prat_first";
        fn death_delay() -> u32 = "pdeath_delay";
        fn death_suit() -> c_int = "pdeath_suit";
        fn death_dead() -> u32 = "pdeath_dead";
        fn death_released() -> u32 = "pdeath_released";
        fn death_retired() -> u32 = "pdeath_retired";
        fn foot_state() -> u32 = "pfoot_state";
        fn walking(k: usize) -> c_int = "pfslots[k].walking != 0";
        fn aboard(k: usize) -> c_int = "pslots[k].aboard != 0";
        fn seated(k: usize) -> c_int = "pslots[k].seated != 0";
        fn at_post(k: usize) -> c_int = "pslots[k].at_post";
        fn post_name(k: usize) -> c_int =
            "pslot_post_name(pslots[k].at_post, pjoin_m5_buffer()->post[k - 1], sizeof(pjoin_m5_buffer()->post[k - 1]))";
        fn post_clear(k: usize) = "(void)(pjoin_m5_buffer()->post[k - 1][0] = 0)";
        fn pending_post_copy(k: usize) =
            "memcpy(pjoin_m5_buffer()->post[k - 1], pslot_start_post[k], sizeof(pjoin_m5_buffer()->post[k - 1]))";
        fn start_kind_copy(k: usize) = "(void)(pjoin_m5_buffer()->start[k - 1].kind = pstart[k].kind)";
        fn start_id_copy(k: usize) = "(void)(pjoin_m5_buffer()->start[k - 1].id = pstart[k].id)";
        fn start_place_copy(k: usize) =
            "memcpy(pjoin_m5_buffer()->start[k - 1].place, pstart[k].place, sizeof(pstart[k].place))";
        fn start_post_copy(k: usize) =
            "memcpy(pjoin_m5_buffer()->start[k - 1].post, pstart[k].post, sizeof(pstart[k].post))";
        fn slot_runtime(i: usize) -> u64 = "pilot_slots[i].runtime";
        fn save_runtime(i: usize, id: u64) = "(void)(pjoin_m5_buffer()->runtime[i] = id)";
        fn death_copy(i: usize) =
            "memcpy(&pjoin_m5_buffer()->death[i], &pdeath_slots[i], sizeof(pdeath_slot))";
        fn shooting(i: usize) -> c_int = "pfire_missiles[i].shooting != 0";
        fn fire_at(i: usize) -> *const FireSlot = "&pfire_slots[i]";
        fn save_lease(i: usize, wire: &Lease) = "(void)(pjoin_m5_buffer()->fire[i] = *wire)";
        fn save_alias_count() = "(void)(pjoin_m5_buffer()->q_count = uirep_q_alias_count)";
        fn save_applied() =
            "memcpy(pjoin_m5_buffer()->q_applied, uirep_q_applied, sizeof(pjoin_m5_buffer()->q_applied))";
        fn save_aliases() = "memcpy(pjoin_m5_buffer()->q, uirep_q_aliases, sizeof(pjoin_m5_buffer()->q))";
        fn held_size() -> usize = "sizeof(pdeath_held)";
        fn held_bytes() -> *mut u8 = "&pdeath_held[0][0]";
        fn ui_present(k: usize, i: usize) -> c_uint = "uirep_ring[k][i].present";
        fn ui_tick(k: usize, i: usize) -> u64 = "uirep_ring[k][i].tick";
        fn ui_at(k: usize, i: usize) -> *const u8 = "(const unsigned char *)&uirep_ring[k][i]";
        fn hit_count(i: usize) -> c_uint = "hit_stage_count[i]";
        fn hit_tick(i: usize) -> u64 = "hit_stage_tick[i]";
        fn hit_at(i: usize) -> *mut u8 = "(unsigned char *)hit_stage_ring[i]";
        fn consumed_count() -> c_uint = "hit_consumed_count";
        fn keys_at() -> *mut u8 = "(unsigned char *)hit_consumed";
        fn alive(i: usize) -> c_int = "pjoin_m5_rx.death[i].state == PDEATH_ALIVE";
        fn lost(i: usize) -> c_int = "pjoin_m5_rx.death[i].lost != 0";
        fn in_suit(i: usize) -> c_int = "pjoin_m5_rx.death[i].in_suit != 0";
        fn suit_tick(i: usize) -> u64 = "pjoin_m5_rx.death[i].suit_tick";
        fn slot_count() -> usize = "pilot_slot_count";
        fn runtime(i: usize) -> u64 = "pjoin_m5_rx.runtime[i]";
        fn find_ready() -> c_int = "pdeath_find != NULL";
        fn ship_find(id: u64) -> Address = "(unsigned char *)pdeath_find(pdeath_map, id, 4)";
        fn post_bytes(i: usize) -> *const u8 = "(const unsigned char *)pjoin_m5_rx.post[i]";
        fn post_index(i: usize) -> c_int = "pslot_post_index(pjoin_m5_rx.post[i])";
        fn start_kind(i: usize) -> u32 = "pjoin_m5_rx.start[i].kind";
        fn start_post_last(i: usize) -> c_int = "pjoin_m5_rx.start[i].post[PSLOT_POST_NAME_MAX]";
        fn lease_at(i: usize) -> *const Lease = "&pjoin_m5_rx.fire[i]";
        fn gun_find(id: u64) -> Address = "(unsigned char *)pfire_find(id)";
        fn is_mindless(controller: Address) -> c_int = "pfire_is(controller, PFIRE_MINDLESS_VTABLE)";
        fn post_restore(k: usize) =
            "memcpy(pslot_start_post[k], pjoin_m5_rx.post[k - 1], sizeof(pslot_start_post[k]))";
        fn start_restore(k: usize) = "(void)(pstart[k] = pjoin_m5_rx.start[k - 1])";
        fn set_runtime(i: usize, id: u64) = "(void)(pilot_slots[i].runtime = id)";
        fn set_reversed(i: usize, value: c_uint) = "(void)(pilot_slots[i].reversed = value)";
        fn set_renewed(i: usize, value: c_uint) = "(void)(pilot_slots[i].renewed = value)";
        fn set_dead(i: usize, value: c_uint) = "(void)(pilot_slots[i].dead = value)";
        fn set_seen(i: usize, value: c_uint) = "(void)(pilot_slots[i].seen = value)";
        fn resolve(i: usize) -> c_int =
            "pilot_resolve(&pilot_slots[i], pdeath_find, pdeath_map, pdeath_player)";
        fn ship_adopted() = "(void)++pjoin_ships_adopted";
        fn death_restore() = "memcpy(pdeath_slots, pjoin_m5_rx.death, sizeof(pdeath_slots))";
        fn restore_released() = "(void)(pdeath_released = pjoin_m5_rx.death_released)";
        fn restore_retired() = "(void)(pdeath_retired = pjoin_m5_rx.death_retired)";
        fn restore_suited() = "(void)(pveh_in_suit = pjoin_m5_rx.vehicle_suit != 0)";
        fn restore_vehicle() = "(void)(pveh_allow_until = pjoin_m5_rx.vehicle_until[0])";
        fn restore_aboard() = "(void)(pveh_aboard_until = pjoin_m5_rx.vehicle_until[1])";
        fn restore_drop(i: usize) = "(void)(pilot_drop_from[i] = pjoin_m5_rx.drop_from[i], pilot_dropped |= 1u << i)";
        fn copy_fire(slots: *const FireSlot) = "memcpy(pfire_slots, slots, sizeof(pfire_slots))";
        fn restore_alias_count() = "(void)(uirep_q_alias_count = pjoin_m5_rx.q_count)";
        fn restore_applied() = "memcpy(uirep_q_applied, pjoin_m5_rx.q_applied, sizeof(uirep_q_applied))";
        fn restore_aliases() = "memcpy(uirep_q_aliases, pjoin_m5_rx.q, sizeof(uirep_q_aliases))";
        fn ui_restore(k: usize, i: usize, entry: &UiEntry) = "(void)(uirep_ring[k][i] = *entry)";
        fn set_hit_tick(i: usize, tick: u64) = "(void)(hit_stage_tick[i] = tick)";
        fn set_hit_count(i: usize, count: c_uint) = "(void)(hit_stage_count[i] = count)";
        fn set_consumed_count(count: c_uint) = "(void)(hit_consumed_count = count)";
    }
    c_vars {
        ship_adopt: c_uint = "pjoin_ship_adopt";
        rx_version: u32 = "pjoin_m5_rx.version";
        rx_armed: u32 = "pjoin_m5_rx.armed";
        rx_delay: u32 = "pjoin_m5_rx.death_delay";
        rx_suit: u32 = "pjoin_m5_rx.death_suit";
        rx_dead: u32 = "pjoin_m5_rx.death_dead";
        rx_missiles: u32 = "pjoin_m5_rx.missiles";
        rx_foot: u32 = "pjoin_m5_rx.foot_state";
        rx_walking: u32 = "pjoin_m5_rx.walking";
        rx_dropped: u32 = "pjoin_m5_rx.dropped";
    }
    constants {
        PJOIN_M5_VERSION = VERSION;
        PILOT_SLOTS = SLOTS;
        PSLOT_POST_NAME_MAX = POST_MAX;
        PFOOT_SEATED = SEATED;
        PFOOT_POST = AT_POST;
        PFOOT_WALKING = WALKING;
        PFOOT_DOCKED = DOCKED;
        PSTART_TRAVEL = START_TRAVEL;
        PFIRE_GUNS = GUNS;
        PFIRE_CONTROLLER = x4::data::weapon::SHOOT_CONTROLLER;
        UIREP_RING = UI_RING_SIZE;
        UIREP_SECTION_MAX = SECTION_MAX;
        HIT_RING = HIT_RING_SIZE;
        HIT_STAGED_MAX = STAGED_MAX;
        HIT_CONSUMED_CAP = CONSUMED_CAP;
    }
    layouts {
        type pjoin_fire_tx = Lease {
            leased: leased, count: count, empty: empty, group: group, runtime: runtime,
            flag: flag, foreign: foreign
        };
        type pfire_gun = Gun {
            object: object, controller: controller, runtime: runtime, flag: flag, foreign: foreign
        };
        type pfire_slot = FireSlot { count: count, leased: leased, empty: empty, group: group, guns: guns };
        type uirep_staged = UiEntry { tick: tick, present: present, length: length, bytes: bytes };
    }
}
