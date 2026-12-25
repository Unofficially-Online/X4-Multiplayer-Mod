//! The census's Lua methods (C: session/world_hash/world_hash_lua.h): captures, the spread census, record
//! files, the nav-only hash, WORLD_STATIC ticks, the changed rows and the watches' rows.
use x4::lua::Lua;
use x4::{Row, float, math};

use super::c_api::{accept_ui, boot_ready, issued_tick, static_sink_set, ui_thread, x4_find};
use super::captures_compute::{capture, spread_step};
use super::items_read::{changed_at, item_at};
use super::records_write;
use super::rows_write::{
    append_hex_bytes, controller_row, health_row, nav_hash, nav_status, nav_text, spread_status,
};
use super::state::STATE;
use super::statics_write::tick_add;
use super::texts_write::text_bytes;
use super::types::{DOMAIN_NAMES, DOMAINS, PAGE_ROWS, RECORD_KEEP_MAX, SUMMARY_BYTES, TIMING_BYTES};
use super::watches_set;
use crate::perf::pipe_checks::census;

/// Windows' MAX_PATH: the record prefix leaves eight characters of it.
pub const MAX_PATH: usize = 260;

/// Whether `number` is a finite whole number.
fn whole(number: f64) -> bool {
    number.is_finite() && math::floor(number) == number
}

/// Push the bytes written by a row of capacity `capacity` when it fit, else nil.
fn push_fitting(lua: &mut Lua, out: &[u8], n: i32) {
    if n > 0 && (n as usize) < out.len() {
        lua.push_text(&out[..n as usize]);
    } else {
        lua.push_nil();
    }
}

/// gate.world_watch(key): watch a saved key (16 hex digits) before the first capture; 1 or 0.
pub fn watch(lua: &mut Lua) -> i32 {
    let text = lua.text(1);
    let length = text.map_or(0, <[u8]>::len);
    let ok = accept_ui() && watches_set::add(text, length);
    lua.push_flag(ok);
    1
}

/// gate.world_detail(i): 0 = the count of watch domains; i = one watch domain's hashed bytes at the last capture.
pub fn detail(lua: &mut Lua) -> i32 {
    let number = lua.number(1);
    let census = &STATE.census;
    if !accept_ui() || !whole(number) || number < 0.0 || census.scans.get() == 0 || census.failures.get() != 0
    {
        lua.push_nil();
        return 1;
    }
    let count = STATE.watch_count.get() * DOMAINS as u32;
    if number == 0.0 {
        lua.push_number(f64::from(count));
        return 1;
    }
    if number > f64::from(count) {
        lua.push_nil();
        return 1;
    }
    let index = float::to_u32_c(number) - 1;
    let domain = (index % DOMAINS as u32) as usize;
    let watch = STATE.watches.at((index / DOMAINS as u32) as usize);
    let data = &watch.data[domain];
    let mut out = [0u8; 2300];
    let mut row = Row::begin(&mut out);
    row.append_text("tick=")
        .append_u64(census.tick.get())
        .append_text(" id=")
        .append_hex_u64_digits(watch.saved, 16);
    row.append_text(" domain=").append_text(DOMAIN_NAMES[domain]).append_text(" bytes=");
    let n = row.length();
    if n < 0 || n as usize + data.length as usize * 2 >= out.len() {
        lua.push_nil();
        return 1;
    }
    let mut row = Row::continue_at(&mut out[n as usize..]);
    append_hex_bytes(&mut row, &data.data[..data.length as usize]);
    let end = n as usize + data.length as usize * 2;
    lua.push_text(&out[..end]);
    1
}

/// A watch row method: 0 = the watch count; i = watch i's row now from `row_of` into `out`, or nil.
fn watch_row(lua: &mut Lua, out: &mut [u8], row_of: fn(u32, u64, &mut [u8]) -> i32) -> i32 {
    let number = lua.number(1);
    if !accept_ui() || !whole(number) || number < 0.0 {
        lua.push_nil();
        return 1;
    }
    if number == 0.0 {
        lua.push_number(f64::from(STATE.watch_count.get()));
        return 1;
    }
    let mut n = 0;
    if number <= f64::from(STATE.watch_count.get()) {
        n = row_of(float::to_u32_c(number) - 1, issued_tick(), out);
    }
    if n > 0 {
        lua.push_text(&out[..n as usize]);
    } else {
        lua.push_nil();
    }
    1
}

