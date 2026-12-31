//! The save at X4's quit (C's psave_quit; the main thread: mass traffic's shutdown wait, the stop for a closed
//! window): an armed save is written at once while the world is held still for it, else cancelled with its reason;
//! then every job that still hashes or gzips is waited for, at most QUIT_WAIT_MS. One EXIT_NOTE row in the crash note.
use x4::{Row, os, thread};

use super::state::STATE;
use super::types::{
    ARMED, HASHING, QUIT_CANCELLED, QUIT_NONE, QUIT_POLL_MS, QUIT_ROW_BYTES, QUIT_UNFINISHED, QUIT_WAIT_MS,
    QUIT_WRITTEN, WHY_BYTES,
};
use super::{c_api, jobs_find, save_apply, save_arm};

/// The quit's save: `held` when nothing else touches the world now (the MoveWorker parked or held at its owed
/// pathing join), `completed` the last step done. QUIT_NONE nothing was armed or hashing, QUIT_WRITTEN the save
pub fn quit(held: bool, completed: u64) -> i32 {
    // and its job are done, QUIT_CANCELLED the armed save could not be made (its reason in the row), QUIT_UNFINISHED
    // a job still ran at the bound.
    let start = os::tick_count64();
    let arming = &STATE.arming;
    let mut outcome = QUIT_NONE;
    let mut why = [0u8; WHY_BYTES];
    if arming.state.get() == ARMED {
        if held && completed > 0 && c_api::area_answer(completed, QUIT_WAIT_MS as u32) == 0 {
            // No save with an area job in flight in it (determinism/threads/area_jobs.h).
            save_arm::fail(b"quit_area_job");
        } else if held && completed > 0 {
            // The save of the step just done, under its own name; no older save is dropped at a quit.
            arming.tick.set(completed);
            arming.drop.set(0);
            Row::begin(arming.name.bytes_mut()).append_text("s").append_u64(completed);
            save_apply::boundary(completed);
            if arming.state.get() == ARMED {
                save_arm::fail(b"quit_not_saved");
            }
        } else {
            save_arm::fail(if held { b"quit_no_step" } else { b"quit_world_going" });
        }
        Row::begin(&mut why).append_chars(&arming.why.get());
        outcome = if why[0] == 0 { QUIT_WRITTEN } else { QUIT_CANCELLED };
    }
    let waited = wait_jobs(start);
    if waited && outcome == QUIT_NONE {
        outcome = QUIT_WRITTEN;
    }
    if hashing() {
        outcome = QUIT_UNFINISHED;
    }
    if outcome != QUIT_NONE {
        note(outcome, completed, &why, os::tick_count64().wrapping_sub(start));
    }
    outcome
}

/// True while a job still hashes or gzips (its thread has not published its end).
fn hashing() -> bool {
    STATE.jobs.iter().any(|job| jobs_find::state(job) == HASHING)
}

/// Every hashing job waited for, at most QUIT_WAIT_MS after `start`, in QUIT_POLL_MS sleeps; true when one was.
fn wait_jobs(start: u64) -> bool {
    let mut any = false;
    while hashing() && os::tick_count64().wrapping_sub(start) < QUIT_WAIT_MS {
        any = true;
        thread::sleep(QUIT_POLL_MS);
    }
    any
}

/// The row: 'EXIT_NOTE what=save_at_quit result=<written|cancelled|unfinished> tick=<T> ms=<waited> why=<reason>';
/// a cancelled save also says 'save cancelled at quit: <reason>' for the player's report.
fn note(outcome: i32, completed: u64, why: &[u8], ms: u64) {
    let mut line = [0u8; QUIT_ROW_BYTES];
    let mut row = Row::begin(&mut line);
    row.append_text("[X4LAN] NATIVE_GATE EXIT_NOTE what=save_at_quit result=")
        .append_text(match outcome {
            QUIT_WRITTEN => "written",
            QUIT_CANCELLED => "cancelled",
            _ => "unfinished",
        })
        .append_text(" tick=")
        .append_u64(completed)
        .append_text(" ms=")
        .append_u64(ms)
        .append_text(" why=");
    if why[0] == 0 {
        row.append_text("-");
    } else {
        row.append_chars(why);
    }
    if outcome == QUIT_CANCELLED {
        row.append_text(" (save cancelled at quit: ").append_chars(why).append_text(")");
    }
    row.append_text("\r\n");
    let n = row.end();
    if n > 0 {
        c_api::crash_note(&line[..n.unsigned_abs() as usize]); // a c_int above 0: no sign, no loss
    }
}
