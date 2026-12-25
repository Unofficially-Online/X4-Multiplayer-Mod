//! The join's savers of per-object state a load resets (session/join/join_world/capture/objects_1.h):
//! RCNT (the reference count of every object the session created), ECOS (the economy objects' next and
//! last economy run), TRDN (the containers' next trade offer update), NPCA (the NPCs' activation: the
//! flag, the animation state and the activation's stamps), CODE (X4's object code counter and seed, and
//! the counter held over the in-window resume), ENGR (the engines' boost and travel ramps), TURT (the
//! weapons' next weapon-mode update) and BAYF (the docking bays' undock flag), each captured per keyed
//! object, sorted by C's qsort and kept once per key; the admissions write the session's where the
//! joiner's differs. Every X4 read goes through the join's reader. Kept C, reached by import: the
//! joiner's write (join_poke), X4's call that makes an NPC's animation state (join_npca_start: tests
//! replace it), the switches and every counter (the JOIN status row reads them by name).
use x4::Address;
use x4::c::*;
use x4::data::{component, component_lifecycle};
use x4::image;

use super::animation_capture::in_image;
use super::c_api::{self, Tables};
use super::health_read::read_in_place;
use super::records::*;
use super::views_weapons;

/// An economy object's next economy run ...
const ECOS_NEXT: usize = 0xa38;
/// ... and its last one.
const ECOS_LAST: usize = 0xa40;
/// The economy objects' classes: Station, BuildStorage, ShipXS..XL (C's join_ecos_vtables).
const ECOS_VTABLES: [u32; 7] = [0x2b764d8, 0x2aaca18, 0x2b7d738, 0x2b7feb8, 0x2b82440, 0x2b9bff8, 0x2b99a88];
/// A container's next trade offer update.
const TRDN_NEXT: usize = 0x928;
/// An object's reference count.
const RCNT_COUNT: usize = 0x40;
/// The NPC class (C's JOIN_NPC_VT).
pub const NPC_VT: u32 = 0x2b3_8a48;
/// An NPC's animation state (C's JOIN_NPC_SLOT).
pub const NPC_SLOT: usize = 0x5a0;
/// An NPC's active flag (C's JOIN_NPCA_ACTIVE).
pub const NPCA_ACTIVE: usize = 0x370;
/// An NPC's activation stamps (C's JOIN_NPCA_STAMPS).
pub const NPCA_STAMPS: usize = 0x5b0;
/// The flag of a dead NPC that a script still holds (C's JOIN_NPCA_DEAD).
const NPCA_DEAD: u32 = 4;
/// An animation state's index (C's JOIN_NPCA_INDEX).
pub const NPCA_INDEX: usize = 0x1f0;

/// `counter` one higher.
fn add(counter: &CVar<u64>) {
    counter.set(counter.get().wrapping_add(1));
}

/// The records' order of all four tables: by portable key (C's join_rcnt_cmp and its three twins).
fn by_portable(a: u64, b: u64) -> i32 {
    a.cmp(&b) as i32
}

/// The first record of every portable key kept, in order (C's loop after the qsort): the count kept.
fn keep_first<T: Copy>(records: &mut [T], portable: impl Fn(&T) -> u64) -> u32 {
    let (mut k, mut i) = (0usize, 0usize);
    while i < records.len() {
        if k == 0 || portable(&records[k - 1]) != portable(&records[i]) {
            records[k] = records[i];
            k += 1;
        }
        i += 1;
    }
    k as u32
}

/// An object the session created: any object whose vtable lies in the image (C's join_rcnt_type).
pub fn rcnt_type(o: Address) -> bool {
    !o.is_null() && c_api::reader().read::<usize>(o).and_then(in_image).is_some()
}

/// RCNT records' order (C's join_rcnt_cmp).
pub fn rcnt_order(a: &RcntRecord, b: &RcntRecord) -> i32 {
    by_portable(a.portable, b.portable)
}

