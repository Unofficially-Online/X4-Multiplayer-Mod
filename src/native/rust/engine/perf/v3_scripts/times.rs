//! What the script actions that search cost (X4MP_SCRIPT_TIMES=1, unset: nothing is touched): how often each ran and
//! its time, scripts in either place, mission scripts and scripts started by events too. For the question which search
//! is worth code of our own; it changes no result. Each action's Execute stands in one table of X4's; the entry is ours
//! while the switch is on.
//! Rows: script_times, by action name:runs:us, since the session began; script_worst, of those that once took a
//! millisecond, name:us of the dearest run:runs of 1 ms and more:of 10 ms and more.
use core::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};

use x4::hook::Code;
use x4::{Address, Row, image, os, patch};

use super::switches;

/// An action: its name in the row, its Execute's place in X4's table (the entry's own RVA) and X4's function.
struct Action {
    /// In the row.
    name: &'static str,
    /// The entry.
    entry: u32,
    /// X4's Execute.
    own: u32,
}
/// How many.
const ACTIONS: usize = 15;
/// The actions.
const ACTION: [Action; ACTIONS] = [
    Action { name: "safe_pos", entry: 0x02c0_cca0, own: 0x00be_2320 },
    Action { name: "trade_offer", entry: 0x02c0_ef68, own: 0x00b8_f000 },
    Action { name: "radar_contact", entry: 0x02c0_f058, own: 0x00b8_d130 },
    Action { name: "move_order", entry: 0x02c0_e088, own: 0x00bb_7b90 },
    Action { name: "octree_object", entry: 0x02c0_f650, own: 0x00b8_8210 },
    Action { name: "space_in_range", entry: 0x02c0_f678, own: 0x00b8_a890 },
    Action { name: "resource", entry: 0x02c0_f5d8, own: 0x00b8_8d50 },
    Action { name: "resource_area", entry: 0x02c0_f600, own: 0x00b8_a050 },
    Action { name: "docking_bay", entry: 0x02c0_f9d8, own: 0x00b8_1430 },
    Action { name: "trade_bay", entry: 0x02c0_fa50, own: 0x00b8_0f90 },
    Action { name: "global_path", entry: 0x02c0_b648, own: 0x00c0_7e40 },
    Action { name: "gate_pos", entry: 0x02c0_e380, own: 0x00bb_2c00 },
    Action { name: "shoot", entry: 0x02c0_d430, own: 0x00bd_1e90 },
    Action { name: "update_trade", entry: 0x02c0_bb28, own: 0x00c0_46d0 },
    Action { name: "component", entry: 0x02c0_f3e0, own: 0x00b8_7a30 },
];
/// Execute(action, the script's state, its frame).
type Execute = extern "C" fn(usize, usize, usize) -> usize;
/// Ours, in the actions' order.
const OURS: [Execute; ACTIONS] = [
    execute::<0>,
    execute::<1>,
    execute::<2>,
    execute::<3>,
    execute::<4>,
    execute::<5>,
    execute::<6>,
    execute::<7>,
    execute::<8>,
    execute::<9>,
    execute::<10>,
    execute::<11>,
    execute::<12>,
    execute::<13>,
    execute::<14>,
];

/// The entries are ours.
static ON: AtomicU32 = AtomicU32::new(0);
/// By action: runs and their time, ns.
static SPENT: [[AtomicU64; 2]; ACTIONS] = [const { [const { AtomicU64::new(0) }; 2] }; ACTIONS];
/// By action: the dearest run, ns, then how many took a millisecond and more, ten and more.
static WORST: [[AtomicU64; 3]; ACTIONS] = [const { [const { AtomicU64::new(0) }; 3] }; ACTIONS];
/// A millisecond, ns.
const MILLI: u64 = 1_000_000;

/// In the place of action `N`'s Execute: X4's own, timed.
extern "C" fn execute<const N: usize>(action: usize, state: usize, frame: usize) -> usize {
    let start = os::now_ns();
    let answer =
        image::address(ACTION[N].own).as_c_fn::<Execute>().map_or(0, |own| own(action, state, frame));
    let [runs, ns] = &SPENT[N];
    runs.fetch_add(1, Relaxed);
    let took = os::now_ns().saturating_sub(start);
    ns.fetch_add(took, Relaxed);
    if took >= MILLI {
        let [dearest, one, ten] = &WORST[N];
        dearest.fetch_max(took, Relaxed);
        one.fetch_add(1, Relaxed);
        ten.fetch_add(u64::from(took >= 10 * MILLI), Relaxed);
    }
    answer
}

/// Action `n`'s entry, X4's function and ours.
fn places(n: usize) -> [Address; 3] {
    [image::address(ACTION[n].entry), image::address(ACTION[n].own), Code::of(OURS[n]).address()]
}

/// The switch: '1' and nothing else.
fn asked(length: u32, first: u8) -> bool {
    (length, first) == (1, b'1')
}

/// Once a session (frame thread): the entries ours when the switch asks; one that holds something else: all X4's again.
pub(super) fn arm() {
    let mut value = [0; 4];
    let length = switches::setting(c"X4MP_SCRIPT_TIMES", &mut value);
    if !asked(length, value[0]) {
        return;
    }
    for counter in SPENT.iter().flatten() {
        counter.store(0, Relaxed);
    }
    ON.store(1, Relaxed);
    let taken = (0..ACTIONS).all(|n| {
        let [at, own, ours] = places(n);
        at.load_plain::<Address>() == ours || patch::swap_entry(at, own, ours)
    });
    if !taken {
        restore();
    }
}

/// X4's entries back where ours are. False: one did not go back.
pub(super) fn restore() -> bool {
    if ON.swap(0, Relaxed) == 0 {
        return true;
    }
    (0..ACTIONS).fold(true, |back, n| {
        let [at, own, ours] = places(n);
        (at.load_plain::<Address>() != ours || patch::swap_entry(at, ours, own)) && back
    })
}

/// The row's field (nothing while the switch is unset).
pub(super) fn status(row: &mut Row<'_>) {
    if ON.load(Relaxed) == 0 {
        return;
    }
    let mark = row.mark();
    row.key("script_times");
    for (action, [runs, ns]) in ACTION.iter().zip(&SPENT) {
        row.append_text(action.name).append_text(":");
        row.append_u64(runs.load(Relaxed)).append_text(":");
        row.append_u64(ns.load(Relaxed) / 1000).append_text(",");
    }
    row.keep_whole_or_clear(mark, 0);
    let mark = row.mark();
    row.key("script_worst");
    for (action, [dearest, one, ten]) in ACTION.iter().zip(&WORST) {
        if one.load(Relaxed) != 0 {
            row.append_text(action.name).append_text(":").append_u64(dearest.load(Relaxed) / 1000);
            row.append_text(":").append_u64(one.load(Relaxed)).append_text(":");
            row.append_u64(ten.load(Relaxed)).append_text(",");
        }
    }
    row.keep_whole_or_clear(mark, 0);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Only '1' switches the times on.
    #[test]
    fn one_is_on() {
        assert!(asked(1, b'1'));
        assert!(!asked(0, 0) && !asked(1, b'0') && !asked(2, b'1'));
    }

    /// No action stands twice, and each entry is an entry's place (eight bytes).
    #[test]
    fn every_action_once() {
        for (i, a) in ACTION.iter().enumerate() {
            assert_eq!(a.entry % 8, 0, "{}", a.name);
            assert!(ACTION[..i].iter().all(|b| b.entry != a.entry && b.own != a.own && b.name != a.name));
        }
    }
}
