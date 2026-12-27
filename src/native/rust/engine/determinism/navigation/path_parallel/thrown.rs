//! What throws a ship out of its sector. In 18 of 321 games of players the place of a very small ship grew again and
//! again, far beyond every sector, until it was no number any more; the zones X4 makes for such a ship lie as far out,
//! and the save has them all. MEASURED in a save of ours: a craft of the traffic police, its places on one line through
//! a station, at 505,500 m from it times 1, 2, 3, 4, 6, 8, 12 and so on, on both sides.
//! The rows here name the ship in the step it happens (`THROWN_ROW` in the note file), and say what its update had
//! before and behind it. They read only, and nothing reads them back.
//! `why`: `jump`, its update moved it farther than any ship flies in a step; `out`, its update put it beyond `FAR`;
//! `came`, it was out there before its update began: an order or a change of its frame did it; `on`, it was out there
//! and is twice as far or half as far now; `home`, it is back. A ship in a superhighway is rightly that far out.
//! Not covered: a ship the quick look (`fast_cheap`) has copied, until its own turn; the Linux game's own pass.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::{component, navigation_agent, navigation_controller, pathing_agent, pathing_state};
use x4::{Address, Row, gate, image};

use super::state::STATE;
use crate::diagnostics::crash_note::note_aside;

/// So far from the middle of what it flies in, in metres along one axis, no ship has anything to do.
const FAR: f32 = 1e6;
/// So far no ship flies in a step,
const JUMP: f32 = 2e4;
/// and so far no craft of a station's traffic.
const TRAFFIC_JUMP: f32 = 500.0;
/// Rows of a game, at most: of ships out there and back, and of a station's traffic,
const ROWS: u64 = 600;
/// and of the jumps of all others: none. Nearly each of these is a ship that lands or starts: its place counts from what
/// it lands on, then from the zone again (MEASURED: 504 of 510 in far-g-1). The pass itself forces every row to the disk,
/// and where several ships start at once a slow disk held the pass, and with it the step, for seconds.
const JUMP_ROWS: u64 = 0;
/// Ships that are out there and known, at most.
const KNOWN: usize = 256;
/// The agent: the zone it is in,
const ZONE: usize = 0xef8;
/// what it flies in relation to, 0: that zone;
const RELATIVE_TO: usize = 0xf48;
/// the highway it is in.
const HIGHWAY: usize = 0xf08;
/// The ship: what holds it. A step's events change it before the agent hears of its new zone.
const PARENT: usize = 0x70;
/// Bytes of one way point.
const WAY_POINT: usize = 0x90;
/// What a way point is for.
const WAY_KIND: usize = 0x60;
/// The flight model: where it goes (all models), then the linear one's start, times and share of the way.
const MODEL_TARGET: usize = 0x20;
/// Words of that.
const MODEL_WORDS: usize = 40;
/// Words of the target alone.
const TARGET_WORDS: usize = 16;
/// The table of functions of the far ships' model,
const LINEAR_MODEL: u32 = 0x2c4_f610;
/// and of the one a station's traffic flies by.
const TRAFFIC_MODEL: u32 = 0x2c4_f8d0;
/// In a bank: the traffic has told a place for this step, and that place;
const TRAFFIC_TELLS: usize = 0x158;
/// the same.
const TRAFFIC_PLACE: usize = 0xd0;
/// The agent is one the traffic moves.
const TRAFFIC_MOVES: usize = 0xf5f;

/// Rows written, or left out behind the last one,
static WRITTEN: AtomicU64 = AtomicU64::new(0);
/// and those of jumps.
static JUMPS: AtomicU64 = AtomicU64::new(0);
/// Runtime IDs of the ships that are out there, 0: free.
static OUT: [AtomicU64; KNOWN] = [const { AtomicU64::new(0) }; KNOWN];

/// A place or a speed.
type Four = [f32; 4];

/// The farthest of the three.
fn reach(place: &Four) -> f32 {
    let [x, y, z, _] = place.map(f32::abs);
    // a number that is none is farther than all
    if x.is_nan() || y.is_nan() || z.is_nan() { f32::INFINITY } else { x.max(y).max(z) }
}

/// Why there is a row, None: nothing to tell. `known`: the ship is one of those out there.
fn why(was: &Four, now: &Four, jump: f32, known: bool) -> Option<&'static str> {
    let [before, behind] = [reach(was), reach(now)];
    if before > FAR && !known {
        return Some("came");
    }
    if behind > FAR {
        if before <= FAR {
            return Some("out");
        }
        return (behind > 2.0 * before || behind < 0.5 * before).then_some("on");
    }
    if before > FAR {
        return Some("home");
    }
    let way = [now[0] - was[0], now[1] - was[1], now[2] - was[2], 0.0];
    (reach(&way) > jump).then_some("jump")
}