/// RCNT: the count of every created object (a portable key with its top bit) that has one; a table that
/// cannot grow ends the capture unsorted (C's join_capture_rcnt).
pub fn capture_rcnt(t: Tables) {
    let mut cap = 0u32;
    for i in 0..t.id_count() {
        let (runtime, portable) = t.id(i);
        if portable >> 63 == 0 {
            continue;
        }
        let o = c_api::object(runtime);
        if !rcnt_type(o) {
            continue;
        }
        let Some(count) = c_api::reader().read::<u32>(o.offset(RCNT_COUNT)).filter(|&c| c != 0) else {
            continue;
        };
        if !t.push_rcnt(&mut cap, &RcntRecord { portable, count, pad: 0 }) {
            return;
        }
    }
    if t.rcnt_count() > 1 {
        t.sort_rcnt();
    }
}

/// An economy object: a station, a build storage or a ship (C's join_ecos_type).
pub fn ecos_type(o: Address) -> bool {
    if o.is_null() {
        return false;
    }
    let Some(vt) = c_api::reader().read::<usize>(o) else {
        return false;
    };
    vt >= image::base() as usize && ECOS_VTABLES.iter().any(|&rva| vt == image::address(rva).value())
}

/// ECOS records' order (C's join_ecos_cmp).
pub fn ecos_order(a: &EcosRecord, b: &EcosRecord) -> i32 {
    by_portable(a.portable, b.portable)
}

/// ECOS: every keyed economy object's next and last run, sorted, once per key; a table that cannot grow
/// ends the capture unsorted (C's join_capture_ecos).
pub fn capture_ecos(t: Tables) {
    let reader = c_api::reader();
    let mut cap = 0u32;
    for i in 0..t.id_count() {
        let (runtime, portable) = t.id(i);
        if portable == 0 {
            continue;
        }
        let o = c_api::object(runtime);
        if !ecos_type(o) {
            continue;
        }
        let Some(next) = reader.read::<u64>(o.offset(ECOS_NEXT)) else {
            continue;
        };
        let Some(last) = reader.read::<u64>(o.offset(ECOS_LAST)) else {
            continue;
        };
        let r = EcosRecord { portable, next: f64::from_bits(next), last: f64::from_bits(last) };
        if !t.push_ecos(&mut cap, &r) {
            return;
        }
    }
    if t.ecos_count() > 1 {
        t.sort_ecos();
    }
    let k = keep_first(t.ecos_mut(), |r| r.portable);
    t.set_ecos_count(k);
}

/// The ECOS admission (native_gate_join_ecos): the session's runs written on the joiner's object where they
/// differ (C's join_admit_ecos).
pub fn admit_ecos(s: Tables, mine: Tables) {
    for counter in [&c_api::ecos_written, &c_api::ecos_equal, &c_api::ecos_missing] {
        counter.set(0);
    }
    if c_api::ecos_on.get() == 0 {
        return;
    }
    for r in s.ecos() {
        let o = c_api::object(c_api::runtime_of(mine, r.portable));
        if !ecos_type(o) {
            add(&c_api::ecos_missing);
            continue;
        }
        let mut changed = c_api::poke(o.offset(ECOS_NEXT), &r.next.to_le_bytes()) != 0;
        changed |= c_api::poke(o.offset(ECOS_LAST), &r.last.to_le_bytes()) != 0;
        add(if changed { &c_api::ecos_written } else { &c_api::ecos_equal });
    }
}

/// TRDN records' order (C's join_trdn_cmp).
pub fn trdn_order(a: &TrdnRecord, b: &TrdnRecord) -> i32 {
    by_portable(a.portable, b.portable)
}

/// TRDN: every keyed economy object's next trade offer update, sorted, once per key; a table that cannot grow
/// ends the capture unsorted (C's join_capture_trdn).
pub fn capture_trdn(t: Tables) {
    let mut cap = 0u32;
    for i in 0..t.id_count() {
        let (runtime, portable) = t.id(i);
        if portable == 0 {
            continue;
        }
        let o = c_api::object(runtime);
        if !ecos_type(o) {
            continue;
        }
        let Some(next) = c_api::reader().read::<u64>(o.offset(TRDN_NEXT)) else {
            continue;
        };
        if !t.push_trdn(&mut cap, &TrdnRecord { portable, next: f64::from_bits(next) }) {
            return;
        }
    }
    if t.trdn_count() > 1 {
        t.sort_trdn();
    }
    let k = keep_first(t.trdn_mut(), |r| r.portable);
    t.set_trdn_count(k);
}

