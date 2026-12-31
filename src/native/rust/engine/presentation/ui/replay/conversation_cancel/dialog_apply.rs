//! Route back, close and skip from the pinned dialog handler. All other handlers receive their usual input.
use x4::{Ordering, Row, os};

use super::c_api;
use super::cancels_resolve::owned_elsewhere;
use super::state::{STATE, bump};
use super::types::{KINDS, OUTCOMES};
use super::x4_needs::{BACK, CLOSE, SKIP};

/// Dispatch takes precedence over the probe so that scripted keys behave like a player's keys.
pub fn phase() -> Option<usize> {
    if c_api::capture_now() == 0 {
        None
    } else if c_api::in_dispatch() != 0 {
        Some(0)
    } else if c_api::in_probe() != 0 {
        None
    } else if c_api::in_ui() != 0 {
        Some(1)
    } else if c_api::in_presentation() != 0 {
        Some(2)
    } else {
        Some(3)
    }
}

/// A live conversation, from X4 or a unit test.
fn current() -> bool {
    if let Some(test) = STATE.current.get() {
        return test() != 0;
    }
    let (mut state, mut active) = (-1, 0);
    c_api::conversation(&mut state, &mut active) != 0 && active != 0
}

/// The dialog action's column in the control table.
fn index(id: i32) -> Option<usize> {
    [BACK, CLOSE, SKIP].iter().position(|&key| key == id)
}

/// True consumes this key even if an owner's event could not be queued.
pub fn key(handler: usize, id: i32) -> bool {
    let Some(k) = index(id) else { return false };
    if handler == 0
        || STATE.handler.get().is_none_or(|f| f as usize != handler)
        || c_api::armed() == 0
        || c_api::session_active() == 0
        || os::thread_id() != c_api::ui_thread()
        || phase().is_none()
    {
        return false;
    }
    let outcome = if !current() {
        3
    } else if owned_elsewhere() {
        0
    } else if c_api::send_kind(KINDS[k]) != 0 {
        1
    } else {
        2
    };
    bump(&STATE.dialog[k * OUTCOMES + outcome]);
    outcome != 3
}

/// The Lua core has checked the owner and entered the acting slot's scope before this call.
pub fn skip() -> bool {
    if let Some(handler) = STATE.handler.get()
        && current()
    {
        handler(SKIP);
        bump(&STATE.applied);
        true
    } else {
        bump(&STATE.skipped);
        false
    }
}

/// Clear all input counters when installing the detour.
pub fn reset() {
    for counter in STATE.sites.iter().chain(&STATE.phases).chain(&STATE.dialog) {
        counter.store(0, Ordering::SeqCst);
    }
    STATE.applied.store(0, Ordering::SeqCst);
    STATE.skipped.store(0, Ordering::SeqCst);
    STATE.page_until.set(0);
    STATE.page_kept.store(0, Ordering::SeqCst);
}

/// Ordered counts for the menu sites, phases, key outcomes and skip replay.
pub fn status(row: &mut Row<'_>) {
    row.append_text(" ").key("cancel_by");
    for (i, counter) in STATE.sites.iter().chain(&STATE.phases).enumerate() {
        if i != 0 {
            row.append_text("/");
        }
        row.append_i64(counter.load(Ordering::SeqCst));
    }
    row.key("dialog");
    if STATE.handler.get().is_none() {
        row.append_text("-");
    } else {
        for (i, outcomes) in STATE.dialog.chunks_exact(OUTCOMES).enumerate() {
            if i != 0 {
                row.append_text(",");
            }
            for (j, counter) in outcomes.iter().enumerate() {
                if j != 0 {
                    row.append_text("/");
                }
                row.append_i64(counter.load(Ordering::SeqCst));
            }
        }
    }
    row.i64("skip", STATE.applied.load(Ordering::SeqCst));
    row.append_text("/").append_i64(STATE.skipped.load(Ordering::SeqCst));
    row.i64("page", STATE.page_kept.load(Ordering::SeqCst));
    crate::presentation::ui::replay::talk_menus::fields(row);
}

/// The three action-to-event mappings do not claim unrelated keys.
#[cfg(test)]
mod tests {
    use super::*;

    /// The enclosing status row and all three keys must be separated for the probe.
    #[test]
    fn separate_cancel_fields() {
        let mut buffer = [0; 256];
        let mut row = Row::begin(&mut buffer);
        status(&mut row);
        let n = row.end();
        assert!(n > 0);
        let fields = core::str::from_utf8(&buffer[..n as usize]).unwrap();
        assert!(fields.starts_with(" cancel_by="));
        assert!(fields.contains(" dialog="));
        assert!(fields.contains(" skip="));
        assert!(fields.contains(" page="));
    }

    /// Dialog actions have separate wire values even though both back and close can end a conversation.
    #[test]
    fn dialog_wire_kinds() {
        assert_eq!(index(BACK).map(|i| KINDS[i]), Some(8));
        assert_eq!(index(CLOSE).map(|i| KINDS[i]), Some(5));
        assert_eq!(index(SKIP).map(|i| KINDS[i]), Some(18));
        assert_eq!(index(-1), None);
        assert_eq!(index(SKIP + 1), None);
    }
}
