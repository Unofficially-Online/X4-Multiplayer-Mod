//! The census table's first build: saved rows from the portable identities, a joiner's gone rows, created rows
//! and the SHA-256 streams (C: world_hash_init).
use x4::data::universe_id_map;
use x4::{CText, RunTable, image};

use super::c_api::{
    created_enabled, created_runtime_of, created_take_rows, dock_pins, gone_keys, identities_ready,
    identity_capacity, identity_count, identity_runtime, identity_saved, pin_ok, row_keys,
};
use super::state::{STATE, stage};
use super::types::{CREATED_MAX, DOMAINS, Item};

/// The pinned bytes of X4's object find, which the census calls for every row.
const FIND_SHA: &core::ffi::CStr = c"de126e38d2532250fc386f851f355cdb4812bf6b4507ace0549728e27505f268";
/// Bytes of the find the pin covers.
const FIND_PIN_BYTES: u32 = 32;

/// Whether the key is a created object's (its high bit).
fn is_created(key: u64) -> bool {
    key >> 63 != 0
}

// The callers take the rows' slice once per table, never per key: `with` asks VirtualQuery each call, whose
// kernel cost grows with the table's pages; one per gone key froze a joiner's first census for minutes.
/// Whether the sorted saved `rows` hold `key` (binary search by saved key); the rows come once per table.
/// Even the noted room falls back to that query for a table `ROOMS` does not list.
fn holds(rows: &[Item], key: u64) -> bool {
    rows.binary_search_by_key(&key, |row| row.saved).is_ok()
}

/// Sort the first `count` rows of `table` by saved key.
fn rows_sort(table: RunTable<Item>, count: usize) {
    table.with_rows_mut(count, |rows| rows.sort_unstable_by_key(|row| row.saved));
}

/// Take the identities' rows into a table of `count`, sorted; false when the table or the rows fall short.
fn saved_rows_take(count: u32) -> bool {
    let Some(items) = RunTable::<Item>::allocate(count as usize) else {
        STATE.tables.items.set(None);
        return false;
    };
    STATE.tables.items.set(Some(items));
    crate::diagnostics::mem_count::buffer(&STATE.tables.items);
    crate::diagnostics::mem_count::buffer(&STATE.tables.changed);
    crate::diagnostics::mem_count::buffer(&STATE.tables.created);
    // Fast path: when world_identity already built its sorted reverse index at seal, copy directly into the
    // zeroed VirtualAlloc pages (touching only `runtime` and `saved`) without scanning 4M slots or re-sorting 178 MB.
    let base_count = STATE.census.count.get();
    if base_count == 0
        && crate::determinism::creation::world_identity::visit_sorted(count, |rev| {
            items.with_rows_mut(count as usize, |rows| {
                for (row, entry) in rows.iter_mut().zip(rev) {
                    row.runtime = entry.runtime;
                    row.saved = entry.saved;
                }
            });
        })
    {
        STATE.census.count.set(count);
        return true;
    }
    // Fallback (unsealed tables in unit tests): scan the identity table and sort.
    let filled = items.with_rows_mut(count as usize, |rows| {
        let mut taken = base_count as usize;
        for i in 0..identity_capacity() {
            let runtime = identity_runtime(i);
            if runtime != 0 {
                let row = rows.get_mut(taken)?;
                row.runtime = runtime;
                row.saved = identity_saved(i);
                taken += 1;
            }
        }
        Some(taken)
    });
    let Some(filled) = filled else {
        STATE.census.count.set(count);
        return false;
    };
    STATE.census.count.set(filled as u32);
    if STATE.census.count.get() != count {
        return false;
    }
    rows_sort(items, count as usize);
    true
}