/// The TRDN admission (native_gate_join_trdn): the session's time written where it differs (C's
/// join_admit_trdn).
pub fn admit_trdn(s: Tables, mine: Tables) {
    for counter in [&c_api::trdn_written, &c_api::trdn_equal, &c_api::trdn_missing] {
        counter.set(0);
    }
    if c_api::trdn_on.get() == 0 {
        return;
    }
    for r in s.trdn() {
        let o = c_api::object(c_api::runtime_of(mine, r.portable));
        if !ecos_type(o) {
            add(&c_api::trdn_missing);
            continue;
        }
        let written = c_api::poke(o.offset(TRDN_NEXT), &r.next.to_le_bytes()) != 0;
        add(if written { &c_api::trdn_written } else { &c_api::trdn_equal });
    }
}

/// NPCA records' order (C's join_npca_cmp).
pub fn npca_order(a: &NpcaRecord, b: &NpcaRecord) -> i32 {
    by_portable(a.portable, b.portable)
}

/// An NPC by runtime ID (the exact class), else NULL (C's join_npca_object).
fn npca_object(runtime: u64) -> Address {
    let o = c_api::object(runtime);
    let npc = image::address(NPC_VT).value();
    if !o.is_null() && c_api::reader().read::<usize>(o) == Some(npc) { o } else { Address::NULL }
}

/// NPCA: every keyed NPC whose flag or animation state is set, with the state's index and the stamps; sorted,
/// once per key; a table that cannot grow ends the capture unsorted (C's join_capture_npca).
pub fn capture_npca(t: Tables) {
    let reader = c_api::reader();
    let mut cap = 0u32;
    for i in 0..t.id_count() {
        let (runtime, portable) = t.id(i);
        if portable == 0 {
            continue;
        }
        let o = npca_object(runtime);
        if o.is_null() {
            continue;
        }
        // an ended person that a script still holds: X4 saves it, and it came back alive at the joiner
        if reader.read::<u8>(o.offset(component::LIFECYCLE))
            == Some(component_lifecycle::proposed::DEAD as u8)
        {
            let r = NpcaRecord { portable, flags: NPCA_DEAD, index: 0, stamps: [0; NPCA_BYTES] };
            if !t.push_npca(&mut cap, &r) {
                return;
            }
            continue;
        }
        let Some(active) = reader.read::<u8>(o.offset(NPCA_ACTIVE)) else {
            continue;
        };
        let Some(anim) = reader.read::<usize>(o.offset(NPC_SLOT)) else {
            continue;
        };
        if active == 0 && anim == 0 {
            continue;
        }
        let flags = u32::from(active != 0) | (u32::from(anim != 0) << 1);
        let mut r = NpcaRecord { portable, flags, index: 0, stamps: [0; NPCA_BYTES] };
        if anim != 0
            && let Some(index) = reader.read::<u64>(Address::new(anim).offset(NPCA_INDEX))
        {
            r.index = index as u32;
        }
        if !reader.read_into(o.offset(NPCA_STAMPS), &mut r.stamps) {
            continue;
        }
        if !t.push_npca(&mut cap, &r) {
            return;
        }
    }
    if t.npca_count() > 1 {
        t.sort_npca();
    }
    let k = keep_first(t.npca_mut(), |r| r.portable);
    t.set_npca_count(k);
}

