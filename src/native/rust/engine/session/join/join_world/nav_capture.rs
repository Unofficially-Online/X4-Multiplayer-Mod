//! NAV, NAVT and KEYS of the census (session/join/join_world/navigation.h): a navigation controller as NAV holds it
//! (dues, cursor, both pathing state banks by role, references as portable keys) with its NAVT tail, the gate
//! modules' first-call tables as KEYS, and the records' orders. Every X4 read goes through the join's reader; a
//! value C reads into a record is read there in place, so a failed read leaves the record as C's.
use x4::Address;

use super::c_api::{self, Tables};
use super::health_read::read_in_place;
use super::records::*;
use crate::determinism::navigation::nav_cadence::had_call;

/// The probe due in the agent's probe block, a double (C's JOIN_NAV_PROBE_DUE).
pub const NAV_PROBE_DUE: usize = 0x3e0;
/// The probe switch byte in the agent's probe block (C's JOIN_NAV_PROBE_ON).
pub const NAV_PROBE_ON: usize = 0x3e8;
/// Where NAVT's vectors start in a bank (C's JOIN_NAVT_FROM).
pub const NAVT_FROM: usize = 0x60;
/// Where a bank's two references are (16 bytes).
const BANK_REFS: usize = 0xb0;
/// A bank's arrival time.
const BANK_ETA: usize = 0x150;
/// A bank's mode word.
const BANK_MODE: usize = 0xcc;
/// A bank's arrived, notified and layer bytes.
const BANK_ARRIVED: usize = 0x159;
/// The vectors NAV carries of each bank.
const NAV_VECTORS: usize = 6;

/// A runtime ID's portable key, 0 for none (C's join_nav_key: world_nav's resolver).
pub fn nav_key(runtime: u64) -> u64 {
    if runtime == 0 { 0 } else { c_api::portable_key(runtime) }
}

/// The N bytes of `bytes` at `at` (C's memcpy of a word out of a read block).
fn word<const N: usize>(bytes: &[u8], at: usize) -> [u8; N] {
    bytes[at..at + N].try_into().expect("a word inside the block")
}

/// The x, y and z lanes of 16-byte vectors from `from` in `bank` into `xyz`, three lanes per vector.
fn lanes(bank: &[u8], from: usize, xyz: &mut [u32]) {
    for (v, lane) in xyz.chunks_exact_mut(3).enumerate() {
        for (k, value) in lane.iter_mut().enumerate() {
            *value = u32::from_le_bytes(word(bank, from + 16 * v + 4 * k));
        }
    }
}

/// The due of the probe of the ship with the key `portable` is the session's, no longer the one its load drew: the ship
/// had its first guidance call, or nobody sets it anew (C's join_nav_probe_set).
fn probe_was_set(portable: u64) -> bool {
    let tables = c_api::first_call_tables();
    !tables.probe_armed || had_call(tables.probe, portable)
}

/// A navigation controller as NAV holds it, and with `tail` its NAVT record (C's join_nav_capture). False with the
/// refusal note naming the object.
pub fn nav_capture(
    object: Address,
    controller: Address,
    runtime: u64,
    portable: u64,
    r: &mut NavRecord,
    mut tail: Option<&mut NavtRecord>,
) -> bool {
    *r = NavRecord::ZERO;
    r.portable = portable;
    if let Some(tail) = tail.as_deref_mut() {
        *tail = NavtRecord { portable, xyz: [[0; NAVT_VECTORS * 3]; 2] };
    }
    let mut n = NavSnapshot::ZERO;
    if let Err(why) = c_api::nav_take(object, controller, runtime, &mut n) {
        return c_api::note_nav_why(portable, why);
    }
    c_api::nav_resolve(&mut n);
    let cursor = u32::from_le_bytes(word(&n.nav, 8));
    if cursor > 2 {
        return c_api::note_nav_cursor(portable, cursor);
    }
    r.refresh = u64::from_le_bytes(word(&n.nav, 0));
    r.params_due = u64::from_le_bytes(word(&n.nav, 12));
    r.params_on = n.nav[20];
    r.relation = if cursor == 2 { 2 } else { u32::from(cursor != n.links.read) };
    let reader = c_api::reader();
    let commands = Address::new(n.links.commands);
    let probe_read = read_in_place(reader, commands.offset(NAV_PROBE_DUE), &mut r.probe_due)
        && read_in_place(reader, commands.offset(NAV_PROBE_ON), &mut r.probe_on);
    if !probe_read {
        return c_api::note_nav_probe(portable);
    }
    // A probe that is off keeps a due of its own process, read only when it is re-armed: not carried. Nor is the due of a
    // ship that was never guided yet: X4 drew it while it loaded, and the first call sets it anew (nav_cadence).
    if r.probe_on == 0 || !probe_was_set(portable) {
        r.probe_due = 0;
    }
    for role in 0..2 {
        let p = (if role == 1 { n.links.write } else { n.links.read }) as usize;
        let bank = &n.banks[p];
        if let Some(tail) = tail.as_deref_mut() {
            lanes(bank, NAVT_FROM, &mut tail.xyz[role]);
        }
        let b = &mut r.bank[role];
        lanes(bank, 0, &mut b.xyz[..3 * NAV_VECTORS]);
        for j in 0..2 {
            b.refs[j] = n.bank_saved[p][j];
            let held = u64::from_le_bytes(word(bank, BANK_REFS + 8 * j));
            if held != 0 && b.refs[j] == 0 {
                r.flags |= 1 << (3 * role + j);
            }
        }
        b.eta = u64::from_le_bytes(word(bank, BANK_ETA));
        b.mode = u32::from_le_bytes(word(bank, BANK_MODE));
        b.arrived = bank[BANK_ARRIVED];
        b.notified = bank[BANK_ARRIVED + 1];
        b.layer = bank[BANK_ARRIVED + 2];
        b.pending_state = n.states[p];
        b.pending_ref = n.saved[p];
        b.pending_count = n.pending[p][1];
        if n.states[p] == NAV_UNKNOWN {
            r.flags |= 1 << (3 * role + 2);
        }
    }
    true
}

