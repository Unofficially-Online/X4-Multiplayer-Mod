//! For a test: every warp with who found it (X4MP_PASSAGES=1, off by default).
//! X4 moves a ship along its path in the ship's own update, and also when somebody asks for its place at a later time; a
//! ship that reaches a gate or the mouth of a highway on that way is warped from there. So a question only one PC asks can
//! put a passage into another step. `WARP_RNG_ROW` names the step and the call, but not who began it, and only round a
//! desync. This row (`PASSAGE_ROW`) stands in the log for each warp of the whole game: who goes where, the step it was
//! posted in and the one it comes in, the sum of the place it is given, and the callers of its constructor in X4, the
//! innermost first. Two PCs must have the same rows but for `chain`. It reads only, and nothing reads it back.
use core::sync::atomic::{AtomicBool, Ordering::Relaxed};

use x4::c::Opaque;
use x4::data::{component, warp_event};
use x4::sync::SrwLock;
use x4::{Address, Cell, Row, gate, lockstep, net, stack};

use super::c_api;
use super::poster_note::poster_slot;
use super::types::{KEY_NONE, Poster, TRANSFORM_BYTES};
use crate::diagnostics::crash_note::note_aside;

/// See above.
const SWITCH: &core::ffi::CStr = c"X4MP_PASSAGES";
/// Warps on their way at once, at most; one more takes the place of another, whose row then has no callers.
const ROOM: usize = 1 << 9;
/// Callers kept: from the constructor over the question or the update to who began it.
const CALLERS: usize = 20;
/// Words of a place.
const PLACE_WORDS: usize = TRANSFORM_BYTES / 8;
/// Bytes of a row: ten a caller, and the rest.
const ROW: usize = 512;

/// How a warp began.
#[derive(Clone, Copy)]
struct Begun {
    /// The event's address, 0: free.
    event: usize,
    /// The sum of the place it was made with, 0: could not be read.
    place: u64,
    /// The callers, innermost first; 0 behind the last.
    chain: [u32; CALLERS],
}

impl Begun {
    /// Nothing is on its way.
    const NONE: Self = Self { event: 0, place: 0, chain: [0; CALLERS] };
}

/// The switch.
static IS_ON: AtomicBool = AtomicBool::new(false);
/// The warps on their way, by their event's address,
static BEGUN: Cell<[Begun; ROOM]> = Cell::new([Begun::NONE; ROOM]);
/// under this lock: they are made on any thread.
static LOCK: SrwLock = SrwLock::new();

/// The module is armed: a session begins.
pub(super) fn arm() {
    let mut text = [0u8; 4];
    let is_on = net::environment_variable(SWITCH, &mut text) == 1 && text[0] == b'1';
    LOCK.with_exclusive(|| BEGUN.fill(Begun::NONE));
    IS_ON.store(is_on, Relaxed);
}

/// The place in the table.
fn slot(event: usize) -> usize {
    poster_slot(event) as usize & (ROOM - 1)
}

/// The sum of a place's words.
pub(super) fn sum_of(words: &[u64; PLACE_WORDS]) -> u64 {
    words.iter().fold(1, |sum, &word| lockstep::mix(sum ^ word))
}

/// X4 has made the event of a warp with the place at `transform`. Any thread, inside X4's own call.
#[inline(always)]
pub(super) fn begun(event: usize, transform: Address) {
    if !IS_ON.load(Relaxed) {
        return;
    }
    let mut chain = [0; CALLERS];
    stack::capture_rvas(0, &mut chain);
    let place = transform.read::<[u64; PLACE_WORDS]>().map_or(0, |words| sum_of(&words));
    LOCK.with_exclusive(|| BEGUN.set_at(slot(event), Begun { event, place, chain }));
}

/// The warp `event` comes to `listener` now, posted as `poster` says; `is_held`: another PC's word decides it, X4 does
/// nothing here. Before X4 has it: the event is gone behind that.
pub(super) fn comes(event: Opaque, listener: Opaque, poster: &Poster, is_held: bool) {
    if !IS_ON.load(Relaxed) || event.is_null() {
        return;
    }
    let begun = LOCK.with_exclusive(|| {
        let at = slot(event.value());
        let begun = BEGUN.at(at);
        if begun.event != event.value() {
            return Begun::NONE;
        }
        BEGUN.set_at(at, Begun::NONE);
        begun
    });
    let key_of = |id: Option<u64>| {
        let mut class = KEY_NONE;
        id.filter(|&id| id != 0).map_or(0, |id| c_api::world_identity_key(id, &mut class))
    };
    let who = key_of(Address::new(listener.value()).offset(component::RUNTIME_ID.offset).read());
    let space = key_of(Address::new(event.value()).offset(warp_event::TARGET_SPACE).read());
    let mut out = [0; ROW];
    let mut row = Row::begin(&mut out);
    row.append_text("[X4LAN] NATIVE_GATE PASSAGE_ROW").u64("tick", gate::tick()).hex64("key", who);
    row.hex64("space", space).u64("posted", poster.tick).hex("site", poster.site);
    row.ctext("thread", c_api::path_thread_name(u32::from(poster.thread))).hex64("place", begun.place);
    row.flag("held", is_held).key("chain");
    chain_write(&mut row, &begun.chain);
    row.append_text("\n");
    let length = row.end() as usize;
    note_aside::write(&out[..length]);
}

/// The callers, `-` when there are none.
pub(super) fn chain_write(row: &mut Row<'_>, chain: &[u32]) {
    let mut before = "";
    for &caller in chain.iter().take_while(|&&caller| caller != 0) {
        row.append_text(before).append_hex(caller);
        before = ",";
    }
    if before.is_empty() {
        row.append_text("-");
    }
}
