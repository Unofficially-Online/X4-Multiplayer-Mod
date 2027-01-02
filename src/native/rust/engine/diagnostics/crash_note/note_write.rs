//! The note file and the debug log: a line appended to each, the file opened per write so it works while the
//! process ends (C's crash_note_write). In a player's game there is no second copy in the debug log (the probe names none),
//! and rows of play are left to Windows, which has them on the disk some seconds later: whoever reads the file sees them at
//! once, and they outlive X4, but not a PC that goes off. MEASURED (an imitation, 1 January): 1.5 ms a row before, 0.36 now.
use x4::guard::ExceptionInfo;
use x4::{Row, os};

use super::line_write;
use super::state::STATE;
use super::types::PATH_UNITS;

/// The last words, of a crash, a hang or the end: on the disk when this returns.
pub fn write(text: &[u8]) {
    append(text, true);
}

/// Rows of play.
pub fn write_play(text: &[u8]) {
    append(text, has_copy(STATE.path.at2(1, 0)));
}

/// Whether the debug log gets a copy, by the `first` unit of its path: a test's game, whose rows of play are forced onto the
/// disk as ever.
const fn has_copy(first: u16) -> bool {
    first != 0
}

/// `text` appended to the note file and to the debug log, each opened per write; a path not set is skipped. `is_forced`: this
/// waits until it is on the disk.
fn append(text: &[u8], is_forced: bool) {
    for index in 0..2 {
        if STATE.path.at2(index, 0) == 0 {
            continue;
        }
        let mut path = [0u16; PATH_UNITS];
        for (unit, slot) in path.iter_mut().enumerate() {
            *slot = STATE.path.at2(index, unit);
        }
        let Some(mut file) = os::File::open_append(&path) else {
            continue;
        };
        let _ = file.write_some(text);
        if is_forced {
            let _ = file.flush();
        }
    }
}

/// The line for `info` under `label`, built in `buffer` and written to the note unless it did not fit.
pub fn line(label: &str, info: &ExceptionInfo, buffer: &mut [u8]) {
    let mut row = Row::begin(buffer);
    line_write::text_as(label, info, &mut row);
    let length = usize::try_from(row.end()).unwrap_or(0);
    if length != 0 {
        write(&buffer[..length]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_of_play_are_forced_only_where_the_debug_log_has_them_too() {
        assert!(!has_copy(0)); // a player's game: no second path
        assert!(has_copy(u16::from(b'C')));
    }
}
