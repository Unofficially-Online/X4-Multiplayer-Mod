//! WHICH MODEL FLIES A SHIP is also a number in each of the two pathing banks of its autopilot (+0xc8), and X4 asks the bank it
//! reads, not the autopilot, when it works out what the ship can fly (0xea1e80): one without a model, or steered by hand, that
//! slides sideways faster than its limit gets more thrust to that side. X4 writes the number at the end of a full update, and
//! when it makes a model (0xe87cf0), each time into the bank whose turn it is to be written; the other one has it a pass later.
//! All that is READING. The number is in no record.
//! A ship that crosses may lie in a dock on one PC still. That PC makes it an autopilot and a model in the step of the crossing,
//! so the bank X4 reads says "none" there and the ship's own model on all others; and behind the crossing every PC has X4 work
//! out in that same step what the ship can fly (`powers`). MEASURED (0565, seven games, some 11,600 crossings): two ships came
//! out of it with another limit to one side on one PC (jumps65-far, 10,573, b22d4; hl65-loop, 8,045, 9489d), both lay in a
//! dock there and on no other, and `sown_pw_sum` was apart from there to the end. That it was this number is INFERENCE. Such a
//! ship may brake otherwise for 8 to 10 s, until X4 works it out again.
//! So every PC writes the number of the model the autopilot has into both banks, as X4 does when it loads a save (0xe86bb0): for a
//! ship that crosses or is put once more, before its limits are worked out, and for all of a sector that is handed over or
//! opens (`kept`). Which model it has is told, or X4's choice from what is told.
//! `sown_fm_set`: ships that crossed, `sown_fm_sum`: what their banks say, by their keys; both the same on every PC.
//! `sown_fm_other`: those of them where the bank X4 reads said otherwise, each PC's own: above 0 on one PC alone is the case.
//! `sown_fm_last`: step, ship, what that bank said and what it says. `sown_fm_open`: the same at a hand-over or an opening, each
//! PC's own. `sown_fm_unknown`: ships whose model does not say its number, whose banks stay as they are: must be 0.
//! THE RED'S MARK: `sown_pw_sum` alike to the end.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::{component, flight_control_model, navigation_agent, pathing_manager, pathing_state};
use x4::{Address, Row, gate, image};

use super::events::count;
use super::lasts::Lasts;
use super::{built, leave};

/// In a bank: the number of the model that flies the ship; 0: none.
const MODEL: usize = 0xc8;
/// How X4's function that says a model's number begins, and what stands behind the number: it does nothing else. READ in
/// Steam's and in GOG's X4 for all six models.
const SAYS: u8 = 0xb8;
const BACK: u8 = 0xc3;

/// See the head: `sown_fm_set`,
static SET: AtomicU64 = AtomicU64::new(0);
/// `sown_fm_sum`,
static SUM: AtomicU64 = AtomicU64::new(0);
/// `sown_fm_other`,
static OTHER: AtomicU64 = AtomicU64::new(0);
/// `sown_fm_unknown`,
static UNKNOWN: AtomicU64 = AtomicU64::new(0);
/// `sown_fm_open`
static OPEN: AtomicU64 = AtomicU64::new(0);
/// and `sown_fm_last`.
static LAST: Lasts<4, 4> = Lasts::new();

/// Another session begins.
pub(super) fn forget() {
    [&SET, &SUM, &OTHER, &UNKNOWN, &OPEN].into_iter().for_each(|own| own.store(0, Relaxed));
    LAST.clear();
}

/// X4's number of the flight model `model`; None: it does not say it in the way we know.
fn number_of(model: Address) -> Option<u32> {
    if model.is_null() {
        return Some(0);
    }
    let table = model.read::<Address>()?;
    let code = table.offset(flight_control_model::slot::KIND.offset()).read::<Address>()?;
    match code.read::<[u8; 6]>()? {
        [SAYS, number @ .., BACK] => Some(u32::from_le_bytes(number)),
        _ => None,
    }
}

/// Both banks of the live `agent` say which model it has: what they said, and what they say now. None: that is not known, and
/// they are as they were.
pub(super) fn says(agent: Address) -> Option<([u32; 2], u32)> {
    let number = number_of(agent.offset(navigation_agent::FLIGHT_MODEL).load_plain::<Address>())?;
    let said = [0, 1].map(|bank| {
        let at =
            agent.offset(navigation_agent::STATE_BANKS + bank * pathing_state::BANK_SIZE as usize + MODEL);
        let was = at.load_plain::<u32>();
        at.store_plain::<u32>(number);
        was
    });
    Some((said, number))
}

/// The same, and what the bank said that X4 reads in this step.
fn read_said(agent: Address) -> Option<(u32, u32)> {
    let Some((said, number)) = says(agent) else {
        count(&UNKNOWN);
        return None;
    };
    let index =
        image::address(pathing_manager::global::STATE_BUFFER_INDEX_READ.rva).read::<u32>().unwrap_or(0);
    Some((said[(index & 1) as usize], number))
}

/// The ship of the live `agent` has crossed, or was put once more, and its state is in: every PC in the same step.
pub(super) fn crossed(agent: Address) {
    let Some((said, number)) = read_said(agent) else { return };
    let ship = agent.offset(navigation_agent::COMPONENT).read::<Address>().filter(|own| !own.is_null());
    let runtime = ship.and_then(|own| own.offset(component::RUNTIME_ID.offset).read::<u64>()).unwrap_or(0);
    let key = Some(runtime).filter(|&own| own != 0).and_then(leave::key_told).unwrap_or(0);
    count(&SET);
    SUM.fetch_add(built::more(key, u64::from(number), 0, 0), Relaxed);
    if said != number {
        count(&OTHER);
        LAST.add([gate::tick(), key, said.into(), number.into()]);
    }
}

/// The sector of the live `agent` is handed over or opens: every PC in the same step.
pub(super) fn settles(agent: Address) {
    if read_said(agent).is_some_and(|(said, number)| said != number) {
        count(&OPEN);
    }
}

/// The part of the `PERF_FRESH` row.
pub(super) fn fresh_fields(row: &mut Row<'_>) {
    row.u64("sown_fm_set", SET.load(Relaxed)).hex_u64("sown_fm_sum", SUM.load(Relaxed));
    row.u64("sown_fm_other", OTHER.load(Relaxed)).u64("sown_fm_open", OPEN.load(Relaxed));
    row.u64("sown_fm_unknown", UNKNOWN.load(Relaxed));
    LAST.field(row, "sown_fm_last");
}