/// KEYS records' order: by table, then key (C's join_key_cmp).
pub fn key_order(a: &KeyRecord, b: &KeyRecord) -> i32 {
    (a.table, a.key).cmp(&(b.table, b.key)) as i32
}

/// NAVT records' order: by portable key (C's join_navt_cmp).
pub fn navt_order(a: &NavtRecord, b: &NavtRecord) -> i32 {
    a.portable.cmp(&b.portable) as i32
}

/// SHIELD records' order: by portable key (C's join_shield_cmp).
pub fn shield_order(a: &ShieldRecord, b: &ShieldRecord) -> i32 {
    a.portable.cmp(&b.portable) as i32
}

/// NAV records' order: by portable key (C's join_nav_cmp).
pub fn nav_order(a: &NavRecord, b: &NavRecord) -> i32 {
    a.portable.cmp(&b.portable) as i32
}

/// ATTN records' order: by portable key (C's join_attn_cmp).
pub fn attn_order(a: &AttnRecord, b: &AttnRecord) -> i32 {
    a.portable.cmp(&b.portable) as i32
}

/// One KEYS record appended; false with the note "memory".
fn push_key(t: Tables, cap: &mut u32, k: KeyRecord) -> bool {
    t.push_key(cap, &k) || c_api::note_text(c"memory")
}

/// Every non-empty slot of an armed first-call table as KEYS records of `table`.
fn push_table(t: Tables, cap: &mut u32, armed: bool, keys: &[u64], table: u32) -> bool {
    if !armed {
        return true;
    }
    keys.iter().filter(|&&key| key != 0).all(|&key| push_key(t, cap, KeyRecord { key, table, actor: 0 }))
}

/// KEYS: the first-call tables of the armed gate modules, sorted by (table, key) (C's join_capture_keys). False
/// with the refusal note: memory, an actor without a portable key, or a key twice.
pub fn capture_keys(t: Tables) -> bool {
    let mut cap = 0u32;
    let tables = c_api::first_call_tables();
    let all_pushed = push_table(t, &mut cap, tables.attention_armed, tables.attention, KEYS_ATTENTION_ALL)
        && push_table(t, &mut cap, tables.probe_armed, tables.probe, KEYS_NAV_PROBE)
        && push_table(t, &mut cap, tables.params_armed, tables.params, KEYS_NAV_PARAMS);
    if !all_pushed {
        return false;
    }
    for a in 0..c_api::ACTORS {
        for nav in [false, true] {
            // A slot whose object is gone carries nothing. A live actor without a portable ID refuses.
            let started = if nav { c_api::nav_initialized(a) } else { c_api::attention_initialized(a) };
            let runtime = c_api::actor_id(a);
            if !started || runtime == 0 {
                continue;
            }
            let key = c_api::portable_key(runtime);
            if key == 0 {
                return c_api::note_keys_actor(a + 1, nav);
            }
            let table = if nav { KEYS_NAV_ACTOR } else { KEYS_ATTENTION_ACTOR };
            if !push_key(t, &mut cap, KeyRecord { key, table, actor: a + 1 }) {
                return false;
            }
        }
    }
    let keys = t.keys_mut();
    if !keys.is_empty() {
        x4::crt::sort(keys, key_order);
    }
    match keys.windows(2).find(|pair| key_order(&pair[1], &pair[0]) == 0) {
        Some(pair) => c_api::note_keys_duplicate(pair[1].table, pair[1].key),
        None => true,
    }
}