/// The NPCA admission (native_gate_join_npca): a missing animation state made by X4's own call, then the flag
/// and the stamps written; an animation index other than the session's counted (C's join_admit_npca).
pub fn admit_npca(s: Tables, mine: Tables) {
    let reader = c_api::reader();
    for counter in [
        &c_api::npca_started,
        &c_api::npca_written,
        &c_api::npca_equal,
        &c_api::npca_missing,
        &c_api::npca_failed,
        &c_api::npca_index_differs,
    ] {
        counter.set(0);
    }
    if c_api::npca_on.get() == 0 {
        return;
    }
    for r in s.npca() {
        let o = npca_object(c_api::runtime_of(mine, r.portable));
        if o.is_null() {
            // a dead one that no script holds is not in the save
            if r.flags & NPCA_DEAD == 0 {
                add(&c_api::npca_missing);
            }
            continue;
        }
        if r.flags & NPCA_DEAD != 0 {
            let dead = component_lifecycle::proposed::DEAD as u8;
            let changed = c_api::poke(o.offset(component::LIFECYCLE), &[dead]) != 0;
            add(if changed { &c_api::npca_written } else { &c_api::npca_equal });
            continue;
        }
        // a failed read may leave part of the pointer written, as C's
        let mut anim = 0usize;
        let _ = read_in_place(reader, o.offset(NPC_SLOT), &mut anim);
        if r.flags & 2 != 0 && anim == 0 {
            c_api::npca_start(o);
            add(&c_api::npca_started);
            if !read_in_place(reader, o.offset(NPC_SLOT), &mut anim) || anim == 0 {
                add(&c_api::npca_failed);
                continue;
            }
        }
        let active = u8::from(r.flags & 1 != 0);
        let mut changed = c_api::poke(o.offset(NPCA_ACTIVE), &[active]) != 0;
        changed |= c_api::poke(o.offset(NPCA_STAMPS), &r.stamps) != 0;
        add(if changed { &c_api::npca_written } else { &c_api::npca_equal });
        let index = if anim != 0 { reader.read::<u64>(Address::new(anim).offset(NPCA_INDEX)) } else { None };
        if index.is_some_and(|index| index as u32 != r.index) {
            add(&c_api::npca_index_differs);
        }
    }
}

/// X4's object code counter (C's JOIN_CODE_COUNTER).
pub const CODE_COUNTER: u32 = 0x38f_0ae8;
/// The game's code seed (C's JOIN_CODE_SEED).
pub const CODE_SEED: u32 = 0x3d1_9860;
/// The engine class U::Engine (C's JOIN_ENGR_VTABLE).
pub const ENGR_VTABLE: u32 = 0x2ad_58f8;
/// A weapon's next weapon-mode update (C's JOIN_TURT_NEXT).
pub const TURT_NEXT: usize = 0x360;
/// A docking bay's undock flag (C's JOIN_BAYF_FLAG).
pub const BAYF_FLAG: usize = 0x36c;
/// The docking bay class (C's JOIN_BAYS_VT).
pub const BAYS_VT: u32 = 0x2ad_9ca0;
/// An engine's boost ramp: the time it was last integrated ...
const ENGR_RAMP_TIME: usize = 0x2f0;
/// ... and the ramp's word.
const ENGR_RAMP_WORD: usize = 0x2f8;
/// An engine's travel factor ...
const ENGR_TRAVEL_FACTOR: usize = 0x330;
/// ... and the time it was last integrated.
const ENGR_TRAVEL_TIME: usize = 0x338;
/// The code counter's wrap (2^24) and the seed's mask.
const CODE_WRAP: u32 = 0x100_0000;

/// X4's code counter or seed read into a zeroed word; a failed read may leave part of it written, as C's.
fn code_word(rva: u32) -> u32 {
    let mut word = 0u32;
    let _ = read_in_place(c_api::reader(), image::address(rva), &mut word);
    word
}

/// CODE: X4's code counter (at most 2^24) and the seed's low 24 bits, one record; nothing when either read
/// fails (C's join_capture_code).
pub fn capture_code(t: Tables) {
    let reader = c_api::reader();
    let Some(counter) = reader.read::<u32>(image::address(CODE_COUNTER)) else {
        return;
    };
    let Some(seed) = reader.read::<u32>(image::address(CODE_SEED)) else {
        return;
    };
    let r = CodeRecord { counter: counter.min(CODE_WRAP), seed: seed & (CODE_WRAP - 1) };
    let mut cap = 0u32;
    let _ = t.push_code(&mut cap, &r);
}

/// The CODE admission: the session's and the joiner's counter and seed kept for the status row; with
/// native_gate_join_code the session's counter written (C's join_admit_code).
pub fn admit_code(s: Tables) {
    c_api::code_written.set(0);
    c_api::code_own_counter.set(0);
    c_api::code_own_seed.set(0);
    let Some(r) = s.code().first().copied() else {
        return;
    };
    c_api::code_session_counter.set(r.counter);
    c_api::code_session_seed.set(r.seed);
    c_api::code_own_counter.set(code_word(CODE_COUNTER));
    c_api::code_own_seed.set(code_word(CODE_SEED) & (CODE_WRAP - 1));
    if c_api::code_on.get() != 0 && c_api::poke(image::address(CODE_COUNTER), &r.counter.to_le_bytes()) != 0 {
        c_api::code_written.set(1);
        c_api::codes_canonical();
    }
}

