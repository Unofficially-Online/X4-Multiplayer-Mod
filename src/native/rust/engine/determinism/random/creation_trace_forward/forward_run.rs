//! Pass the original ten arguments and the caller to the spawn scope.
use x4::Address;
use x4::c::c_uint;

use super::types::{
    GenerateFn, StationGenerateFn, StationLoadoutFn, THUNK_FIRST, THUNK_GOD_PROD, THUNK_GOD_STATION,
    THUNK_STATION, THUNK_STATION_LOADOUT,
};
use super::{c_api, scoped_run};

/// ShipGenerator::Generate (thunk slot 3072): also the ship-loadout key's hook (scoped_run::generate).
#[allow(clippy::too_many_arguments)]
pub extern "C" fn generate(
    a: usize,
    b: usize,
    c: usize,
    d: usize,
    e: u8,
    f: usize,
    g: usize,
    h: c_uint,
    i: u8,
    j: u8,
    ret: Address,
) -> usize {
    let original: GenerateFn = c_api::thunk_slot(THUNK_FIRST).as_c_fn().expect("ship generator slot");
    scoped_run::generate(original, ret.value(), a, b, c, d, e, f, g, h, i, j)
}

/// StationGenerator::Generate (thunk slot 3136): keys the thread RNG from arg 8 (`h`).
#[allow(clippy::too_many_arguments)]
pub extern "C" fn station_generate(
    a: usize,
    b: usize,
    c: usize,
    d: usize,
    e: usize,
    f: usize,
    g: usize,
    h: usize,
    i: usize,
    j: c_uint,
    ret: Address,
) -> usize {
    let original: StationGenerateFn =
        c_api::thunk_slot(THUNK_STATION).as_c_fn().expect("station generator slot");
    scoped_run::station_generate(original, ret.value(), a, b, c, d, e, f, g, h, i, j)
}

/// StationGenerator::ApplyLoadout (thunk slot 3200): keys the thread RNG from arg 5 (`e`).
pub extern "C" fn station_loadout(
    a: usize,
    b: usize,
    c: usize,
    d: usize,
    e: usize,
    ret: Address,
) -> usize {
    let original: StationLoadoutFn =
        c_api::thunk_slot(THUNK_STATION_LOADOUT).as_c_fn().expect("station loadout slot");
    scoped_run::station_loadout(original, ret.value(), a, b, c, d, e)
}

/// GodProductionEntry::Spawn (thunk slot 3264): keys the thread RNG from `*(this + 0x170) + 8`.
pub extern "C" fn god_prod_spawn(
    a: usize,
    b: usize,
    c: usize,
    d: usize,
    e: usize,
    ret: Address,
) -> usize {
    let original: StationLoadoutFn =
        c_api::thunk_slot(THUNK_GOD_PROD).as_c_fn().expect("god prod spawn slot");
    scoped_run::god_spawn(original, ret.value(), a, b, c, d, e)
}

/// GodStationEntry::Spawn (thunk slot 3392): keys the thread RNG from `*(this + 0x170) + 8`.
pub extern "C" fn god_station_spawn(
    a: usize,
    b: usize,
    c: usize,
    d: usize,
    e: usize,
    ret: Address,
) -> usize {
    let original: StationLoadoutFn =
        c_api::thunk_slot(THUNK_GOD_STATION).as_c_fn().expect("god station spawn slot");
    scoped_run::god_spawn(original, ret.value(), a, b, c, d, e)
}
