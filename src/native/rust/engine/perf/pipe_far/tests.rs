//! The quiet question and the formation memo against made-up ships: what is asked is what the fast path writes.
extern crate std;

use core::ffi::c_void;
use std::boxed::Box;

use x4::Address;
use x4::data::{component, navigation_agent, universe_id, universe_id_map, universe_id_map_bucket};

use super::memo::{self, Kind, Place, kind};
use super::parse;
use super::quiet::asked;
use crate::determinism::navigation::agent::FIXTURE_SLOTS;
use crate::determinism::navigation::path_parallel::fast_cheap::{
    AGENT_FORMATION_PARENT, AGENT_PENDING_EVENTS, ContextCache, FastCheapCtx, FastCheapOutcome,
    try_fast_cheap_linear,
};

/// The flight model's table the made-up ship carries.
const LINEAR: usize = 0x142c_4f61;
/// The pass's time.
const TIME: f64 = 100.0;

/// A ship alone, its model, its context and the ID map that finds it.
pub(crate) struct Ship {
    agent: [u64; 0xf90 / 8],
    model: [usize; 2],
    map: [u64; 0x160 / 8],
    block: [u64; 4 * 0x20 / 8],
    context: [u64; 0x80 / 8],
}

impl Ship {
    /// Slot 5 of the map, generation 0x12.
    const CONTEXT: u64 = (0x12 << universe_id::proposed::GENERATION_SHIFT) | 5;

    /// The read bank holds a position, the bank written another.
    pub(crate) fn new() -> Box<Self> {
        let mut ship = Box::new(Self {
            agent: [0; 0xf90 / 8],
            model: [LINEAR, 0],
            map: [0; 0x160 / 8],
            block: [0; 4 * 0x20 / 8],
            context: [0; 0x80 / 8],
        });
        let context = Address::new(ship.context.as_mut_ptr() as usize);
        context.offset(component::REFERENCE_COUNT).store_plain::<i32>(9);
        context.offset(component::REFERENCE_STATE).store_plain::<u32>(2);
        let bucket = Address::new(ship.block.as_mut_ptr() as usize).offset(0x20); // slot 5: bucket 1, entry 1
        bucket.offset(8).store_plain::<usize>(context.value());
        bucket.offset(universe_id_map_bucket::proposed::GENERATIONS + 2).store_plain::<u16>(0x12);
        let shift =
            universe_id_map_bucket::proposed::FLAGS_FIRST_BIT + universe_id_map_bucket::proposed::FLAG_BITS;
        bucket.offset(universe_id_map_bucket::proposed::FLAGS).store_plain::<u32>(5 << shift);
        let block = ship.block.as_ptr() as usize;
        Address::new(ship.map.as_mut_ptr() as usize)
            .offset(universe_id_map::proposed::BLOCKS)
            .store_plain::<usize>(block);
        let model = ship.model.as_ptr() as usize;
        ship.at(navigation_agent::FLIGHT_MODEL).store_plain::<usize>(model);
        ship.at(0xef8).store_plain::<u64>(Self::CONTEXT);
        for offset in (0..0x1a0).step_by(8) {
            ship.at(navigation_agent::STATE_BANKS + offset).store_plain::<u64>(offset as u64 * 3 + 1);
        }
        ship.at(navigation_agent::STATE_BANKS + 0xb8).store_plain::<u64>(0);
        ship
    }

    /// A field of the Agent.
    pub(crate) fn at(&self, offset: usize) -> Address {
        Address::new(self.agent.as_ptr() as usize).offset(offset)
    }

    /// The pass that reads bank `read`.
    pub(crate) fn pass(&self, read: u32) -> FastCheapCtx {
        let map = Address::new(self.map.as_ptr() as usize);
        FastCheapCtx::from_parts(read, 1 - read, map, LINEAR, [0; FIXTURE_SLOTS], 0)
    }

    /// The question.
    fn asked(&self, pass: &FastCheapCtx) -> Result<(), usize> {
        asked(pass, &mut ContextCache::new(), TIME, false, self.at(0).value(), None)
    }

    /// The fast path's update.
    pub(crate) fn update(&self, pass: &FastCheapCtx) -> FastCheapOutcome {
        try_fast_cheap_linear(pass, &mut ContextCache::new(), TIME, || false, self.at(0).value())
    }
}

/// Only the switch's three values.
#[test]
fn the_switch_is_a_digit() {
    let one = |text| parse(text, 1);
    assert_eq!((one(b""), one(b"0"), one(b"1"), one(b"2"), one(b"3"), one(b"22")), (0, 0, 1, 2, 0, 0));
    assert_eq!((one(b"0/2"), parse(b"0/2", 2), parse(b"0/2", 3), parse(b"2", 2)), (0, 2, 2, 2));
}

/// The step after a full update the ship is not quiet; once copied it is, and then an update changes no byte.
#[test]
fn a_ship_is_quiet_once_both_banks_are_equal() {
    let ship = Ship::new();
    assert!(ship.asked(&ship.pass(0)).is_err());
    assert_eq!(ship.update(&ship.pass(0)), FastCheapOutcome::HitSolo);
    for read in [1, 0, 1] {
        // the bank read differs from the one written only until the copy has gone both ways
        if ship.asked(&ship.pass(read)).is_err() {
            assert_eq!(ship.update(&ship.pass(read)), FastCheapOutcome::HitSolo);
        }
        let before = ship.agent;
        assert_eq!(ship.asked(&ship.pass(read)), Ok(()));
        assert_eq!(ship.update(&ship.pass(read)), FastCheapOutcome::HitSolo);
        assert!(ship.at(0).load_plain::<[u64; 0xf90 / 8]>() == before);
    }
}