/// The code counter held over the in-window resume (CODE on): `begin` keeps it, the end counts the codes the
/// resume drew and puts the kept counter back (C's join_code_hold).
pub fn code_hold(begin: bool) {
    if c_api::code_on.get() == 0 {
        return;
    }
    let Some(c) = c_api::reader().read::<u32>(image::address(CODE_COUNTER)) else {
        return;
    };
    if begin {
        c_api::code_resume_held.set(c);
        c_api::code_resume_open.set(1);
        return;
    }
    if c_api::code_resume_open.get() == 0 {
        return;
    }
    c_api::code_resume_open.set(0);
    let held = c_api::code_resume_held.get();
    c_api::code_resume_draws.set(c.wrapping_sub(held) & (CODE_WRAP - 1));
    if c != held {
        let _ = c_api::poke(image::address(CODE_COUNTER), &held.to_le_bytes());
    }
    c_api::codes_canonical();
}

/// An engine: an object of the class U::Engine (C's join_engr_type).
pub fn engr_type(o: Address) -> bool {
    !o.is_null() && c_api::reader().read::<usize>(o) == Some(image::address(ENGR_VTABLE).value())
}

/// ENGR records' order (C's join_engr_cmp).
pub fn engr_order(a: &EngrRecord, b: &EngrRecord) -> i32 {
    by_portable(a.portable, b.portable)
}

/// An engine's two ramps read, or nothing when a read fails.
fn engr_read(o: Address, portable: u64) -> Option<EngrRecord> {
    let reader = c_api::reader();
    Some(EngrRecord {
        portable,
        ramp_time: f64::from_bits(reader.read::<u64>(o.offset(ENGR_RAMP_TIME))?),
        ramp_word: reader.read::<u64>(o.offset(ENGR_RAMP_WORD))?,
        travel_time: f64::from_bits(reader.read::<u64>(o.offset(ENGR_TRAVEL_TIME))?),
        travel_factor: reader.read::<u32>(o.offset(ENGR_TRAVEL_FACTOR))?,
        pad: 0,
    })
}

/// ENGR: every keyed engine's boost and travel ramps, sorted, once per key; a table that cannot grow ends the
/// capture unsorted (C's join_capture_engr).
pub fn capture_engr(t: Tables) {
    let mut cap = 0u32;
    for i in 0..t.id_count() {
        let (runtime, portable) = t.id(i);
        if portable == 0 {
            continue;
        }
        let o = c_api::object(runtime);
        if !engr_type(o) {
            continue;
        }
        let Some(r) = engr_read(o, portable) else {
            continue;
        };
        if !t.push_engr(&mut cap, &r) {
            return;
        }
    }
    if t.engr_count() > 1 {
        t.sort_engr();
    }
    let k = keep_first(t.engr_mut(), |r| r.portable);
    t.set_engr_count(k);
}

/// The ENGR admission (native_gate_join_engr): the session's stamps and factors written where they differ
/// (C's join_admit_engr).
pub fn admit_engr(s: Tables, mine: Tables) {
    for counter in [&c_api::engr_written, &c_api::engr_equal, &c_api::engr_missing] {
        counter.set(0);
    }
    if c_api::engr_on.get() == 0 {
        return;
    }
    for r in s.engr() {
        let o = c_api::object(c_api::runtime_of(mine, r.portable));
        if !engr_type(o) {
            add(&c_api::engr_missing);
            continue;
        }
        let mut changed = c_api::poke(o.offset(ENGR_RAMP_TIME), &r.ramp_time.to_le_bytes()) != 0;
        changed |= c_api::poke(o.offset(ENGR_RAMP_WORD), &r.ramp_word.to_le_bytes()) != 0;
        changed |= c_api::poke(o.offset(ENGR_TRAVEL_TIME), &r.travel_time.to_le_bytes()) != 0;
        changed |= c_api::poke(o.offset(ENGR_TRAVEL_FACTOR), &r.travel_factor.to_le_bytes()) != 0;
        add(if changed { &c_api::engr_written } else { &c_api::engr_equal });
    }
}

