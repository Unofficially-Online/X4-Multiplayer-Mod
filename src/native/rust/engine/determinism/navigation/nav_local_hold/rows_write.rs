//! Format the bounded set of local readers and their stack frames.
use core::ffi::c_void;

use x4::data::image as image_facts;
use x4::{Address, CText, Row, image};

use super::types::{Before, FRAMES};

/// One row of kind NAV_LOCAL_HOLD (the hold's); `held`: the hold kept the call
/// from running; `scope`: the hold's phase name (NULL none); both times as bits, in C's order.
#[allow(clippy::too_many_arguments)]
pub fn row_kind(
    row: &mut Row<'_>,
    kind: CText,
    tick: u64,
    ui: i32,
    caller: usize,
    before: &Before,
    won: i32,
    held: bool,
    scope: CText,
    frames: &[u8],
) {
    row.word("[X4LAN]");
    row.word("NATIVE_GATE");
    row.word_ctext(kind);
    row.u64("tick", tick);
    row.uint("thread", x4::os::thread_id());
    row.int("ui", ui);
    row.hex_u64("caller", caller as u64);
    row.hex64("nav", before.owner);
    row.uint("sel", before.sel);
    row.uint("cursor_before", before.cursor);
    row.hex64("t_before", before.stamp.to_bits());
    row.key("now");
    if before.have_now != 0 {
        row.format_u64(c"%016llx", before.now.to_bits());
    } else {
        row.append_text("-");
    }
    row.key("won");
    row.append_int(won);
    row.append_text(if held { " held=1" } else { "" });
    row.append_text(if scope.is_null() { "" } else { " scope=" });
    if scope.is_null() {
        row.append_text("");
    } else {
        row.append_ctext(scope);
    }
    row.append_text(if frames.is_empty() { "" } else { " frames=" });
    row.append_chars(frames);
    row.append_text("\r\n");
}

/// The calling stack's frames in the image as 9.00 RVAs, comma separated, into `out` (NUL-terminated; empty
/// when none fit): the owner filter's rows. At most FRAMES of them, while 12 more bytes fit.
#[inline(never)]
pub fn frames_write(out: &mut [u8]) {
    let mut stack = [core::ptr::null_mut::<c_void>(); FRAMES + 4];
    let got = x4::stack::capture(1, &mut stack);
    let low = image::base() as usize;
    let high = image::address(image_facts::rva::END).value(); // the running build's own end
    let capacity = out.len();
    if let Some(first) = out.first_mut() {
        *first = 0;
    }
    let mut text = Row::begin(out);
    let mut n = 0;
    for &frame in &stack[..got] {
        if n == FRAMES || text.len() + 12 >= capacity {
            break;
        }
        let at = frame as usize;
        if at >= low && at < high {
            if n > 0 {
                text.append_text(",");
            }
            text.format_u64(c"%llx", image::rva900_of(Address::new(at)) as u64);
            n += 1;
        }
    }
}

/// The text of a NUL-terminated buffer, without its NUL.
pub fn text_of(buffer: &[u8]) -> &[u8] {
    let end = buffer.iter().position(|&byte| byte == 0).unwrap_or(buffer.len());
    &buffer[..end]
}