// Windows is asked once in all (the grown table's allocation notes its room): the copy and both passes take
// each table's rows as one counted slice, never a room per key (`with` / `with_mut` query the whole table).
/// Add the joiner's gone rows it lacks: the table grows by exactly those; false when the new table fails.
/// One VirtualQuery in all (see above); `set_at` checks the room per row.
fn gone_rows_add(gone: &[u64], count: u32) -> bool {
    let saved = count as usize;
    let old = STATE.tables.items.get().expect("world_hash_items");
    let looked_up = gone.iter().filter(|&&key| !is_created(key)).count() as u32;
    let missing = old.with_rows(saved, |rows| {
        gone.iter().filter(|&&key| !is_created(key) && !holds(rows, key)).count() as u32
    });
    STATE.tables.gone_dupes.set(STATE.tables.gone_dupes.get() + (looked_up - missing));
    if missing == 0 {
        return true;
    }
    let all = saved + missing as usize;
    let Some(grown) = RunTable::<Item>::allocate(all) else {
        return false;
    };
    let added = old.with_rows(saved, |from| {
        grown.with_rows_mut(all, |to| {
            let (kept, tail) = to.split_at_mut(saved);
            kept.copy_from_slice(from);
            let lacking = gone.iter().filter(|&&key| !is_created(key) && !holds(from, key));
            let mut added = 0usize;
            for (row, &key) in tail.iter_mut().zip(lacking) {
                *row = Item::row(0, key);
                added += 1;
            }
            added as u32
        })
    });
    old.release();
    STATE.tables.items.set(Some(grown));
    STATE.census.count.set(count + added);
    STATE.tables.gone_added.set(STATE.tables.gone_added.get() + added);
    true
}

/// Append an absent row of `key` to the created rows.
fn created_row_add(created: RunTable<Item>, key: u64) {
    let at = STATE.census.created_count.get();
    created.set_at(at as usize, Item::row(0, key));
    STATE.census.created_count.set(at + 1);
}

/// The created rows: a joiner's gone created objects, the rows the session held at T, sorted.
fn created_rows_take(gone: &[u64], gone_created: u32) -> bool {
    stage(c"created_saved_range");
    let count = STATE.census.count.get();
    let items = STATE.tables.items.get().expect("world_hash_items");
    if is_created(items.at(count as usize - 1).saved) {
        return false;
    }
    let created = RunTable::<Item>::allocate(CREATED_MAX as usize);
    STATE.tables.created.set(created);
    let Some(created) = created else {
        return false;
    };
    if gone_created > CREATED_MAX {
        return false;
    }
    for &key in gone.iter().filter(|&&key| is_created(key)) {
        if created_runtime_of(key) != 0 {
            STATE.tables.gone_dupes.set(STATE.tables.gone_dupes.get() + 1);
            continue;
        }
        created_row_add(created, key);
        STATE.tables.gone_added.set(STATE.tables.gone_added.get() + 1);
    }
    let rows = row_keys();
    stage(c"joiner_rows");
    if !rows.is_empty() {
        let taken = created_take_rows(rows);
        if taken < 0 {
            return false;
        }
        STATE.tables.rows_taken.set(taken as u64);
    }
    STATE.tables.rows_left_out.set(0);
    for &key in rows {
        if key != 0 && created_runtime_of(key) == 0 {
            if STATE.census.created_count.get() >= CREATED_MAX {
                return false;
            }
            created_row_add(created, key);
            STATE.tables.rows_left_out.set(STATE.tables.rows_left_out.get() + 1);
        }
    }
    if STATE.census.created_count.get() > 1 {
        rows_sort(created, STATE.census.created_count.get() as usize);
    }
    true
}

/// Give the module's streams back: x4::crypto has 64 in all, and BCrypt's handles could be left behind.
fn sha_close() {
    let held = [STATE.sha.row.get(), STATE.sha.nav.get()];
    for stream in held.into_iter().chain(STATE.sha.roots.get()).flatten() {
        stream.destroy();
    }
    STATE.sha.row.set(None);
    STATE.sha.nav.set(None);
    for slot in 0..DOMAINS {
        STATE.sha.roots.set_at(slot, None);
    }
}

/// Open the SHA-256 provider and the row, root and nav-less hash objects, in the place of those held.
fn sha_open() -> bool {
    sha_close();
    let Some(algorithm) = x4::crypto::Sha256Algorithm::open() else {
        return false;
    };
    STATE.sha.algorithm.set(Some(algorithm));
    let Some(row) = algorithm.create_hash() else {
        return false;
    };
    STATE.sha.row.set(Some(row));
    for slot in 0..DOMAINS {
        let Some(root) = algorithm.create_hash() else {
            return false;
        };
        STATE.sha.roots.set_at(slot, Some(root));
    }
    true
}

// The native tests that build a table by hand (test_world_reader.h) take the streams the same way.
x4::c_api_function! { [] x4whash sha_open_c() -> i32 = i32::from(sha_open()) }
x4::c_api_function! { [] x4whash sha_close_c() = sha_close() }

