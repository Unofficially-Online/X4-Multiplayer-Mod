//! X4's request to speak and its target readout's option check, both through the slots' near page: the speaker
//! noted with its owner, then X4's own call with every argument as it came.
use core::ffi::c_int;
use core::sync::atomic::Ordering;

use x4::c::Opaque;
use x4::data::component;
use x4::guard::{self, Filter};
use x4::{Address, CText, Cell};

use super::c_api;
use super::rows_write::{data_speaker, row, row_answer};
use super::speakers_find::{request_slot, speaker_owner};
use super::speakers_write::{queue_note, speaker_note};
use super::state::STATE;
use super::types::{KIND_READOUT, ROW_REQUEST};
use crate::perf::sector_owner::spoken;

/// While a request is given to X4 that was told to every PC (perf::sector_owner::spoken): whose it is, and whose fleet's, on the PC
/// whose script asked for it. 0: nobody's.
static TOLD: Cell<Option<[u32; 2]>> = Cell::new(None);

/// See `TOLD`.
pub(super) fn told_slots() -> Option<[u32; 2]> {
    TOLD.get()
}

/// `say` gives X4 a request that was told, with these `slots`.
pub(crate) fn as_told(slots: [u32; 2], say: impl FnOnce()) {
    TOLD.set(Some(slots));
    guard::finally(say, || TOLD.set(None));
}

/// The request's arguments as X4 passes them (data, lines, priority, interrupt, recipient, source, flags, text).
#[derive(Clone, Copy)]
pub struct Request {
    /// The speak data.
    pub data: Opaque,
    /// The lines.
    pub lines: Opaque,
    /// The priority.
    pub priority: c_int,
    /// Interrupt.
    pub interrupt: u8,
    /// The recipient.
    pub recipient: Opaque,
    /// The source.
    pub source: Opaque,
    /// The flags.
    pub flags: u32,
    /// The text.
    pub text: Opaque,
}

/// What goes to every PC of `request`.
fn speech(request: &Request) -> spoken::Speech {
    let at = |own: Opaque| Address::new(own.value());
    spoken::Speech {
        speaker: data_speaker(at(request.data)),
        lines: at(request.lines),
        priority: request.priority,
        cuts: request.interrupt != 0,
        to: at(request.recipient),
        about: at(request.source),
        marks: request.flags,
        text: at(request.text),
        slots: [request_slot(), c_api::present_slot()],
        scope: c_api::scope_slot(),
    }
}

/// The request's entry: the row, the note, the request's owner for its cut, then X4's own request (C: spl_queue).
pub fn queue(request: Request) -> u8 {
    let lines = &STATE.lines;
    let original = lines.queue_original.get().unwrap_or_else(c_api::queue_trampoline);
    let data = Address::new(request.data.value());
    let here = STATE.answer.armed.get() != 0 && x4::gate::active() && x4::gate::on_frame_thread();
    if here && spoken::tells(|| speech(&request)) {
        return 1; // no script's action looks at it
    }
    let at = if here {
        row(ROW_REQUEST, data, Address::new(request.lines.value()), request_slot(), -1)
    } else {
        0
    };
    queue_note(data);
    if here {
        spoken::asked(data_speaker(data), Address::new(request.lines.value()));
    }
    // whose this request is, for its cut of another line: its speaker's owner as noted, else the scope's slot
    let outer_data = lines.request_data.get();
    let outer_owner = lines.request_owner.get();
    if here {
        let noted = speaker_owner(data);
        lines.request_data.set(request.data);
        let scope = c_api::scope_slot();
        lines.request_owner.set(if noted != 0 {
            noted
        } else if scope != 0 {
            scope
        } else {
            1
        });
    }
    let (mut manager, mut was, mut set) = (Address::NULL, Address::NULL, Address::NULL);
    let line = here && c_api::line_enter(lines.request_owner.get(), &mut manager, &mut was, &mut set) != 0;
    let result = original(
        request.data,
        request.lines,
        request.priority,
        request.interrupt,
        request.recipient,
        request.source,
        request.flags,
        request.text,
    );
    if line {
        c_api::line_leave(manager, was, set);
    }
    if here {
        lines.request_data.set(outer_data);
        lines.request_owner.set(outer_owner);
        row_answer(at, data, result);
    }
    result
}

/// Mouse steering is local. Selecting a target must queue the same speech on each client.
fn readout_answer(on: u8, session: bool, off: bool) -> u8 {
    if session && off { 0 } else { on }
}

/// X4's check of the speaktargetname option: when it is on, the speaker of the player the routine runs for is
/// noted with the open scope's slot (C: spl_option).
pub fn option(config: Opaque, key: CText, fallback: u8) -> u8 {
    let lines = &STATE.lines;
    let get = lines.option_original.get().unwrap_or_else(c_api::option_getter);
    let on = c_api::option_get(get, config, key, fallback);
    let session = STATE.answer.armed.get() != 0 && x4::gate::active();
    let off = lines.readout_off.get() != 0;
    if session && off {
        lines.readout_asked.fetch_add(1, Ordering::SeqCst);
        if on != 0 {
            lines.readout_off_count.fetch_add(1, Ordering::SeqCst);
        }
    }
    let on = readout_answer(on, session, off);
    if on != 0 && session && x4::gate::on_frame_thread() {
        let player = match lines.player.get() {
            Some(test) => test(),
            None => c_api::player_now(),
        };
        let find = lines.speaker_original.get().unwrap_or_else(c_api::speaker_finder);
        let entity = guard::catch(Filter::AccessViolation, || {
            if player.value() != 0 { c_api::speaker_find(find, player) } else { Opaque::NULL }
        })
        .unwrap_or(Opaque::NULL);
        if let Some(entity) = Address::new(entity.value()).component()
            && let Some(id) = entity.get(component::RUNTIME_ID)
        {
            let scope = c_api::scope_slot();
            speaker_note(id, if scope != 0 { scope } else { 1 }, KIND_READOUT);
        }
    }
    on
}

#[cfg(test)]
mod tests {
    use super::readout_answer;

    /// Preserve the stock option outside the session and while suppression is disabled.
    #[test]
    fn readout_suppression_is_session_local() {
        for original in [0, 1, 255] {
            assert_eq!(readout_answer(original, true, true), 0);
            assert_eq!(readout_answer(original, false, true), original);
            assert_eq!(readout_answer(original, true, false), original);
        }
    }
}