/// Every byte the update may write is asked about: after any one of them changed the ship is not quiet, or the
/// update leaves it as it is.
#[test]
fn no_changed_byte_goes_unseen() {
    let ship = Ship::new();
    for read in [0, 1, 0, 1] {
        assert_eq!(ship.update(&ship.pass(read)), FastCheapOutcome::HitSolo);
    }
    let pass = ship.pass(0);
    assert_eq!(ship.asked(&pass), Ok(()));
    let settled = ship.at(0).load_plain::<[u8; 0xf90]>();
    let banks = navigation_agent::STATE_BANKS..navigation_agent::STATE_BANKS + 0x340;
    let places = navigation_agent::FORMATION_BANKS..navigation_agent::FORMATION_BANKS + 0xc0;
    let events = AGENT_PENDING_EVENTS..AGENT_PENDING_EVENTS + 2;
    for offset in banks.chain(places).chain(events).chain(0xf34..0xf38) {
        ship.at(offset).store_plain::<u8>(settled[offset] ^ 1);
        if ship.asked(&pass).is_ok() {
            let before = ship.at(0).load_plain::<[u8; 0xf90]>();
            assert_eq!(ship.update(&pass), FastCheapOutcome::HitSolo, "byte {offset:#x}");
            assert!(ship.at(0).load_plain::<[u8; 0xf90]>() == before, "byte {offset:#x} was missed");
        }
        ship.at(0).store_plain::<[u8; 0xf90]>(settled);
    }
}

/// A shape's type: 5 by distance (Single file), 2 with the time (Randomized).
extern "C" fn single_file(_: *mut c_void) -> i32 {
    5
}

/// As above.
extern "C" fn randomized(_: *mut c_void) -> i32 {
    2
}

/// A formation ship's place is known after one update, until an input or the bank changes; a moving shape never.
#[test]
fn a_place_is_known_until_an_input_changes() {
    let ship = Ship::new();
    let leader_ship = [0u64, 0x77];
    let leader = Ship::new();
    leader.at(navigation_agent::COMPONENT).store_plain::<usize>(leader_ship.as_ptr() as usize);
    let members = [leader.at(0).value(), ship.at(0).value(), 0];
    let mut table = [0usize, single_file as usize];
    let mut shape = [0u64; 0x68 / 8];
    shape[0] = table.as_ptr() as u64;
    shape[1] = 5;
    let mut formation = [0u64; 0x80 / 8];
    formation[9] = members.as_ptr() as u64;
    formation[10] = members.as_ptr() as u64 + 16;
    formation[12] = shape.as_ptr() as u64;
    let formation_at = Address::new(formation.as_mut_ptr() as usize);
    let shape_at = Address::new(shape.as_mut_ptr() as usize);
    ship.at(navigation_agent::FORMATION).store_plain::<usize>(formation_at.value());
    ship.at(0xf28).store_plain::<u64>(1);
    let bank = ship.at(navigation_agent::FORMATION_BANKS);
    bank.offset(0x10).store_plain::<u64>(0x1234);

    assert_eq!(memo::place(ship.at(0), bank), Place::Forgotten);
    memo::remember(ship.at(0), bank);
    assert_eq!(memo::place(ship.at(0), bank), Place::Known);
    // the same word kept elsewhere, and none
    let word = memo::word(ship.at(0), bank).unwrap_or(0);
    assert_eq!(memo::against(ship.at(0), bank, word), Place::Known);
    assert_eq!(memo::against(ship.at(0), bank, word ^ 1), Place::Changed);
    assert_eq!(memo::against(ship.at(0), bank, 0), Place::Forgotten);
    // every input and every byte of the bank
    for (at, bytes) in [
        (ship.at(0xf28), 8),
        (ship.at(AGENT_FORMATION_PARENT), 0),
        (formation_at.offset(0x50), 1),
        (shape_at.offset(8), 8),
        (shape_at.offset(0x10), 2),
        (shape_at.offset(0x18), 4),
        (bank, 0x5d),
    ] {
        for i in 0..bytes {
            let byte = at.offset(i);
            let was = byte.load_plain::<u8>();
            byte.store_plain::<u8>(was ^ 8);
            assert_eq!(memo::place(ship.at(0), bank), Place::Changed, "{:#x}", i);
            byte.store_plain::<u8>(was);
        }
    }
    Address::new(leader_ship.as_ptr() as usize).offset(8).store_plain::<u64>(0x78);
    assert_eq!(memo::place(ship.at(0), bank), Place::Changed);
    Address::new(leader_ship.as_ptr() as usize).offset(8).store_plain::<u64>(0x77);
    assert_eq!(memo::place(ship.at(0), bank), Place::Known);
    Address::new(table.as_mut_ptr() as usize).offset(8).store_plain::<usize>(randomized as usize);
    assert_eq!(memo::place(ship.at(0), bank), Place::Moving);
    assert_eq!(ship.at(AGENT_PENDING_EVENTS).load_plain::<u16>(), 0);
}

/// X4's 28 shape types.
#[test]
fn the_shapes_that_use_the_time_are_never_known() {
    assert_eq!(
        (kind(0), kind(2), kind(3), kind(28)),
        (Kind::Moving, Kind::Moving, Kind::Moving, Kind::Moving)
    );
    assert_eq!((kind(1), kind(4), kind(6), kind(9)), (Kind::Still, Kind::Distance, Kind::Round, Kind::Round));
    assert!((10..=27).all(|shape| kind(shape) == Kind::Distance));
}