/// gate.world_controller(i): 0 = the watch count; i = watch i's WORLD_CONTROLLER row now (diagnostic).
pub fn controller(lua: &mut Lua) -> i32 {
    let mut out = [0u8; 1024];
    watch_row(lua, &mut out, controller_row)
}

/// gate.world_health(i): 0 = the watch count; i = watch i's WORLD_HEALTH row now.
pub fn health(lua: &mut Lua) -> i32 {
    let mut out = [0u8; 320];
    watch_row(lua, &mut out, health_row)
}

/// gate.world_banks(): the bank phase before and after the last capture's rows.
pub fn banks(lua: &mut Lua) -> i32 {
    let census = &STATE.census;
    if x4::os::thread_id() != ui_thread() || census.scans.get() == 0 || census.failures.get() != 0 {
        lua.push_nil();
        return 1;
    }
    let before = STATE.capture.banks_before.get();
    let after = STATE.capture.banks_after.get();
    let mut out = [0u8; 160];
    let mut row = Row::begin(&mut out);
    row.append_text("tick=").append_u64(census.tick.get());
    row.append_text(" read_before=")
        .append_uint(before.read)
        .append_text(" write_before=")
        .append_uint(before.write);
    row.append_text(" read_after=")
        .append_uint(after.read)
        .append_text(" write_after=")
        .append_uint(after.write);
    let n = row.length() as usize;
    lua.push_text(&out[..n.min(out.len() - 1)]);
    1
}

/// Push nil and the failure text, counting the failure.
fn push_failure(lua: &mut Lua) -> i32 {
    let mut error = [0u8; 128];
    let mut row = Row::begin(&mut error);
    row.append_text("saved=").append_hex_u64_digits(STATE.census.failure_id.get(), 16);
    row.append_text(" stage=").append_ctext(STATE.census.stage.get());
    let length = error.iter().position(|&b| b == 0).unwrap_or(error.len());
    STATE.census.failures.set(STATE.census.failures.get() + 1);
    lua.push_nil();
    lua.push_text(&error[..length]);
    2
}

/// Push the last capture's summary text.
fn summary_push(lua: &mut Lua) {
    let text: [u8; SUMMARY_BYTES] = text_bytes(&STATE.tables.summary);
    let length = text.iter().position(|&b| b == 0).unwrap_or(text.len());
    lua.push_text(&text[..length]);
}

/// A full capture of `schema` at the step's tick: the summary, or nil and the failure.
fn capture_schema(lua: &mut Lua, schema: u32) -> i32 {
    let number = lua.number(1);
    if !accept_ui()
        || !boot_ready()
        || !number.is_finite()
        || number < 1.0
        || number != issued_tick() as f64
        || !capture(float::to_u64_c(number), schema)
    {
        return push_failure(lua);
    }
    summary_push(lua);
    1
}

/// gate.world_capture(tick): a full schema-1 capture.
pub fn capture_v1(lua: &mut Lua) -> i32 {
    capture_schema(lua, 1)
}

/// gate.world_capture_nav_v2(tick): a full schema-2 capture.
pub fn capture_nav_v2(lua: &mut Lua) -> i32 {
    capture_schema(lua, 2)
}

