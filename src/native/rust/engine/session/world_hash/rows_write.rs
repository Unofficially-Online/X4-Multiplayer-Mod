//! The census's text rows: the spread status, the nav-only hash and its status, and the watches' WORLD_HEALTH
//! and WORLD_CONTROLLER rows (C: world_spread_status, world_nav_hash, world_nav_status, world_health_row,
//! world_controller_row).
use x4::data::{component, navigation_agent, navigation_controller, positional, timer, universe_id};
use x4::{Address, Row, image, os};

use super::c_api::{find_call, portable_resolver, reader, shield_state_now, x4_find};
use super::nav_hash_compute::compute;
use super::nav_pins_verify::pins_verify;
use super::state::{STATE, nav_stage};

/// Append `bytes` as lowercase hex pairs.
pub fn append_hex_bytes(row: &mut Row<'_>, bytes: &[u8]) {
    for &b in bytes {
        row.append_hex_digits(u32::from(b), 2);
    }
}

/// WORLD_HASH_SPREAD: cycles, parts, part and cycle times, the open cycle, the rows read absent as the camera
/// anchor's.
pub fn spread_status(row: &mut Row<'_>) {
    let s = &STATE.spread;
    let c = &STATE.capture;
    row.append_text("cycles=").append_u64(s.cycles.get());
    row.append_text(" early=").append_u64(s.early.get());
    row.append_text(" cancels=").append_u64(s.cancels.get());
    row.append_text(" parts=").append_u64(s.parts.get());
    row.append_text(" part_us=").append_u64(s.part_us.get());
    row.append_text(" max_part_us=").append_u64(s.part_max_us.get());
    row.append_text(" cycle_us=").append_u64(s.cycle_us.get());
    row.append_text(" max_cycle_us=").append_u64(s.cycle_max_us.get());
    row.append_text(" open=").append_int(c.is_open.get());
    row.append_text(" first=").append_u64(s.first.get());
    row.append_text(" publish=").append_u64(s.publish.get());
    row.append_text(" next=").append_uint(c.next.get()).append_text("/").append_uint(c.total.get());
    row.append_text(" view_left=").append_u64(c.view_left.get());
    super::rows_skip::status(row);
}

/// The nav-only status: hashes, index size, gone and moved rows, times and the stage.
pub fn nav_status(row: &mut Row<'_>) {
    let nav = &STATE.nav;
    row.append_text("hashes=").append_u64(nav.hashes.get());
    row.append_text(" index=").append_uint(nav.index_count.get());
    row.append_text(" gone=").append_u64(nav.gone.get());
    row.append_text(" moved=").append_u64(nav.moved.get());
    row.append_text(" last_us=").append_u64(nav.last_us.get());
    row.append_text(" max_us=").append_u64(nav.max_us.get());
    row.append_text(" stage=").append_ctext(nav.stage.get());
}

/// After a schema-2 capture, between captures: the hash of the indexed navigation parts; the raw hash and its
/// time, or None with the nav stage set.
pub fn nav_hash(tick: u64) -> Option<[u8; 32]> {
    nav_stage(c"no_capture");
    let census = &STATE.census;
    if census.schema.get() != 2
        || census.scans.get() == 0
        || census.failures.get() != 0
        || tick <= census.tick.get()
    {
        return None;
    }
    nav_stage(c"nav_layout_pins");
    if !pins_verify() {
        return None;
    }
    let map = image::load_global(&universe_id::global::MAP);
    nav_stage(c"map");
    if map.is_null() {
        return None;
    }
    let t0 = os::performance_counter();
    let raw = compute(x4_find(), map, portable_resolver())?;
    let t1 = os::performance_counter();
    let frequency = os::performance_frequency();
    let us = (t1.wrapping_sub(t0).wrapping_mul(1_000_000) / frequency) as u64;
    STATE.nav.last_us.set(us);
    STATE.nav.max_us.set(us.max(STATE.nav.max_us.get()));
    STATE.nav.hashes.set(STATE.nav.hashes.get() + 1);
    Some(raw)
}

/// NAV_1:tick:count:sha256 (C: the text world_nav_hash writes).
pub fn nav_text(row: &mut Row<'_>, tick: u64, raw: &[u8; 32]) {
    row.append_text("NAV_1:")
        .append_u64(tick)
        .append_text(":")
        .append_uint(STATE.nav.index_count.get())
        .append_text(":");
    append_hex_bytes(row, raw);
}

/// Watch `index`'s object now, through the rows' find; None when the watch has no object (or another one).
fn watch_object(index: usize, map: Address) -> Address {
    let watch = STATE.watches.at(index);
    let object = if !map.is_null() && watch.runtime != 0 {
        // The tests' find, else X4's.
        find_call(STATE.hooks.health_find.get().or(x4_find()), map, watch.runtime, universe_id_map_flag())
    } else {
        Address::NULL
    };
    if !object.is_null()
        && reader().read::<u64>(object.offset(component::RUNTIME_ID.offset)) != Some(watch.runtime)
    {
        return Address::NULL;
    }
    object
}

/// The find's mode for a component.
fn universe_id_map_flag() -> u32 {
    x4::data::universe_id_map::proposed::FIND_COMPONENT_FLAG
}

