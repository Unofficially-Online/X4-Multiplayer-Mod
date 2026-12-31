//! WHOEVER FLIES INTO A DOCK HAS ASKED FOR IT. X4 does that in the player's own turn (0x7113e0): with the flight control on and
//! no dock promised, a ship inside the bounds of a dock asks the station by itself. A ship that has just left its dock is inside
//! them, too, so X4 keeps in the player which dock that is, and asks for none until the ship is out of it. Beside it stands that
//! the player has only just taken the controls: then the first dock around the ship is noted and not asked for. And since
//! when a promised dock is waiting: after some time X4 takes the promise back.
//! Every PC writes these for each player by what it sees itself. In a sector with an owner the ship is right on the owner's PC
//! alone, so they may be otherwise on the others, and nothing told of them.
//! MEASURED (docks17-own2, docks18-own2): player 2's flight control went off as the ship lay in its dock (2,122 and 2,347) and
//! was on again in 3,268 and 3,323, behind the opening, as the ship had left it. In just that step the station gave it a dock
//! on player 1's PC, inside player 2's turn, and on player 2's PC it did not: one ship landed again, the other hung outside.
//! That the note was missing on the one PC is INFERENCE, `sown_dn_had` shows it.
//! So in the step a sector is handed over, and in the one it opens, every PC has for each player in it what X4 has when
//! somebody has just taken the controls: no dock noted, no time running. Where the ship is inside a dock the first turn notes
//! it, on every PC the same one.
//! `sown_dn_done`: players set so, `sown_dn_sum`: a number of who and when, both the same on every PC. Each PC's own:
//! `sown_dn_had`, a number of what stood there before: unlike says that this was needed. `sown_dn_strange`: what stood there was
//! nothing X4 writes, and was left alone; the goal is 0.
//! WHAT A PLAYER MAY SEE: X4 counts the time of a promised dock from the opening on. Who hovers inside a dock that was refused has
//! to ask by hand, or to fly out and in again.
//! Not covered: a player who goes from an owned sector into one that is everybody's: on the way, with the flight control on and
//! no dock around, X4 clears all three by itself (READING).
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::{Address, Row, gate, lockstep};

use super::events::count;
use super::{leave, local, scans};
use crate::determinism::attention::view_points::PLAYERS_MAX;

/// In a player: since when a promised dock waits, a time of the game;
const SINCE: usize = 0x8_a620;
/// not 0: the controls were only just taken;
const TAKEN: usize = 0x8_a628;
/// a script's word that a promised dock does not run out (0xba8800): left as it stands, `HAD` alone has it;
const KEPT: usize = 0x8_a629;
/// and the runtime ID of the dock the ship is in still, 0: none.
const DOCK: usize = 0x8_a630;
/// No time.
const NEVER: f64 = -1.0;
/// What `SUM` and `HAD` are made of, "X4LDNOTE".
const DOMAIN: u64 = 0x5834_4c44_4e4f_5445;

/// What X4 has noted in a player.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Notes {
    /// See `SINCE`.
    pub(super) since: f64,
    /// See `TAKEN`.
    pub(super) taken: u8,
    /// See `DOCK`.
    pub(super) dock: u64,
}

impl Notes {
    /// As X4 has it when somebody has just taken the controls.
    pub(super) const ANEW: Self = Self { since: NEVER, taken: 1, dock: 0 };

    /// X4 may have written this.
    pub(super) fn is_x4s(&self) -> bool {
        self.taken <= 1 && (self.since == NEVER || self.since >= 0.0 && self.since.is_finite())
    }

    /// What stands in the live `player`.
    fn of(player: Address) -> Self {
        Self {
            since: player.offset(SINCE).load_plain(),
            taken: player.offset(TAKEN).load_plain(),
            dock: player.offset(DOCK).load_plain(),
        }
    }

    /// The live `player` has this from now on.
    fn put(self, player: Address) {
        player.offset(SINCE).store_plain(self.since);
        player.offset(TAKEN).store_plain(self.taken);
        player.offset(DOCK).store_plain(self.dock);
    }
}

/// Players whose notes were begun anew,
static DONE: AtomicU64 = AtomicU64::new(0);
/// and who and when, in one number. Both the same on every PC.
static SUM: AtomicU64 = AtomicU64::new(0);
/// Each PC's own: what stood there before, in one number,
static HAD: AtomicU64 = AtomicU64::new(0);
/// and players in whom it was nothing X4 writes.
static STRANGE: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    [&DONE, &SUM, &HAD, &STRANGE].into_iter().for_each(|own| own.store(0, Relaxed));
}

/// Every PC, in the step the sector `key` is handed over and in the one it opens, behind its docks (`granted::give`).
pub(super) fn anew(key: u64) {
    for slot in 1..=PLAYERS_MAX as u32 {
        let player = scans::player_in(slot);
        if player.is_null() || local::sector_key(player.value()) != key {
            continue;
        }
        let had = Notes::of(player);
        if !had.is_x4s() {
            count(&STRANGE);
            continue;
        }
        let dock = leave::key_by_all(had.dock).unwrap_or(had.dock);
        let marks = u64::from(had.taken) | u64::from(player.offset(KEPT).load_plain::<u8>()) << 8;
        let what = lockstep::seed(DOMAIN, gate::tick(), slot.into(), dock, marks, had.since.to_bits());
        HAD.store(lockstep::mix(HAD.load(Relaxed) ^ what), Relaxed);
        Notes::ANEW.put(player);
        count(&DONE);
        SUM.store(lockstep::seed(SUM.load(Relaxed) ^ DOMAIN, gate::tick(), slot.into(), key, 0, 0), Relaxed);
    }
}

/// The part of the `PERF_HANDS` row.
pub(super) fn player_fields(row: &mut Row<'_>) {
    row.u64("sown_dn_done", DONE.load(Relaxed));
    row.hex_u64("sown_dn_sum", SUM.load(Relaxed));
    row.hex_u64("sown_dn_had", HAD.load(Relaxed));
    row.u64("sown_dn_strange", STRANGE.load(Relaxed));
}