/// TURT records' order (C's join_turt_cmp; BAYF's sort uses it too).
pub fn turt_order(a: &TurtRecord, b: &TurtRecord) -> i32 {
    by_portable(a.portable, b.portable)
}

/// A weapon of SHOOT's classes.
fn turt_type(o: Address, classes: &[u32]) -> bool {
    !o.is_null() && views_weapons::shoot_rva(o, classes) != 0
}

/// TURT: every keyed weapon's next weapon-mode update, sorted, once per key; a table that cannot grow ends
/// the capture unsorted (C's join_capture_turt).
pub fn capture_turt(t: Tables) {
    let classes = c_api::shoot_weapon_vt();
    let mut cap = 0u32;
    for i in 0..t.id_count() {
        let (runtime, portable) = t.id(i);
        if portable == 0 {
            continue;
        }
        let o = c_api::object(runtime);
        if !turt_type(o, &classes) {
            continue;
        }
        let Some(next) = c_api::reader().read::<u64>(o.offset(TURT_NEXT)) else {
            continue;
        };
        if !t.push_turt(&mut cap, &TurtRecord { portable, next: f64::from_bits(next) }) {
            return;
        }
    }
    if t.turt_count() > 1 {
        t.sort_turt();
    }
    let k = keep_first(t.turt_mut(), |r| r.portable);
    t.set_turt_count(k);
}

/// The TURT admission: the session's time written where it differs (C's join_admit_turt).
pub fn admit_turt(s: Tables, mine: Tables) {
    for counter in [&c_api::turt_written, &c_api::turt_equal, &c_api::turt_missing] {
        counter.set(0);
    }
    let classes = c_api::shoot_weapon_vt();
    for r in s.turt() {
        let o = c_api::object(c_api::runtime_of(mine, r.portable));
        if !turt_type(o, &classes) {
            add(&c_api::turt_missing);
            continue;
        }
        let written = c_api::poke(o.offset(TURT_NEXT), &r.next.to_le_bytes()) != 0;
        add(if written { &c_api::turt_written } else { &c_api::turt_equal });
    }
}

/// A docking bay: an object of the bay class.
fn bayf_type(o: Address) -> bool {
    !o.is_null() && c_api::reader().read::<usize>(o) == Some(image::address(BAYS_VT).value())
}

/// BAYF: every keyed docking bay whose flag is not 1, sorted, once per key; a table that cannot grow ends the
/// capture unsorted (C's join_capture_bayf).
pub fn capture_bayf(t: Tables) {
    let mut cap = 0u32;
    for i in 0..t.id_count() {
        let (runtime, portable) = t.id(i);
        if portable == 0 {
            continue;
        }
        let o = c_api::object(runtime);
        if !bayf_type(o) {
            continue;
        }
        let Some(flag) = c_api::reader().read::<u8>(o.offset(BAYF_FLAG)).filter(|&f| f != 1) else {
            continue;
        };
        if !t.push_bayf(&mut cap, &BayfRecord { portable, flag: u32::from(flag), pad: 0 }) {
            return;
        }
    }
    if t.bayf_count() > 1 {
        t.sort_bayf();
    }
    let k = keep_first(t.bayf_mut(), |r| r.portable);
    t.set_bayf_count(k);
}

/// The BAYF admission: the session's flag written on the joiner's bay where it differs (C's
/// join_admit_bayf).
pub fn admit_bayf(s: Tables, mine: Tables) {
    for counter in [&c_api::bayf_written, &c_api::bayf_equal, &c_api::bayf_missing] {
        counter.set(0);
    }
    for r in s.bayf() {
        let o = c_api::object(c_api::runtime_of(mine, r.portable));
        if !bayf_type(o) {
            add(&c_api::bayf_missing);
            continue;
        }
        let written = c_api::poke(o.offset(BAYF_FLAG), &[r.flag as u8]) != 0;
        add(if written { &c_api::bayf_written } else { &c_api::bayf_equal });
    }
}