/// What an agent's update begins with.
pub(super) struct Before {
    /// Where it is and how fast,
    place: Four,
    /// the same,
    speed: Four,
    /// what its flight model has, when it is worked out in full,
    model: Option<[f32; MODEL_WORDS]>,
    /// and how far it goes in a step at most.
    jump: f32,
}

/// The place and the speed of `agent` in the bank the word at `selector` names.
fn bank(agent: Address, selector: u32) -> [Four; 2] {
    let which = image::address(selector).load_plain::<u32>() as usize & 1;
    let state =
        agent.offset(pathing_agent::proposed::STATE_SLOTS + which * pathing_state::BANK_SIZE as usize);
    [state.load_plain(), state.offset(pathing_state::proposed::LINEAR_VELOCITY).load_plain()]
}

/// Before the update of `agent` on a worker; None: no session plays, or the agent is a test's.
#[inline]
pub(super) fn before(agent: usize, cheap: u8) -> Option<Before> {
    if !gate::active() || STATE.tests.agent.get().is_some() {
        return None;
    }
    let agent = Address::new(agent);
    let [place, speed] = bank(agent, navigation_controller::proposed::global::BANK_READ.rva);
    let model = agent.offset(navigation_agent::FLIGHT_MODEL).load_plain::<Address>();
    let own = kind(model);
    let jump = if own == TRAFFIC_MODEL { TRAFFIC_JUMP } else { JUMP };
    // X4 has a cheap way for the linear model alone
    let model = (own != 0 && (cheap == 0 || own != LINEAR_MODEL)).then(|| {
        // the others are not known to be as long
        let is_known = [LINEAR_MODEL, TRAFFIC_MODEL].contains(&own);
        let mut words = [0.0; MODEL_WORDS];
        let from = model.offset(MODEL_TARGET);
        words[..TARGET_WORDS].copy_from_slice(&from.load_plain::<[f32; TARGET_WORDS]>());
        if is_known { from.load_plain() } else { words }
    });
    Some(Before { place, speed, model, jump })
}

/// Behind it.
#[inline]
pub(super) fn after(agent: usize, cheap: u8, time: f64, was: Option<&Before>) {
    let Some(was) = was else { return };
    let own = Address::new(agent);
    let [place, speed] = bank(own, navigation_controller::proposed::global::BANK_WRITE.rva);
    let way = [place[0] - was.place[0], place[1] - was.place[1], place[2] - was.place[2], 0.0];
    if reach(&place) <= FAR && reach(&was.place) <= FAR && reach(&way) <= was.jump {
        return;
    }
    tell(own, cheap, time, was, &place, &speed);
}

/// Whether `ship` is among those out there, and it is from now on, or no longer.
fn known(ship: u64, is_out: bool) -> bool {
    let had = OUT.iter().find(|one| one.load(Relaxed) == ship);
    match (had, is_out) {
        (Some(one), false) => one.store(0, Relaxed),
        (None, true) => {
            let _ = OUT.iter().any(|one| one.compare_exchange(0, ship, Relaxed, Relaxed).is_ok());
        }
        _ => {}
    }
    had.is_some()
}

/// What the object at `at` is, by its table of functions; 0: none.
fn kind(at: Address) -> u32 {
    if at.is_null() { 0 } else { image::rva900_of(at.load_plain::<Address>()) as u32 }
}

/// Three numbers.
fn three(row: &mut Row<'_>, name: &str, of: &[f32]) {
    row.append_text(name);
    for (i, &one) in of.iter().take(3).enumerate() {
        row.append_text(if i == 0 { "" } else { "," }).append_general(f64::from(one), 9);
    }
}

