//! The ui_lazy_status row (ul_status) and UI_LAZY_CALLERS (ul_callers_text). Tools parse both by their keys:
//! keep the text as it is. UI_LAZY_ROW reads the same ring as the native producer.
use x4::{Ordering, Row, crt};

use super::c_api;
use super::state::STATE;
use super::types::{
    MODE_NAMES, Site, TARGET_BUILD, TARGET_LETTERS, TARGET_MONEY, TARGET_NEED, TARGET_NOTE, TARGET_ORDERS,
    TARGET_RESERVED, TARGETS,
};

/// Read the published count before starting a row, then check this slot's index separately.
/// A reused slot may be in range before its writer has finished publishing the observation.
pub fn observation<'a>(index: u64, begin: impl FnOnce() -> Row<'a>) -> i32 {
    use super::types::{CHAIN, RING};

    let count = c_api::published_rows();
    let mut row = begin();
    if !c_api::ring_present() || index as i64 >= count {
        return 0;
    }
    if count > RING as i64 && index < (count - RING as i64) as u64 {
        row.u64("index", index).text("evicted", "1");
        row.u64("next", (count - RING as i64) as u64);
        return row.end();
    }
    let item = c_api::observation(index);
    let ready = item.ready.compare_exchange(0, 0, Ordering::SeqCst, Ordering::SeqCst).unwrap_or_else(|v| v);
    if ready != index as i64 {
        return 0;
    }
    row.u64("index", index).u64("tick", item.tick.get());
    let target = usize::from(item.target.get());
    row.ctext("target", c_api::target_text(if target < TARGETS { target } else { 0 }));
    let class = match item.klass.get() {
        0 => "saved",
        1 => "created",
        _ => "none",
    };
    row.text("class", class)
        .hex64("key", item.key.get())
        .uint("lua", item.lua.get().into())
        .uint("blocked", item.blocked.get().into())
        .hex_u64("a1", item.a1.get())
        .hex_u64("a2", item.a2.get())
        .hex64("state", item.state.get())
        .key("chain");
    for i in 0..CHAIN {
        if i != 0 {
            row.append_text(",");
        }
        row.append_hex_digits(item.chain.at(i), 8);
    }
    row.uint("other", item.other.get().into());
    row.end()
}

/// A counter's value as C reads the volatile word.
fn other(i: usize) -> i64 {
    STATE.other[i].load(Ordering::Relaxed)
}

