//! Which player's PC decides a change, by what every PC knows alike. The script names a player when a player's own cue
//! runs, or a deed of a player is told of; a ship says who flies it; a place says who was near enough to see it.
use x4::data::component;
use x4::{Address, Cell, gate, registry};

use super::book::PLAYERS;
use super::items::THE_HOST;
use crate::determinism::attention::view_points::{player_ship_addr, sector_find};
use crate::determinism::physics::hit_native::access_read;
use crate::determinism::scripts::md::script_rng::open_cue;
use crate::players::missions::mission_owners::{acting_slot, event_place};
use crate::players::slots::own_ship;
use crate::presentation::ui::menus::ui_trade::c_api::owner;

/// What is known of a change: a player each, 0 for nobody.
#[derive(Clone, Copy, Default)]
struct Known {
    /// Whose script or click runs.
    acting: u32,
    /// Who flies the ship that is paid, or has left it last.
    flying: u32,
    /// The place belongs to a player's company and nobody flies it: a trader, a station.
    own: bool,
    /// Who is in the place's sector.
    near: u32,
}

/// The first of them that is in the game (`there`, bit k - 1). What a company's own ships and stations earn is the
/// host's to say: those ships and stations are the host's at a resync, too.
fn choose(known: Known, there: u8) -> u8 {
    let near = if known.own { 0 } else { known.near };
    [known.acting, known.flying, near]
        .into_iter()
        .find(|&player| is_there(player, there))
        .map_or(THE_HOST, |player| player as u8)
}

/// Whether player `player` is in the game.
fn is_there(player: u32, there: u8) -> bool {
    (1..=PLAYERS as u32).contains(&player) && there >> (player - 1) & 1 == 1
}

/// The first player in the sector of `place`, 0 for nobody.
fn near(place: Address, there: u8) -> u32 {
    let sector = sector_find(place.component());
    if sector.is_none() {
        return 0;
    }
    (1..=PLAYERS as u32)
        .filter(|&player| is_there(player, there))
        .find(|&player| player_ship_addr(player).is_some_and(|ship| sector_find(ship.component()) == sector))
        .unwrap_or(0)
}

/// Whose PC decides what happens at `place` (null: X4 does not say where). `company`: the company concerned.
pub(super) fn decide(place: Address, company: Address, there: u8) -> u8 {
    let place = if place.is_null() { script_place() } else { place };
    // the scripts' players are the frame thread's; a trade may be paid on another one
    let acting = if gate::on_frame_thread() { acting_slot() } else { 0 };
    let mut known = Known { acting, ..Known::default() };
    if !is_there(known.acting, there) && !place.is_null() {
        known.flying = match access_read::slot_of(place) {
            0 => own_ship::whose(place.offset(component::RUNTIME_ID.offset).read::<u64>().unwrap_or(0)),
            slot => slot,
        };
        known.own = owner(place) == company;
        known.near = near(place, there);
    }
    choose(known, there)
}

/// The cue whose actions run on the frame thread, and the step they began in.
fn running() -> Option<(Address, u64)> {
    open_cue().filter(|_| gate::on_frame_thread())
}

/// The cue whose actions ran last when money changed hands, the step it began in, and the ID of what it was paid at: the
/// cue may take that object away right after.
static LAST: Cell<(Address, u64, u64)> = Cell::new((Address::NULL, 0, 0));

/// Money changed hands at `place`: what else the same cue changes is about the same place.
pub(super) fn note_place(place: Address) {
    if let Some((cue, step)) = running().filter(|_| !place.is_null()) {
        LAST.set((cue, step, place.offset(component::RUNTIME_ID.offset).read::<u64>().unwrap_or(0)));
    }
}

/// Where the cue that runs makes its changes: where it just paid, else what its event is about; null outside a cue, or when
/// neither is in the world.
fn script_place() -> Address {
    let Some((cue, step)) = running() else {
        return Address::NULL;
    };
    let (paid, at, place) = LAST.get();
    let paid = Some(place).filter(|&place| (paid, at) == (cue, step) && place != 0).and_then(registry::find);
    paid.or_else(|| event_place(cue).and_then(registry::find)).map_or(Address::NULL, Address::of)
}

#[cfg(test)]
mod tests {
    use super::{Known, choose};

    /// The script's player first, then the pilot, then who is near; never one who is not in the game.
    #[test]
    fn the_nearest_reason_wins() {
        let known = Known { acting: 3, flying: 2, own: false, near: 4 };
        assert_eq!(choose(known, 0b1111), 3);
        assert_eq!(choose(known, 0b1011), 2);
        assert_eq!(choose(known, 0b1001), 4);
        assert_eq!(choose(known, 0b0001), 1);
        assert_eq!(choose(Known::default(), 0b1111), 1);
        assert_eq!(choose(Known { near: 9, ..Known::default() }, 0xff), 1);
    }

    /// A company's own trader beside player 2 earns by the host's world, the ship player 2 flies by player 2's.
    #[test]
    fn own_ships_are_the_hosts() {
        let trader = Known { acting: 0, flying: 0, own: true, near: 2 };
        assert_eq!(choose(trader, 0b11), 1);
        assert_eq!(choose(Known { flying: 2, ..trader }, 0b11), 2);
    }
}