/// gate.world_capture_spread(tick, first, publish, finish, schema): one part of the spread census; the summary
/// once published, 0 while it reads on, nil and the failure. A sixth argument 1 only hands a part in the middle of
/// its cycle to the lane beside the frame thread (`perf::pipe_checks::census`: 1, or 0 when it stays here), 2 waits
/// for that part and answers for it.
pub fn capture_spread(lua: &mut Lua) -> i32 {
    let tick = lua.number(1);
    let first = lua.number(2);
    let publish = lua.number(3);
    let finish = lua.number(4);
    let schema = lua.number(5);
    let beside = lua.number(6);
    let mut published = false;
    if beside == 2.0
        && accept_ui()
        && let Some(read) = census::join()
    {
        if !read {
            return push_failure(lua);
        }
        lua.push_number(0.0);
        return 1;
    }
    if !accept_ui()
        || !boot_ready()
        || !tick.is_finite()
        || tick < 2.0
        || tick != issued_tick() as f64
        || !whole(first)
        || !whole(publish)
        || (finish != 0.0 && finish != 1.0)
        || (schema != 1.0 && schema != 2.0)
    {
        if beside == 1.0 {
            lua.push_number(0.0); // the call at its own place says why
            return 1;
        }
        return push_failure(lua);
    }
    if beside == 1.0 {
        let (tick, first) = (float::to_u64_c(tick), float::to_u64_c(first));
        lua.push_flag(census::start(tick, first, float::to_u64_c(publish), float::to_u32_c(schema)));
        return 1;
    }
    if !spread_step(
        float::to_u64_c(tick),
        float::to_u64_c(first),
        float::to_u64_c(publish),
        finish == 1.0,
        float::to_u32_c(schema),
        x4_find(),
        &mut published,
    ) {
        return push_failure(lua);
    }
    if published {
        summary_push(lua);
    } else {
        lua.push_number(0.0);
    }
    1
}

/// gate.world_spread_status(): the WORLD_HASH_SPREAD row.
pub fn spread_status_row(lua: &mut Lua) -> i32 {
    // 320 bytes held the row before cut 2's tail (rows_skip::status, only with X4MP_SPREAD_SKIP on).
    let mut out = [0u8; 1024];
    let mut row = Row::begin(&mut out);
    spread_status(&mut row);
    let n = row.length();
    push_fitting(lua, &out, n);
    1
}

/// gate.world_record(prefix, N): arm the record files at the probe's load (config time); 1 or 0.
pub fn record(lua: &mut Lua) -> i32 {
    let prefix = lua.text(1);
    let keep = lua.number(2);
    let ok = match prefix {
        Some(prefix) => {
            !prefix.is_empty()
                && prefix.len() < MAX_PATH - 8
                && whole(keep)
                && keep >= 1.0
                && keep <= f64::from(RECORD_KEEP_MAX)
                && records_write::arm(prefix, float::to_u32_c(keep))
        }
        None => false,
    };
    lua.push_flag(ok);
    1
}

/// gate.world_record_write(tick): the record of the capture published at tick; its status, or nil and the stage.
pub fn record_write_row(lua: &mut Lua) -> i32 {
    let tick = lua.number(1);
    if !accept_ui()
        || !tick.is_finite()
        || tick < 1.0
        || math::floor(tick) != tick
        || !records_write::write(float::to_u64_c(tick))
    {
        lua.push_nil();
        lua.push_text(STATE.record.stage.get().bytes().expect("world_record_stage"));
        return 2;
    }
    let mut out = [0u8; 256];
    let n = records_write::status(&mut out);
    push_fitting(lua, &out, n);
    1
}

/// Export the first published snapshot for a split during the first few steps.
pub fn record_first_whole(lua: &mut Lua) -> i32 {
    if !accept_ui() || !records_write::first_whole() {
        lua.push_nil();
        lua.push_text(STATE.record.stage.get().bytes().expect("world_record_stage"));
        return 2;
    }
    record_status_row(lua)
}

/// gate.world_record_status(): the record files' status row.
pub fn record_status_row(lua: &mut Lua) -> i32 {
    let mut out = [0u8; 256];
    let n = records_write::status(&mut out);
    push_fitting(lua, &out, n);
    1
}

/// gate.world_nav_hash(tick): NAV_1:tick:count:sha256 after a schema-2 capture, or nil and the nav stage.
pub fn nav_hash_row(lua: &mut Lua) -> i32 {
    let number = lua.number(1);
    let mut out = [0u8; 128];
    let mut n = 0;
    let ok = accept_ui()
        && boot_ready()
        && number.is_finite()
        && number >= 1.0
        && number == issued_tick() as f64
        && match nav_hash(float::to_u64_c(number)) {
            Some(raw) => {
                let mut row = Row::begin(&mut out);
                nav_text(&mut row, float::to_u64_c(number), &raw);
                n = row.length();
                n > 0 && (n as usize) < out.len()
            }
            None => false,
        };
    if !ok {
        lua.push_nil();
        lua.push_text(STATE.nav.stage.get().bytes().expect("world_nav_stage"));
        return 2;
    }
    lua.push_text(&out[..n as usize]);
    1
}

