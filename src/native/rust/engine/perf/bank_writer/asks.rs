//! X4MP_SECTOR_SPEEDS_ROWS=1 (unset: 0), a measurement: who asks for speeds in a step, zones and the objects in them.
//!
//! X4 publishes the speed of an object far from every player only while the object asks for itself, for two builds after
//! it got a parent (flags 19) or lost its flight controller (18), or while its zone asks (7f). Two clients whose asks
//! stand a step apart keep other speeds published for long (speeds.rs). One line a step in the client's note file, so
//! two files side by side name the first step, the asker and the kind of the ask that part:
//! `own step=N <asker>:<builds left, 0 a lasting one><kind><flags><s|-><speed>,... n=<asks> sum=<of all>`. `s`: its
//! sector keeps places published; the speed: 16 bits of what its flight state has now, 0000 without one. It reads only.
use core::ffi::CStr;
use core::sync::atomic::AtomicU32;

use x4::data::{component, galaxy, navigation_controller, pathing_state, player_controller};
use x4::lockstep::mix;
use x4::{Cell, Row, image};

use super::walk::{entries, ld};
use super::{UNREAD, read, x4_needs as n};
use crate::diagnostics::crash_note::note_write;

/// The switch.
const SWITCH: &CStr = c"X4MP_SECTOR_SPEEDS_ROWS";
/// Request flag: the speed.
const SPEED: u32 = 0x10;
/// Requests of one list looked at.
const REQUESTS: usize = 16;
/// Objects named in one line; the others are in the sum only.
const NAMED: u64 = 128;
/// The lines go out when this much is there.
const FULL: usize = 1 << 16;
/// Room behind it for one more step.
const ROOM: usize = FULL + (1 << 13);
/// They go out after so many steps too, so a client that stops keeps its last ones.
const STEPS: u64 = 200;
/// Where a flight state has its speed.
const FLIGHT_SPEED: usize = 0x40;

/// A step's line: the step, its asks, their sum.
#[derive(Clone, Copy)]
struct Line {
    /// The step.
    tick: u64,
    /// Its asks for speeds.
    count: u64,
    /// The asks added up, their order left out.
    sum: u64,
}

/// The switch, read once.
static MODE: AtomicU32 = AtomicU32::new(UNREAD);
/// The build that runs is the galaxy's.
static WORLD: Cell<bool> = Cell::new(false);
/// The line that is open (frame thread, as all here); a count of 0: none.
static OPEN: Cell<Line> = Cell::new(Line { tick: 0, count: 0, sum: 0 });
/// The step the last lines went out in.
static GIVEN: Cell<u64> = Cell::new(0);
/// Lines not written yet.
static TEXT: Cell<[u8; ROOM]> = Cell::new([0; ROOM]);
/// Their length.
static LENGTH: Cell<usize> = Cell::new(0);
/// Asks of all steps, their sum.
static ALL: Cell<[u64; 2]> = Cell::new([0; 2]);

/// Asked for.
#[inline]
pub(super) fn on() -> bool {
    read(&MODE, SWITCH, 1, 0) == 1
}

/// The requests for speeds in `list`: the builds each still lives (0: a lasting one), its kind, its flags.
fn asked(list: usize) -> impl Iterator<Item = [u32; 3]> {
    let (first, count) = entries(list);
    (0..count.min(REQUESTS)).map(move |k| first + k * n::ENTRY_SIZE).filter_map(|entry| {
        let flags = ld::<u32>(entry + n::ENTRY_FLAGS);
        let interval = ld::<f64>(entry + n::ENTRY_INTERVAL);
        let left = if interval >= 0.0 { 0 } else { 1 + u32::from(interval < -0.5) };
        (flags & SPEED != 0).then(|| [left, ld::<u32>(entry), flags])
    })
}

/// 16 bits of the speed `object`'s flight state has; 0 without one.
fn flight(object: usize) -> u32 {
    let controller = ld::<usize>(object + n::MOVEMENT_CONTROLLER);
    let flies = controller != 0
        && [navigation_controller::global::VTABLE.rva, player_controller::global::VTABLE.rva]
            .iter()
            .any(|&table| ld::<usize>(controller) == image::p(table) as usize);
    let slots = if flies { ld::<usize>(controller + navigation_controller::STATE_SLOTS) } else { 0 };
    if slots == 0 {
        return 0;
    }
    let bank = image::read_global::<u32>(&navigation_controller::proposed::global::BANK_READ).unwrap_or(0)
        as usize
        & 1;
    let speed = ld::<[u32; 3]>(slots + bank * pathing_state::BANK_SIZE as usize + FLIGHT_SPEED);
    speed.iter().fold(1, |hash, &word| mix(hash ^ u64::from(word))) as u32 & 0xffff | 1
}