/// The checks every watch row makes first: a watch at `index`, a capture, no failure.
fn watch_rows_ok(index: u32) -> bool {
    index < STATE.watch_count.get() && STATE.census.scans.get() != 0 && STATE.census.failures.get() == 0
}

/// WORLD_HEALTH of watch `index` at `tick` into `out` (snprintf's count, 0 on a failed read or no room;
/// `out` untouched on the early answers).
pub fn health_row(index: u32, tick: u64, out: &mut [u8]) -> i32 {
    if !watch_rows_ok(index) || out.is_empty() {
        return 0;
    }
    let reader = reader();
    let Some(map) = reader.read::<usize>(image::address(universe_id::global::MAP.rva)) else {
        return 0;
    };
    let Some(now) = reader.read::<u64>(image::address(timer::global::GAME_TIME.rva)) else {
        return 0;
    };
    let watch = STATE.watches.at(index as usize);
    let object = watch_object(index as usize, Address::new(map));
    let mut shield = [0u8; 192];
    let mut hull = 0u64;
    if !object.is_null() {
        let Some(read) = reader.read::<u64>(object.offset(component::proposed::HULL)) else {
            return 0;
        };
        hull = read;
        if !shield_state_now(object, &mut shield) {
            return 0;
        }
    }
    let capacity = out.len();
    let mut row = Row::begin(out);
    row.append_text("tick=").append_u64(tick).append_text(" id=").append_hex_u64_digits(watch.saved, 16);
    if object.is_null() {
        row.append_text(" present=0 time=").append_hex_u64_digits(now, 16).append_text(" hull=- shield=-");
    } else {
        let length = shield.iter().position(|&b| b == 0).unwrap_or(shield.len());
        row.append_text(" present=1 time=").append_hex_u64_digits(now, 16);
        row.append_text(" hull=")
            .append_hex_u64_digits(hull, 16)
            .append_text(" shield=")
            .append_chars(&shield[..length]);
    }
    let n = row.length();
    if n > 0 && (n as usize) < capacity { n } else { 0 }
}

/// WORLD_CONTROLLER of watch `index` at `tick` into `out`: the controller's first 0xf0 bytes, then the object's
/// attention, the agent's two pending entries and both banks' timing words (C: world_controller_row).
pub fn controller_row(index: u32, tick: u64, out: &mut [u8]) -> i32 {
    if !watch_rows_ok(index) || out.is_empty() {
        return 0;
    }
    let reader = reader();
    let Some(map) = reader.read::<usize>(image::address(universe_id::global::MAP.rva)) else {
        return 0;
    };
    let watch = STATE.watches.at(index as usize);
    let object = watch_object(index as usize, Address::new(map));
    let mut controller = Address::NULL;
    let mut vtable = 0usize;
    let mut bytes = [0u8; navigation_controller::proposed::SIZE as usize];
    if !object.is_null() {
        let Some(found) = reader.read::<usize>(object.offset(positional::MOVEMENT_CONTROLLER)) else {
            return 0;
        };
        controller = Address::new(found);
        if !controller.is_null() {
            match reader.read::<usize>(controller) {
                Some(v) => vtable = v,
                None => return 0,
            }
            if !reader.read_into(controller, &mut bytes) {
                return 0;
            }
        }
    }
    let mut extra = [0u8; 4 + 32 + 2 * 16];
    let mut extra_length = 0;
    if !object.is_null()
        && !controller.is_null()
        && reader.read_into(object.offset(component::ATTENTION.offset), &mut extra[..4])
    {
        extra_length = 4;
        if let Some(agent) = reader.read::<usize>(controller.offset(navigation_controller::AGENT))
            && agent != 0
            && agent & 7 == 0
        {
            let agent = Address::new(agent);
            let banks = agent.offset(navigation_agent::STATE_BANKS);
            if reader.read_into(agent.offset(navigation_agent::TRANSITIONS), &mut extra[4..36])
                && reader.read_into(
                    banks.offset(x4::data::pathing_state::APPROACHING_WAYPOINT_TIME),
                    &mut extra[36..52],
                )
                && reader.read_into(
                    banks.offset(
                        x4::data::pathing_state::BANK_SIZE as usize
                            + x4::data::pathing_state::APPROACHING_WAYPOINT_TIME,
                    ),
                    &mut extra[52..68],
                )
            {
                extra_length = extra.len();
            }
        }
    }
    let ctl = if controller.is_null() { 0 } else { image::rva900_of(Address::new(vtable)) as u32 };
    let size = out.len();
    let mut row = Row::begin(out);
    row.append_text("tick=").append_u64(tick).append_text(" id=").append_hex_u64_digits(watch.saved, 16);
    row.append_text(" present=").append_int(i32::from(!object.is_null()));
    row.append_text(" ctl=").append_hex_digits(ctl, 8).append_text(" bytes=");
    let n = row.length();
    if n < 0 || n as usize + bytes.len() * 2 + 8 + extra.len() * 2 >= size {
        return 0;
    }
    let mut row = Row::continue_at(&mut out[n as usize..]);
    if !controller.is_null() {
        append_hex_bytes(&mut row, &bytes);
    }
    if extra_length != 0 {
        row.append_text(" extra=");
    }
    append_hex_bytes(&mut row, &extra[..extra_length]);
    n + row.length()
}