/// gate.world_nav_status(): the nav-only hash's status row (status_row's srow_done answer).
pub fn nav_status_row(lua: &mut Lua) -> i32 {
    let mut out = [0u8; 256];
    let written = if accept_ui() {
        let mut row = Row::begin(&mut out);
        nav_status(&mut row);
        let n = row.length();
        if n > 0 && (n as usize) < out.len() { n } else { 0 }
    } else {
        0
    };
    let n = super::c_api::status_done(c"world_nav_status", &mut out, written);
    if n != 0 {
        lua.push_text(&out[..n as usize]);
    } else {
        lua.push_nil();
    }
    1
}

/// gate.world_static(tick): WORLD_STATIC rows at that tick's capture (diagnostic; 8 ticks at most; config).
pub fn static_rows(lua: &mut Lua) -> i32 {
    let n = lua.number(1);
    let ok = whole(n) && (1.0..=1e9).contains(&n) && tick_add(float::to_u64_c(n));
    if ok {
        static_sink_set();
    }
    lua.push_flag(ok);
    1
}

/// gate.world_page(i): 0 = the pages of changed rows; i = page i's WORLD_OBJECT rows.
pub fn page(lua: &mut Lua) -> i32 {
    let number = lua.number(1);
    let census = &STATE.census;
    if !accept_ui() || !whole(number) || number < 0.0 || census.scans.get() == 0 || census.failures.get() != 0
    {
        lua.push_nil();
        return 1;
    }
    let changes = census.changes.get();
    let pages = changes.div_ceil(PAGE_ROWS);
    if number == 0.0 {
        lua.push_number(f64::from(pages));
        return 1;
    }
    if number > f64::from(pages) {
        lua.push_nil();
        return 1;
    }
    let mut out = [0u8; 12288];
    let mut n = 0usize;
    let begin = (float::to_u32_c(number) - 1) * PAGE_ROWS;
    let end = (begin + PAGE_ROWS).min(changes);
    for i in begin..end {
        let item = item_at(changed_at(i));
        if item.timing_length as usize > TIMING_BYTES || item.nav_raw_length as usize > item.nav_raw.len() {
            census.failures.set(census.failures.get() + 1);
            lua.push_nil();
            return 1;
        }
        let mut row = Row::continue_at(&mut out[n..]);
        row.append_text("[X4LAN] NATIVE_GATE WORLD_OBJECT tick=").append_u64(census.tick.get());
        row.append_text(" id=").append_hex_u64_digits(item.saved, 16);
        row.append_text(" type=").append_hex(item.r#type).append_text(" flags=").append_hex(item.flags);
        row.append_text(" parent=").append_hex_u64_digits(item.parent, 16);
        for (d, name) in ["topology", "health", "motion", "timing"].iter().enumerate() {
            row.append_text(" ").append_text(name).append_text("=");
            append_hex_bytes(&mut row, &item.hash[d]);
        }
        row.append_text(" timing_fields=");
        if item.timing_length != 0 {
            append_hex_bytes(&mut row, &item.timing[..item.timing_length as usize]);
        } else {
            row.append_text("-");
        }
        if census.schema.get() == 2 {
            row.append_text(" nav_raw=");
            if item.nav_raw_length != 0 {
                append_hex_bytes(&mut row, &item.nav_raw[..item.nav_raw_length as usize]);
            } else {
                row.append_text("-");
            }
        }
        row.append_text("\n");
        n += row.length() as usize;
        if n >= out.len() {
            census.failures.set(census.failures.get() + 1);
            lua.push_nil();
            return 1;
        }
    }
    lua.push_text(&out[..n]);
    1
}
