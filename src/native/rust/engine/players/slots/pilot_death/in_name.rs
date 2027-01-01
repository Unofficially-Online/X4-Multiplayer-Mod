//! In whose name a mission script hears an event, for an event that is kept and heard later.
//! X4's mission scripts know one player. An event of slot k's player is handed to them in slot k's name: inside k's scope,
//! with `event.object` turned from X4's player into k's (`shared_listeners::aim`), and what it starts is k's
//! (`place_latch`). With sectors shared out the owner of a sector keeps such an event and every PC hears it at the next
//! carry (`sector_owner::events`), long after all of that is closed: the script would hear that X4's player was attacked.
//! So the name goes with the event. All of it is a few numbers, the same on every PC.
use x4::data::md_cue;
use x4::{Address, guard};

use super::c_api;
use super::shared_listeners::{self, Mapping};
use super::types::PLAYER_SLOTS;
use crate::players::missions::mission_owners::name as missions;

/// Bits for a slot.
const SLOT: u32 = 0xf;
/// Where the slot stands whose event was passed on.
const PASSED: u32 = 4;
/// Where the slot stands whose place event it was.
const PLACE: u32 = 8;
/// Where the slot stands whose company was the player's.
const COMPANY: u32 = 12;
/// `event.object` was turned into the slot's player.
const AIMED: u32 = 1 << 16;
/// It was a place event of X4's own player.
const FIRST: u32 = 1 << 17;
/// X4's own player picked something up.
const PICK_UP: u32 = 1 << 18;

/// In whose name a script hears an event.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Name(u32);

/// What came of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Heard {
    /// The event has nobody's name.
    Plainly,
    /// It was heard in the name of a player.
    InName,
    /// The player's scope did not open; it was heard without.
    Unscoped,
}

impl Name {
    /// Bits a name takes.
    pub(crate) const BITS: u32 = 19;

    /// The name in which the script at `cue` is being handed an event now.
    pub(crate) fn now(cue: Address) -> Self {
        let flag = |is: bool, bit: u32| if is { bit } else { 0 };
        let is_aimed = !cue.is_null() && c_api::aim_event() == cue.offset(md_cue::proposed::EVENT);
        Self(
            (c_api::scope_slot() & SLOT)
                | (c_api::forward_slot() & SLOT) << PASSED
                | (missions::place_of(cue) & SLOT) << PLACE
                | (missions::company() & SLOT) << COMPANY
                | flag(is_aimed, AIMED)
                | flag(c_api::place_open() != 0, FIRST)
                | flag(missions::is_pick_up(), PICK_UP),
        )
    }

    /// The number it goes by.
    pub(crate) fn bits(self) -> u32 {
        self.0
    }

    /// The name with this number.
    pub(crate) const fn of(bits: u32) -> Self {
        Self(bits)
    }

    /// The slot of the player it is the name of.
    pub(crate) fn player(self) -> u32 {
        self.slot(0).max(1)
    }

    /// The slot that stands at `at`; 0: none.
    fn slot(self, at: u32) -> u32 {
        Some(self.0 >> at & SLOT).filter(|k| (2..=PLAYER_SLOTS).contains(k)).unwrap_or(0)
    }

    /// `hear` hands the script at `cue` an event in this name.
    pub(crate) fn call(self, cue: Address, hear: impl FnOnce()) -> Heard {
        if self == Self::default() {
            hear();
            return Heard::Plainly;
        }
        let k = self.slot(0);
        let entered = k != 0 && c_api::scope_slot() == 0 && c_api::scope_enter(k) != 0;
        if c_api::scope_slot() != k {
            hear();
            return Heard::Unscoped;
        }
        let company = self.slot(COMPANY);
        let opened = company != 0 && missions::enter_company(company);
        guard::finally(
            || self.hand(cue, hear),
            || {
                if opened {
                    missions::leave_company(company);
                }
                if entered {
                    c_api::scope_leave(k);
                }
            },
        );
        Heard::InName
    }

    /// What stood around the call when the event was passed on (`forward_calls`), but the scope.
    fn hand(self, cue: Address, hear: impl FnOnce()) {
        let (passed, place) = (self.slot(PASSED), self.slot(PLACE));
        let is_first = self.0 & FIRST != 0;
        let before = if place != 0 { c_api::cue_state(cue) } else { 0 };
        let saved = Mapping::save();
        let outer = c_api::forward_slot();
        if is_first {
            c_api::place_open_add();
        }
        if place != 0 {
            c_api::place_call(place, cue);
        }
        c_api::forward_slot_set(passed);
        let picked_up = missions::set_pick_up(self.0 & PICK_UP != 0);
        if self.0 & AIMED != 0 {
            shared_listeners::aim(passed, cue, c_api::first_player(), c_api::slot_player(passed));
        }
        guard::finally(hear, || {
            missions::set_pick_up(picked_up);
            saved.restore();
            c_api::forward_slot_set(outer);
            if place != 0 {
                c_api::place_call(0, Address::NULL);
            }
            if is_first {
                c_api::place_open_sub();
            }
        });
        if place != 0 {
            c_api::place_fired(place, cue, before);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every slot has its place, and a name goes there and back in the bits it says.
    #[test]
    fn a_name_goes_there_and_back() {
        let own = Name(2 | 3 << PASSED | 4 << PLACE | 8 << COMPANY | AIMED | FIRST | PICK_UP);
        assert_eq!([0, PASSED, PLACE, COMPANY].map(|at| own.slot(at)), [2, 3, 4, 8]);
        assert_eq!(Name::of(own.bits()), own);
        assert_eq!(own.bits() >> Name::BITS, 0);
    }

    /// X4's own player and a slot nobody has are no name: such an event is heard as X4 hands it over.
    #[test]
    fn the_first_player_needs_no_scope() {
        assert_eq!([0, 1, PLAYER_SLOTS + 1].map(|k| Name(k).slot(0)), [0; 3]);
    }
}
