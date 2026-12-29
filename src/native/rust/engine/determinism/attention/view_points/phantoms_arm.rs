//! Phantom players (measurement, off by default): up to 16 more view points standing in for players who are not
//! connected. Each rides one object of its route of saved IDs and moves to the next stop every `hop` ticks, player k
//! `k * stagger` ticks ahead; a stop whose object is gone falls to the next one. The same on every PC.
use x4::Component;

use super::c_api;
use super::chains_refresh::{chain_refresh, zone_find};
use super::neighbours::neighbours_refresh;
use super::state::STATE;
use super::types::*;

/// The live object of a saved ID through X4's component registry; the runtime ID is found once and kept.
pub extern "C" fn lookup_saved(saved: u64, runtime: &mut u64) -> Option<Component> {
    if *runtime == 0 {
        *runtime = c_api::runtime_of_saved(saved);
    }
    x4::registry::find(*runtime)
}

/// gate.view_phantoms(hop, stagger): before the first step, on the frame thread, after arming in 'players' mode.
pub fn phantoms_arm(hop: f64, stagger: f64) -> bool {
    let whole = |value: f64, low: f64| {
        value.is_finite() && value >= low && value <= 1_000_000.0 && x4::math::floor(value) == value
    };
    if !STATE.installed.is_set()
        || STATE.mode.get() != Mode::PLAYERS
        || x4::gate::tick() != 0
        || !x4::gate::on_frame_thread()
        || !whole(hop, 1.0)
        || !whole(stagger, 0.0)
    {
        return false;
    }
    STATE.phantoms.routes.fill(Route::EMPTY);
    STATE.phantom_ships.ships.fill(None);
    STATE.phantoms.players.set(0);
    STATE.phantom_ships.count.set(0);
    STATE.phantoms.moves.set(0);
    STATE.phantoms.gone.set(0);
    STATE.phantoms.hop_ticks.set(x4::float::to_u32_c(hop));
    STATE.phantoms.stagger_ticks.set(x4::float::to_u32_c(stagger));
    true
}

/// gate.view_phantom_route("id,id,.."): one phantom player's route of saved IDs (once per player, after the arm).
pub fn route_arm(saved: &[u64]) -> bool {
    let players = STATE.phantoms.players.get() as usize;
    if STATE.phantoms.hop_ticks.get() == 0
        || x4::gate::tick() != 0
        || !x4::gate::on_frame_thread()
        || saved.is_empty()
        || saved.len() > ROUTE_STOPS_MAX
        || players >= PHANTOMS_MAX
    {
        return false;
    }
    if saved.contains(&0) {
        return false;
    }
    let mut route = Route::EMPTY;
    route.saved[..saved.len()].copy_from_slice(saved);
    route.stops = saved.len() as u32;
    STATE.phantoms.routes.set_at(players, route);
    STATE.phantoms.players.bump();
    true
}

/// The ships the phantom players were on before a latch that changed them.
struct Former {
    /// The ships.
    ships: [Option<Component>; PHANTOMS_MAX],
    /// Their runtime IDs then.
    ids: [u64; PHANTOMS_MAX],
    /// Entries.
    count: usize,
}

/// The object phantom player `player` rides this tick: its route's stop for the tick, else the next stops.
fn ship_find(player: usize, tick: u64) -> Option<Component> {
    let mut route = STATE.phantoms.routes.at(player);
    let stops = u64::from(route.stops);
    let ahead = player as u64 * u64::from(STATE.phantoms.stagger_ticks.get());
    let stop = ((tick.wrapping_add(ahead) / u64::from(STATE.phantoms.hop_ticks.get())) % stops) as usize;
    let lookup = STATE.phantoms.lookup.get().expect("phantom lookup");
    let mut object = None;
    for tries in 0..route.stops as usize {
        if object.is_some() {
            break;
        }
        let at = (stop + tries) % route.stops as usize;
        let mut runtime = route.runtime[at];
        object = lookup(route.saved[at], &mut runtime);
        // The runtime ID found is kept with the route, as C's lookup writes it there.
        route.runtime[at] = runtime;
        STATE.phantoms.routes.set_at(player, route);
    }
    object
}

/// The phantom players' ships of this tick; the former set when it is another set or zone than at the last latch.
fn ships_latch(tick: u64) -> Option<Former> {
    let mut ships = [None; PHANTOMS_MAX];
    let mut ids = [0u64; PHANTOMS_MAX];
    let mut zones = [None; PHANTOMS_MAX];
    let mut count = 0;
    for player in 0..STATE.phantoms.players.get() as usize {
        let object = ship_find(player, tick);
        let Some(id) = object.and_then(Component::runtime_id) else {
            STATE.phantoms.gone.bump();
            continue;
        };
        ships[count] = object;
        ids[count] = id;
        zones[count] = zone_find(object);
        count += 1;
    }
    let mut changed = count != STATE.phantom_ships.count.get() as usize;
    for index in 0..count {
        if changed {
            break;
        }
        changed = ships[index] != STATE.phantom_ships.ships.at(index)
            || zones[index] != STATE.phantoms.zones.at(index);
    }
    let former = changed.then(|| {
        STATE.phantoms.moves.bump();
        Former {
            ships: STATE.phantom_ships.ships.load(),
            ids: STATE.phantom_ships.ids.load(),
            count: STATE.phantom_ships.count.get() as usize,
        }
    });
    for index in 0..count {
        STATE.phantom_ships.ships.set_at(index, ships[index]);
        STATE.phantom_ships.ids.set_at(index, ids[index]);
        STATE.phantoms.zones.set_at(index, zones[index]);
    }
    STATE.phantom_ships.count.set(count as u32);
    former
}

/// Latches the phantom players' ships, then recomputes the chains of the ships they left and are on now.
pub fn phantoms_latch(tick: u64, refresh: bool) {
    let Some(former) = ships_latch(tick) else { return };
    if !refresh || STATE.mode.get() != Mode::PLAYERS {
        return;
    }
    for index in 0..former.count {
        let ship = former.ships[index];
        if ship.and_then(Component::runtime_id) == Some(former.ids[index]) {
            chain_refresh(ship);
        }
    }
    for index in 0..STATE.phantom_ships.count.get() as usize {
        chain_refresh(STATE.phantom_ships.ships.at(index));
    }
    let count = STATE.phantom_ships.count.get() as usize;
    neighbours_refresh(&STATE.phantoms.zones.load()[..count]);
}