/// The row, if there is one.
#[cold]
fn tell(own: Address, cheap: u8, time: f64, was: &Before, place: &Four, speed: &Four) {
    let object = own.offset(navigation_agent::COMPONENT).load_plain::<Address>();
    if object.is_null() || gate::loading() {
        return;
    }
    let ship = object.offset(component::RUNTIME_ID.offset).load_plain::<u64>();
    let is_known = known(ship, reach(place) > FAR);
    let Some(why) = why(&was.place, place, was.jump, is_known) else { return };
    let is_common = why == "jump" && was.jump == JUMP;
    let (written, most) = if is_common { (&JUMPS, JUMP_ROWS) } else { (&WRITTEN, ROWS) };
    if written.fetch_add(1, Relaxed) >= most {
        return;
    }
    let word = |at: usize| own.offset(at).load_plain::<u64>();
    let [first, end] = own.offset(navigation_agent::PATH_FIRST).load_plain::<[usize; 2]>();
    let mut buffer = [0u8; 1024];
    let mut row = Row::begin(&mut buffer);
    row.append_text("[X4LAN] NATIVE_GATE THROWN_ROW tick=").append_u64(gate::tick());
    row.append_text(" why=").append_text(why).append_text(" ship=").append_hex_u64(ship);
    row.append_text(" class=").append_hex(kind(object));
    row.append_text(" full=").append_uint(u32::from(cheap == 0));
    row.append_text(" model=").append_hex(kind(own.offset(navigation_agent::FLIGHT_MODEL).load_plain()));
    row.append_text(" zone=").append_hex_u64(word(ZONE));
    let holds = object.offset(PARENT).load_plain::<Address>();
    if !holds.is_null() {
        row.append_text(" parent=");
        row.append_hex_u64(holds.offset(component::RUNTIME_ID.offset).load_plain::<u64>());
    }
    row.append_text(" with=").append_hex_u64(word(RELATIVE_TO));
    row.append_text(" highway=").append_hex_u64(word(HIGHWAY));
    row.append_text(" wing=").append_uint(u32::from(word(navigation_agent::FORMATION) != 0));
    row.append_text(" ways=").append_uint((end.wrapping_sub(first) / WAY_POINT) as u32);
    if first != end {
        row.append_text(" way=").append_hex(Address::new(first).offset(WAY_KIND).load_plain::<u32>());
    }
    three(&mut row, " was=", &was.place);
    three(&mut row, " now=", place);
    three(&mut row, " was_v=", &was.speed);
    three(&mut row, " now_v=", speed);
    if let Some(model) = &was.model {
        // +0x20 the target; the linear model: +0x70 the start, +0x88 the time of its last full turn (f64), +0x90 the
        // share of the way; the traffic's: +0x70 how far from the target it began, +0xb0 when (f64)
        three(&mut row, " target=", model);
        three(&mut row, " start=", &model[20..]);
        let is_traffic = kind(own.offset(navigation_agent::FLIGHT_MODEL).load_plain()) == TRAFFIC_MODEL;
        let at = if is_traffic { 36 } else { 26 };
        let last = f64::from_bits(u64::from(model[at].to_bits()) | u64::from(model[at + 1].to_bits()) << 32);
        row.append_text(" share=").append_general(f64::from(model[28]), 9);
        row.append_text(" age=").append_general(time - last, 9);
        if is_traffic {
            let which = image::address(navigation_controller::proposed::global::BANK_WRITE.rva);
            let which = which.load_plain::<u32>() as usize & 1;
            let slots = pathing_agent::proposed::STATE_SLOTS;
            let state = own.offset(slots + which * pathing_state::BANK_SIZE as usize);
            row.append_text(" moves=").append_uint(u32::from(own.offset(TRAFFIC_MOVES).load_plain::<u8>()));
            row.append_text(" tells=").append_uint(u32::from(state.offset(TRAFFIC_TELLS).load_plain::<u8>()));
            three(&mut row, " told=", &state.offset(TRAFFIC_PLACE).load_plain::<Four>());
        }
    }
    row.append_text("\r\n");
    let length = row.len();
    if length != 0 && length < buffer.len() {
        note_aside::write(&buffer[..length]); // the pass waits for this thread: never for the disk
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_row_only_for_a_ship_that_is_thrown() {
        let near = [100.0, 0.0, -49_000.0, 0.0];
        let on = [100.0, 0.0, -49_300.0, 0.0];
        let far = [-3.0e6, 1.0, 9.0e6, 0.0];
        let farther = [-3.0e7, 1.0, 9.0e7, 0.0];
        assert_eq!(why(&near, &on, JUMP, false), None, "it flies");
        assert_eq!(why(&near, &[100.0, 0.0, -9_000.0, 0.0], JUMP, false), Some("jump"));
        assert_eq!(why(&near, &[100.0, 0.0, -41_000.0, 0.0], TRAFFIC_JUMP, false), Some("jump"), "traffic");
        assert_eq!(why(&near, &far, JUMP, false), Some("out"));
        assert_eq!(why(&far, &far, JUMP, false), Some("came"), "not by its update");
        assert_eq!(why(&far, &far, JUMP, true), None, "it stays there");
        assert_eq!(why(&far, &farther, JUMP, true), Some("on"));
        assert_eq!(why(&farther, &near, JUMP, true), Some("home"));
        assert_eq!(why(&near, &[f32::NAN, 0.0, 0.0, 0.0], JUMP, false), Some("out"), "no number");
        let endless = [0.0, f32::INFINITY, 0.0, 0.0];
        assert_eq!(why(&endless, &[f32::NAN; 4], JUMP, true), None, "no farther than that");
    }

    #[test]
    fn who_is_out_there() {
        assert!(!known(0x7_0001, true) && known(0x7_0001, true));
        assert!(known(0x7_0001, false) && !known(0x7_0001, false));
    }
}
