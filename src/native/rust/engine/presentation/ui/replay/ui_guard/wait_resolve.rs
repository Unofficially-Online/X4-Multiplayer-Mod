//! The wait before the session's first step: X4's Lua runs while the world loads, and nothing captures its calls yet, so a
//! deed would be done on this PC alone. Armed by Lua before the load (gate.ui_guard_wait); the guard goes in at the load's
//! request, counts the Lua's calls by name and refuses the wait's groups; the first pass ends it.
use x4::state::CText;
use x4::{Address, Ordering, Row, image};

use super::args_read::read_arg;
use super::c_api;
use super::calls_resolve::write_answer;
use super::entries_filter::is_selected;
use super::guard_arm::refuse;
use super::hooks_count::count_installed;
use super::hooks_install::install_entries;
use super::pins_verify::verify_bytes;
use super::state::{STATE, bump, count};
use super::types::{ALL_GROUPS, GROUP_READS, MAX, WAIT_ARMED, WAIT_OFF, WAIT_ON, WAIT_OVER};

/// The wait armed (uiguard_arm_wait): Lua, after gate.ui_guard, before the load. `groups` are refused in it, 0 counts
/// alone. An identical rerun in the loaded world's UI answers true.
pub fn arm_wait(groups: u32) -> bool {
    if c_api::guard_armed() == 0 {
        return refuse(CText::of(c"not_armed"));
    }
    if groups & !ALL_GROUPS != 0 {
        return refuse(CText::of(c"groups"));
    }
    if STATE.wait.get() != WAIT_OFF {
        return if STATE.wait_groups.get() == groups { true } else { refuse(CText::of(c"rerun")) };
    }
    if STATE.stage.get().bytes().expect("uiguard_stage") != b"armed" {
        return refuse(CText::of(c"after_first_pass"));
    }
    STATE.wait_groups.set(groups);
    STATE.wait.set(WAIT_ARMED);
    true
}

/// The load was asked for and has not begun (uiguard_admit_wait; gate.load_requested): the guard goes in here, not at the
/// first pass. Every module that hashes these functions has done so at its arming and asks no second time.
/// Refused, the wait is as it was before, and the first pass tries again and says why.
pub fn admit_wait() {
    if c_api::guard_armed() == 0 || STATE.wait.get() != WAIT_ARMED {
        return;
    }
    STATE.wait.set(WAIT_ON); // before the jumps: a call through them finds it
    if install_entries() {
        install_wait_only();
        STATE.stage.set(CText::of(c"wait"));
    } else {
        STATE.wait.set(WAIT_OFF);
    }
}

/// The wait's own entries (uiguard_install_wait_only): what an armed replay family hooks itself at the first pass (every
/// order) stands open until then. One whose bytes are not X4's is somebody else's already and left alone.
fn install_wait_only() {
    let base = c_api::image_base();
    for i in 0..c_api::guard_count() {
        let rva = c_api::entry_rva(i);
        let bytes = c_api::entry_bytes(i);
        if STATE.on.at(i as usize) != 0
            || !is_selected(i)
            || !verify_bytes(image::address_in(base, rva), bytes, usize::from(c_api::entry_prefix(i)))
        {
            continue;
        }
        if c_api::swap(rva, bytes, c_api::patched_bytes(i)) != 0 {
            STATE.on.set_at(i as usize, 1);
            STATE.wait_only.set_at(i as usize, 1);
        }
    }
}

/// The first pass, before the replay's own install (uiguard_end_wait): the wait is over and its own entries are X4's
/// again, or false.
pub fn end_wait() -> bool {
    let mut clean = true;
    if STATE.wait.get() == WAIT_ON {
        for i in (0..c_api::guard_count()).rev() {
            if STATE.wait_only.at(i as usize) == 0 {
                continue;
            }
            if c_api::swap(c_api::entry_rva(i), c_api::patched_bytes(i), c_api::entry_bytes(i)) != 0 {
                STATE.on.set_at(i as usize, 0);
                STATE.wait_only.set_at(i as usize, 0);
            } else {
                clean = false;
            }
        }
        STATE.stage.set(CText::of(c"live"));
    }
    if STATE.wait.get() != WAIT_OFF {
        STATE.wait.set(WAIT_OVER);
    }
    clean
}

/// The wait forgotten, its counters at 0 (the arming).
pub fn reset_wait() {
    STATE.wait.set(WAIT_OFF);
    STATE.wait_groups.set(0);
    STATE.wait_only.fill(0);
    STATE.wait_late.store(0, Ordering::Relaxed);
    for i in 0..MAX {
        STATE.wait_calls[i].store(0, Ordering::Relaxed);
        STATE.wait_refused[i].store(0, Ordering::Relaxed);
    }
}

/// The question in the wait, where X4's Lua calls (uiguard_decide_wait): 0 = run X4's function, 1 = refused. Checks and
/// X4's readers run.
pub fn resolve_waiting(index: u32, frame: Address) -> i32 {
    let group = c_api::entry_group(index);
    let check_only = c_api::entry_check_only(index);
    if group == GROUP_READS || (check_only >= 0 && read_arg(frame, check_only as u32) & 0xff != 0) {
        return 0;
    }
    bump(&STATE.wait_calls[index as usize]);
    if (STATE.wait_groups.get() >> group) & 1 == 0 {
        return 0;
    }
    write_answer(index, frame);
    bump(&STATE.wait_refused[index as usize]);
    1
}

/// The calls the wait refused.
pub fn count_refused() -> i64 {
    (0..c_api::guard_count() as usize).map(|i| count(&STATE.wait_refused[i])).sum()
}

/// The wait's row (uiguard_wait_status): every entry called in it, as name:calls:refused in the table's order (as many
/// as fit); 0 when the head does not fit.
pub fn write_wait(row: &mut Row) -> i32 {
    row.int("wait", STATE.wait.get());
    row.uint("in", count_installed());
    row.hex("groups", STATE.wait_groups.get());
    row.i64("refused", count_refused());
    row.i64("late", count(&STATE.wait_late));
    row.key("by");
    if !row.fits() {
        return 0;
    }
    let mut any = false;
    for i in 0..c_api::guard_count() {
        let calls = count(&STATE.wait_calls[i as usize]);
        if calls == 0 {
            continue;
        }
        // an entry whole or the list ends
        let entry = row.mark();
        if any {
            row.append_text(",");
        }
        row.append_ctext(c_api::entry_name(i));
        row.append_text(":");
        row.append_i64(calls);
        row.append_text(":");
        row.append_i64(count(&STATE.wait_refused[i as usize]));
        if !row.keep_whole(entry, 0) {
            break;
        }
        any = true;
    }
    if !any && row.has_room(1) {
        row.append_text("-");
    }
    row.length()
}