/// Build the table at the first capture: saved rows, a joiner's gone rows, created rows, the SHA-256 streams
/// (C: world_hash_init); false with the stage set where it stopped.
pub fn init() -> bool {
    let identities = identity_count();
    if !identities_ready()
        || identities <= 0
        || identities > i64::from(identity_capacity() / 2)
        || !pin_ok(image::address(universe_id_map::function::FIND.rva), FIND_PIN_BYTES, CText::of(FIND_SHA))
        || !dock_pins()
    {
        return false;
    }
    let count = identities as u32;
    let gone = gone_keys();
    let gone_created = gone.iter().filter(|&&key| is_created(key)).count() as u32;
    STATE.tables.gone_added.set(0);
    STATE.tables.gone_dupes.set(0);
    if !saved_rows_take(count) || !gone_rows_add(gone, count) {
        return false;
    }
    let changed = RunTable::<u32>::allocate((STATE.census.count.get() + CREATED_MAX) as usize);
    STATE.tables.changed.set(changed);
    if changed.is_none() {
        return false;
    }
    stage(c"gone_rows");
    if gone_created != 0 && !created_enabled() {
        return false;
    }
    let all = STATE.census.count.get();
    let items = STATE.tables.items.get().expect("world_hash_items");
    if STATE.tables.gone_added.get() != 0 {
        rows_sort(items, all as usize);
    }
    let dupes =
        items.with_rows(all as usize, |rows| rows.windows(2).any(|pair| pair[0].saved == pair[1].saved));
    if dupes {
        return false;
    }
    if created_enabled() && !created_rows_take(gone, gone_created) {
        return false;
    }
    sha_open()
}

/// The joiner's gone-key lookups (the R7mra first-census hang).
#[cfg(test)]
mod gone_rows_tests {
    use super::{Item, RunTable, STATE, gone_rows_add, holds};

    /// Queries other tests may add meanwhile: the counter is process-wide and the tests run on parallel threads.
    /// Far below one per key (ROUNDS present + ROUNDS absent keys).
    const OTHER_TESTS: u64 = 16;

    /// Saved rows in the table (2, 4, 6, ...: a joiner's census table of tens of MB, as in a real join).
    const SAVED: u32 = 50_000;
    /// The gone keys looked up: the cap on the loop (one present and one absent key each round).
    const ROUNDS: u64 = 2_048;

    // The bug this guards: a VirtualQuery over the whole table per gone key, twice (minutes at 100 %).
    /// A joiner's first census: every gone key is looked up in the saved rows without asking Windows for the
    /// table's room (each ask's kernel cost grew with the table's pages).
    #[test]
    fn gone_rows_ask_windows_nothing_per_key() {
        let table = RunTable::<Item>::allocate(SAVED as usize).expect("census table");
        for i in 0..SAVED {
            table.set_at(i as usize, Item::row(u64::from(i) + 1, 2 * (u64::from(i) + 1)));
        }
        STATE.tables.items.set(Some(table));
        STATE.census.count.set(SAVED);
        STATE.tables.gone_dupes.set(0);
        STATE.tables.gone_added.set(0);
        let mut gone = [0u64; 2 * ROUNDS as usize];
        for (i, pair) in gone.chunks_exact_mut(2).enumerate() {
            let i = i as u64 + 1;
            pair.copy_from_slice(&[2 * i, 2 * i + 1]);
        }

        let before = x4::os::committed_queries();
        let found =
            table.with_rows(SAVED as usize, |rows| holds(rows, 2 * u64::from(SAVED)) && !holds(rows, 3));
        assert!(found);
        assert!(x4::os::committed_queries() - before <= OTHER_TESTS, "a lookup asked Windows for the room");

        let before = x4::os::committed_queries();
        assert!(gone_rows_add(&gone, SAVED));
        // One query of its own (the grown table's allocation notes its room); one per key would be >= ROUNDS.
        assert!(x4::os::committed_queries() - before <= 1 + OTHER_TESTS, "gone rows asked Windows per key");
        assert_eq!(STATE.tables.gone_dupes.get(), ROUNDS as u32);
        assert_eq!(STATE.tables.gone_added.get(), ROUNDS as u32);
        assert_eq!(STATE.census.count.get(), SAVED + ROUNDS as u32);
        let grown = STATE.tables.items.get().expect("grown table");
        assert_eq!(grown.at(SAVED as usize).saved, 3);
        assert_eq!(grown.at(SAVED as usize).runtime, 0);

        STATE.tables.items.set(None);
        STATE.census.count.set(0);
        grown.release();
    }
}