/// The ui_lazy_status row; the length, 0 when it does not fit.
pub fn write_status(row: &mut Row) -> i32 {
    let mode = STATE.mode.get();
    let lua = STATE.lua.load();
    let sim = STATE.sim.load();
    let keyed = STATE.keyed.load();
    let build = TARGET_BUILD as usize;
    row.int("installed", STATE.installed.get());
    row.text("mode", MODE_NAMES[if (0..4).contains(&mode) { mode as usize } else { 0 }]);
    row.u64("frame", c_api::issued());
    row.key("lua").append_u64(lua[0]).append_text("/").append_u64(lua[1]).append_text("/").append_u64(lua[2]);
    row.key("sim").append_u64(sim[0]).append_text("/").append_u64(sim[1]).append_text("/").append_u64(sim[2]);
    row.key("other")
        .append_i64(other(0))
        .append_text("/")
        .append_i64(other(1))
        .append_text("/")
        .append_i64(other(2));
    row.u64("blocked", STATE.blocked.get());
    row.u64("unmapped", STATE.unmapped.get());
    row.i64("rows", c_api::rows());
    row.key("window").append_u64(STATE.window_from.get()).append_text("-").append_u64(STATE.window_to.get());
    row.int("restored", STATE.restored.get());
    row.ctext("stage", STATE.stage.get());
    row.i64("failures", STATE.failures.load(Ordering::Relaxed));
    row.key("keyed")
        .append_u64(keyed[0])
        .append_text("/")
        .append_u64(keyed[1])
        .append_text("/")
        .append_u64(keyed[2]);
    row.u64("unkeyed", STATE.unkeyed.get());
    row.key("build").append_u64(lua[build]).append_text("/").append_u64(sim[build]).append_text("/");
    row.append_i64(other(build));
    row.key("map").append_u64(STATE.map_blocked.get()).append_text("/").append_u64(STATE.map_passed.get());
    row.key("display").append_u64(STATE.display_blocked.get()).append_text("/");
    row.append_u64(STATE.display_passed.get());
    row.key("displayt");
    for i in 0..=TARGET_BUILD as usize {
        if i != 0 {
            row.append_text("/");
        }
        row.append_u64(STATE.display_target.at(i));
    }
    row.key("notes").append_u64(c_api::note_last(0)).append_text("/").append_u64(c_api::note_last(1));
    row.append_text("/").append_hex64(c_api::note_last(2));
    for (name, target) in [("note", TARGET_NOTE as usize), ("need", TARGET_NEED as usize)] {
        row.key(name).append_u64(lua[target]).append_text("/").append_u64(sim[target]).append_text("/");
        row.append_i64(other(target)).append_text("/").append_u64(STATE.display_target.at(target));
    }
    row.u64("needcopies", c_api::need_copies());
    row.u64("needcopyus", c_api::need_copy_us());
    row.u64("neednone", c_api::need_none());
    let money = TARGET_MONEY as usize;
    row.key("money").append_u64(lua[money]).append_text("/").append_u64(sim[money]).append_text("/");
    row.append_i64(other(money)).append_text("/").append_u64(STATE.display_target.at(money));
    row.u64("moneylooks", c_api::money_looks());
    row.u64("moneyus", c_api::money_us());
    let orders = TARGET_ORDERS as usize;
    row.key("orders").append_u64(lua[orders]).append_text("/").append_u64(sim[orders]).append_text("/");
    row.append_i64(other(orders)).append_text("/").append_u64(STATE.display_target.at(orders));
    let reserved = TARGET_RESERVED as usize..TARGETS;
    row.key("reserved").append_u64(lua[reserved.clone()].iter().sum()).append_text("/");
    row.append_u64(sim[reserved.clone()].iter().sum()).append_text("/");
    row.append_i64(reserved.clone().map(other).sum()).append_text("/");
    row.append_u64(reserved.map(|target| STATE.display_target.at(target)).sum());
    row.u64("reservedlooks", c_api::reserved_looks());
    row.u64("reservedleft", c_api::reserved_left());
    row.u64("early", STATE.early.get());
    row.end()
}

/// ul_caller_order: by target, then the call's return address, then the one above it.
fn order(p: &Site, q: &Site) -> i32 {
    if p.target != q.target {
        return if p.target < q.target { -1 } else { 1 };
    }
    if p.c0 != q.c0 {
        return if p.c0 < q.c0 { -1 } else { 1 };
    }
    if p.c1 < q.c1 { -1 } else { i32::from(p.c1 > q.c1) }
}

/// UI_LAZY_CALLERS: one token per call site in a fixed order, 'c|t|u|b|m|n|w|p|o|r|s|a:caller/above=count'.
pub fn write_callers(row: &mut Row) -> i32 {
    STATE.sorted.with_mut(|sorted| {
        let mut n = 0usize;
        for e in &STATE.callers {
            if e.used.get() != 0 {
                sorted[n] =
                    Site { c0: e.c0.get(), c1: e.c1.get(), count: e.count.get(), target: e.target.get() };
                n += 1;
            }
        }
        crt::sort(&mut sorted[..n], order);
        row.uint("sites", n as u32);
        row.u64("full", STATE.callers_full.get());
        let mut i = 0;
        while i < n && row.fits() {
            let site = sorted[i];
            row.word("");
            let target = if usize::from(site.target) < TARGETS { usize::from(site.target) } else { 0 };
            row.append_char(TARGET_LETTERS[target]).append_text(":").append_hex(site.c0).append_text("/");
            row.append_hex(site.c1).append_text("=").append_uint(site.count);
            i += 1;
        }
        row.end()
    })
}
