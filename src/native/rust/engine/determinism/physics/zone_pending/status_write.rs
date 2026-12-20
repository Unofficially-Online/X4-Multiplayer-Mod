//! Installation progress and the counters shared with the lock tests.
use x4::Row;

use super::{c_api, event_guard, state};

/// Write the pending pass row and return its length even for a short buffer.
pub fn status(row: &mut Row<'_>) -> i32 {
    row.key("installed");
    row.append_int(state::installed() as i32);
    row.append_text("/");
    row.append_uint(state::SITES as u32);
    row.ctext("why", c_api::reason());
    row.i64("calls", c_api::calls());
    row.i64("waited", c_api::waited());
    row.i64("lost", c_api::lost());
    row.i64("nested", c_api::nested());
    row.i64("other", c_api::other());
    row.key("evq");
    row.append_uint(event_guard::installed_mask());
    row.append_text(":");
    row.append_u64(event_guard::flush_count());
    row.append_text(":");
    row.append_u64(event_guard::offthread_count());
    row.length()
}
