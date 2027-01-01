//! HOW NEAR A PLAYER IS, SAID WHILE A SECTOR CHANGES HANDS. In the step of a hand-over `travel::everybodys` takes the owner off a
//! sector, does on every PC what makes it the same everywhere, and gives the owner back where the sector is to stand or fly
//! until it is found equal. Where it opens it has none from then on. For that moment it was everybody's, so what X4 said in it of
//! how near a player is (`events::nearness`) was heard by each PC's scripts at once, and by nobody elsewhere. Before it that is the
//! owner's to tell, behind it too, and behind an opening nobody hears it until X4 has looked (`just_open`).
//! X4 does say such things then: it looks at all that drifts (`zones`), and what is no longer where its zone is it hangs into
//! another one. There it works out anew how near somebody is, by the views that count on this PC.
//! MEASURED (row 529, fight503-0595w1-pairs, both logs): in 12,804 PC 1's last turn of the sector b8469 went in, for player 2 came
//! there, too. In that step PC 2 alone hung the wreck bada0 into the zone bc866, X4 gave it the level 6 there, and X4's script for
//! the people near a player (NPC_Instantiation: OnObjectInvisible, StopTrackingObject, RemoveNPCs) took three numbers all PCs share,
//! on that PC alone. The worlds parted by those for good. That it was this event, heard in this moment, is READING: no row names
//! the event or the moment. The same three numbers stood alone on one PC in two older games (ten-0585-20-starts, 13,510, and
//! hl01-loop, 5,613): nobody has looked whether by this.
//! So in that moment such an event goes the way it goes before and behind it: the owner tells it, the others hear their own of no
//! thing there; and where the sector opens nobody hears it: behind X4's look every PC raises told -> new by itself.
//! Only X4's word of the level and that rooms go (`crossed::SILENT`). That a bay lets go of a ship comes of other causes, too,
//! which are the same on every PC in that step, and is heard as ever.
//! NOT COVERED: what else X4 says while it hangs such a thing elsewhere, that it left a zone and came into one. `sown_xh_heard`
//! counts all events that scripts heard at once in that moment of a thing in that sector, and `sown_xh_last` has the last one,
//! `step:kind:thing`: unlike on two PCs names the next hole of this kind.
//! `sown_xh_told`: questions this answered, each PC's own; above 0 this was needed and stands. `X4MP_HANDED_NEAR=0`, the same on
//! every PC: as before, for the red game.
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use x4::data::script_event_handler;
use x4::{Address, Cell, Row, gate, net};

use super::events::{self, count};
use super::{Decides, attention, leave, local};
use crate::determinism::attention::view_points;

/// The switch.
const SWITCH: &CStr = c"X4MP_HANDED_NEAR";

/// A sector that changes hands now: its key, the slot that has it again behind this moment (0: nobody, it opens), the step.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Moment {
    pub(super) sector: u64,
    pub(super) slot: u32,
    pub(super) step: u64,
}

impl Moment {
    /// None.
    const NONE: Self = Self { sector: 0, slot: 0, step: 0 };

    /// It is the one of `sector` in the step `step`.
    pub(super) fn is_of(&self, sector: u64, step: u64) -> bool {
        sector != 0 && (self.sector, self.step) == (sector, step)
    }

    /// Who tells what goes on in its sector, on the PC of the slot `own`. None: nobody, it opens.
    pub(super) fn teller(&self, own: u32) -> Option<Decides> {
        (self.slot != 0).then_some(if self.slot == own { Decides::Here } else { Decides::Elsewhere })
    }
}

/// The present one, on the frame thread. One that was not ended, for its sector could not be read, is over with its step.
static NOW: Cell<Moment> = Cell::new(Moment::NONE);
/// It is as the head says.
static IS_ON: AtomicBool = AtomicBool::new(true);

/// See the head.
static TOLD: AtomicU64 = AtomicU64::new(0);
static HEARD: AtomicU64 = AtomicU64::new(0);
/// The last one heard: the step, the kind, the key of the thing.
static LAST: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];

/// Another session begins.
pub(super) fn forget() {
    let mut text = [0; 4];
    let length = net::environment_variable(SWITCH, &mut text);
    IS_ON.store(!(length == 1 && text[0] == b'0'), Relaxed);
    NOW.set(Moment::NONE);
    [&TOLD, &HEARD].into_iter().chain(&LAST).for_each(|own| own.store(0, Relaxed));
}

/// Every PC in the same step: the sector `sector` has no owner for a moment, and that of `slot` again behind it, or none where it
/// opens (0).
pub(super) fn begins(sector: u64, slot: u32) {
    NOW.set(Moment { sector, slot, step: gate::tick() });
}

/// That moment is over.
pub(super) fn ends() {
    NOW.set(Moment::NONE);
}

/// Some sector changes hands now.
pub(super) fn is_any() -> bool {
    NOW.get().sector != 0
}

/// The moment of the sector `sector`, if this is it.
fn now_of(sector: u64) -> Option<Moment> {
    Some(NOW.get()).filter(|own| own.is_of(sector, gate::tick()))
}

/// Who tells how near somebody is to what lies in the sector `sector`: who decides for it, but in that moment who did before it.
pub(super) fn decides(sector: u64) -> Decides {
    let known = super::decides(sector);
    if known != Decides::Everyone || !IS_ON.load(Relaxed) || !attention::is_on() {
        return known;
    }
    let teller = now_of(sector).and_then(|own| own.teller(view_points::local_slot_now()));
    TOLD.fetch_add(teller.is_some().into(), Relaxed);
    teller.unwrap_or(known)
}

/// The sector `sector` opens now: what X4 says of how near somebody is to what was told of there is heard by nobody.
pub(super) fn is_opening(sector: u64) -> bool {
    let is_so = IS_ON.load(Relaxed) && attention::is_on() && now_of(sector).is_some_and(|own| own.slot == 0);
    TOLD.fetch_add(is_so.into(), Relaxed);
    is_so
}

/// A script every PC runs hears the event in `script` at once.
pub(super) fn heard(script: Address) {
    if !is_any() {
        return;
    }
    let Some((runtime, own)) = events::about(script) else { return };
    if now_of(local::sector_key(own.value())).is_none() {
        return;
    }
    count(&HEARD);
    let kind = script.offset(script_event_handler::EVENT_ID).read::<u32>().unwrap_or(0);
    let last = [gate::tick(), kind.into(), leave::key_by_all(runtime).unwrap_or(0)];
    LAST.iter().zip(last).for_each(|(to, own)| to.store(own, Relaxed));
}

/// The part of the `PERF_NEXT` row.
pub(super) fn next_fields(row: &mut Row<'_>) {
    row.u64("sown_xh_told", TOLD.load(Relaxed)).u64("sown_xh_heard", HEARD.load(Relaxed));
    row.key("sown_xh_last").append_u64(LAST[0].load(Relaxed));
    row.append_char(b':').append_hex(LAST[1].load(Relaxed) as u32);
    row.append_char(b':').append_hex_u64(LAST[2].load(Relaxed));
}