/// What `write` appends to the lines; a piece that finds no room is left out.
fn append(write: impl FnOnce(&mut Row<'_>)) {
    let mut length = LENGTH.get();
    TEXT.with_mut(|text| {
        let mut row = Row::begin(&mut text[length..]);
        write(&mut row);
        length += usize::try_from(row.end()).unwrap_or(0);
    });
    LENGTH.set(length);
}

/// The open line ends; the lines go out when there are enough of them.
fn end(now: u64) {
    let line = OPEN.get();
    append(|row| {
        row.append_text(" n=")
            .append_u64(line.count)
            .append_text(" sum=")
            .append_hex64(line.sum)
            .append_text("\n");
    });
    let [count, sum] = ALL.get();
    ALL.set([count + line.count, mix(sum ^ mix(line.tick) ^ line.sum)]);
    if LENGTH.get() >= FULL || now.wrapping_sub(GIVEN.get()) >= STEPS {
        TEXT.with_mut(|text| note_write::write(&text[..LENGTH.get()]));
        LENGTH.set(0);
        GIVEN.set(now);
    }
}

/// X4 begins a build with `component`. It builds things without a parent too, some of them one client's own (a map, a
/// display), which are no zones and no objects of zones: only the galaxy's build counts.
pub(super) fn root(component: usize) {
    WORLD.set(ld::<usize>(component) == image::p(galaxy::global::VTABLE.rva) as usize);
}

/// X4's build of `object`, a zone or a zone's own child, begins; `list`: its own requests, not read yet; `kept`: its
/// sector keeps places published.
pub(super) fn note(object: usize, list: usize, kept: bool) {
    if list != 0 && WORLD.get() {
        asked(list).for_each(|ask| one(object, ask, kept));
    }
}

/// One request of `object`.
fn one(object: usize, ask: [u32; 3], kept: bool) {
    let [left, kind, flags] = ask;
    let now = x4::gate::tick();
    let mut line = OPEN.get();
    if line.count != 0 && line.tick != now {
        end(now);
        line.count = 0;
    }
    if line.count == 0 {
        line = Line { tick: now, count: 0, sum: 0 };
        append(|row| {
            row.append_text("own step=").append_u64(now);
        });
    }
    let id = ld::<u64>(object + component::RUNTIME_ID.offset);
    let speed = flight(object);
    if line.count < NAMED {
        append(|row| {
            row.append_text(if line.count == 0 { " " } else { "," }).append_hex_u64(id).append_text(":");
            row.append_u64(u64::from(left)).append_hex(kind).append_hex_digits(flags, 2);
            row.append_text(if kept { "s" } else { "-" });
            row.append_hex_digits(speed, 4);
        });
    }
    line.count += 1;
    // added up: the order of a zone's children does not count
    line.sum =
        line.sum.wrapping_add(mix(
            ask.iter().fold(mix(id), |hash, &word| mix(hash ^ u64::from(word))) ^ u64::from(speed)
        ));
    OPEN.set(line);
}

/// The status row's fields.
pub(super) fn fields(row: &mut Row<'_>) {
    if on() {
        let [count, sum] = ALL.get();
        row.u64("ss_own", count).key("ss_own_sum").append_hex64(sum);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A list with `requests` inside: kind and flags, class, interval, last time.
    fn list(requests: &[(u32, u32, f64)]) -> [u64; 18] {
        let mut list = [0; 18];
        for (k, &(kind, flags, interval)) in requests.iter().enumerate() {
            list[4 * k] = u64::from(kind) | u64::from(flags) << 32;
            list[4 * k + 2] = interval.to_bits();
        }
        list[16] = 4;
        list[17] = requests.len() as u64;
        list
    }

    /// The requests for speeds count, with the builds they still live; none that does not ask for them.
    #[test]
    fn requests_for_speeds() {
        let of = |requests: &[(u32, u32, f64)], expected: &[[u32; 3]]| {
            let mut list = list(requests);
            assert!(asked(core::ptr::from_mut(&mut list).expose_provenance()).eq(expected.iter().copied()));
        };
        of(&[], &[]);
        of(&[(3, 0x7f, 0.0), (7, 0x19, -1.0)], &[[0, 3, 0x7f], [2, 7, 0x19]]);
        of(&[(7, 0x18, -0.5)], &[[1, 7, 0x18]]);
        of(&[(7, 9, -1.0), (2, 0x4f, 0.0)], &[]);
    }
}
