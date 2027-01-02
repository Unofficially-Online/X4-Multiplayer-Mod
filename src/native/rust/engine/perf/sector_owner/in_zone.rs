//! A SHIP THAT X4 MAKES RIGHT IN A ZONE, with who is to fly it (row 575).
//! The drones that fetch what floats about come so at their owner's: X4's collecting action makes one in the zone its ship is in, at the
//! very place of that ship, gives it the ship's owner and puts somebody at its helm (READING, 0xbad9a0). The others had it from
//! the function that sends drones out of a bay (`launched`), and that is another ship:
//! - It lies in a small bay of its ship, and there it stays: a turn that finds a ship in a dock here which was told in a zone leaves it
//!   where it is (session/own_snap/zone_of.h, `docked`). MEASURED (r60on-dayC1-0595w18, the saves of both PCs at 13,195): six such
//!   drones were on their way, all in the zone at their owner's, all in the bays of their two ships on the other PC.
//! - So the bays are full some time, and X4 makes the next one all the same and puts it nowhere. MEASURED there, both logs:
//!   80340bcc6fc79faa, made in 13,323 and on the other PC in 13,336, where `sown_sd_nowhere` went from 0 to 1, its only rise. What lies in
//!   no sector is everybody's: a script of its pilot ran on that PC alone, took a shared number, and the game parted in 13,338.
//! - That function gives it a radar, and the action does not (READING). MEASURED (crates572-0595w18): only the PC that had the
//!   drones from a record had the events of their radars.
//! So every other PC makes it as its owner's X4 did: here.
//! X4's FUNCTION TAKES FOURTEEN ARGUMENTS, and the last is what the new ship is fitted with (READING: 0x862580 takes it from the stack and
//! hands it to the factory, which copies it if there is one; X4's own action gives none). It was called with seven, so X4 took whatever lay
//! on our stack for it. MEASURED (r60on-server4-0595wsp2-1, 19,438): the first such drone of that world ended X4 on both PCs that made it
//! from the record, one asked for 175,926,088,039,744 bytes, and its owner's went on. Plan C had made
//! hundreds: nothing lay there then (INFERENCE).
use core::ffi::CStr;
use core::ptr;

use x4::data::{component, pilot_role, thread_state, universe, zone};
use x4::{Address, image, mem, tls};

use super::attention;
use super::berths;
use super::crews::{self, PersonFn};
use super::pilot;
use super::share::TransformFn;
use super::told::Flight;
use super::wanted::x4s;

/// What X4 keeps of a macro of one kind: the macro.
type DataFn = extern "C" fn(Address) -> Address;
/// X4 makes an object in another one: the universe, where it goes, the other one, by which connection of that one and by which
/// of its own, its macro, where it is in the other one, six that it does not read, and what it is fitted with, or nothing. ALL of them
/// have to be given: see the head.
pub(super) type CreateFn = extern "C" fn(
    Address,
    Address,
    Address,
    Address,
    Address,
    Address,
    *const Pose,
    usize,
    usize,
    usize,
    usize,
    usize,
    usize,
    Address,
) -> Address;
/// An object gets the owner of another one: the object, the other one, also the one shown, whether both hear of it.
type OwnerFn = extern "C" fn(Address, Address, u8, u8);
/// Somebody comes to a post: the ship, the post, the person, as the action of X4 that makes such a drone says it.
type SeatFn = extern "C" fn(Address, Address, Address, u8, usize, u8) -> u8;
/// X4's Component::Kill, as in `leave`.
type KillFn = extern "C" fn(Address, u32, Address, f64);
/// The last one that held something has let it go: what counts them.
type LastFn = extern "C" fn(Address);

/// See `CreateFn`,
const CREATE: u32 = 0x86_2580;
/// `OwnerFn`,
const OWNER: u32 = 0x34_f040;
/// `SeatFn`
const SEAT: u32 = 0x44_d790;
/// and `DataFn`, of a zone.
const ZONE_DATA: u32 = 0x85_e170;
/// They with the SHA-256 of their first 16 bytes.
const CALLED: [(u32, &CStr); 4] = [
    (CREATE, c"442a19659fe9096de3a84e01a789d0005ab6710232eaa0a6a807ab732a813780"),
    (OWNER, c"aad3a8e5682f698d421347bbb5520a746ab5e6061383a839baf7d90e443b6e74"),
    (SEAT, c"a37bc314eac46e705d27cbdf932dafe32b3fc38289cc001d8dc72310aee19c71"),
    (ZONE_DATA, c"0d3b6ebcddbf4e7f253db52bef0537c042cc4bcc9183713a04e02b798b646730"),
];

/// By which connection a zone has ships, in what X4 keeps of its macro,
const HAS_SHIPS_BY: usize = 0x550;
/// and by which one a ship hangs in a zone, in what it keeps of that one's.
const HANGS_BY: usize = 0x7c8;
/// X4's reason as it takes somebody away whom it finds no post for.
const NO_POST: u32 = 0xd;
/// What counts who holds an object, in the object.
const COUNTED: usize = 0x38;
/// Somebody holds it, and nobody does any more.
const HELD: i32 = 2;
/// See `HELD`.
const GONE: i32 = 3;

/// A place, then the turned rows, as X4's vector loads want them.
#[repr(C, align(16))]
pub(super) struct Pose(pub(super) [f32; 16]);

/// X4's functions are those we know.
pub(super) fn prepared() -> bool {
    CALLED.iter().all(|&(rva, digest)| {
        image::mapped(rva) && mem::hash_ok_at(image::address(rva).as_c().cast_const(), 16, digest)
    })
}

/// The zone the live `object` is in, or itself when it is one.
pub(super) fn around(object: Address) -> Option<Address> {
    attention::chain(object).find(|&own| is_zone(own))
}

/// The live `object` is a zone.
pub(super) fn is_zone(object: Address) -> bool {
    object.component().and_then(|own| own.is_class(zone::CLASS_ZONE as i32)) == Some(true)
}

/// X4 makes a ship of the macro `thing` in `zone`, where the live ship `from` is, with its owner, and a person of the character
/// `sits` at its helm. None: it made none.
pub(super) fn make(thing: Address, zone: Address, from: Address, sits: Address) -> Option<Address> {
    let now = tls::block_load::<f64>(thread_state::GAME_TIME)?;
    let mut pose = Pose(Flight::MIDDLE);
    component::function::TRANSFORM_RELATIVE_TO.as_c_fn::<TransformFn>()(
        from,
        pose.0.as_mut_ptr(),
        now,
        zone,
        0,
    );
    let of_zone = zone.offset(component::MACRO).load_plain::<Address>();
    let has_by = x4s::<DataFn>(ZONE_DATA)(of_zone).offset(HAS_SHIPS_BY).load_plain::<Address>();
    let hangs_by = x4s::<DataFn>(berths::DEFAULTS)(thing).offset(HANGS_BY).load_plain::<Address>();
    let world = image::load_global(&universe::global::INSTANCE);
    let ship = made(|to| {
        unfitted(x4s::<CreateFn>(CREATE), [world, to, zone, has_by, hangs_by, thing], &pose);
    })?;
    x4s::<OwnerFn>(OWNER)(ship, from, 1, 1);
    let person = made(|to| {
        x4s::<PersonFn>(crews::PERSON)(sits, to, pilot::nobody().value(), Address::NULL, Address::NULL);
    });
    if let Some(person) = person {
        x4s::<OwnerFn>(OWNER)(person, from, 1, 1);
        let post = image::load_global(&pilot_role::global::INSTANCE);
        if post.is_null() || x4s::<SeatFn>(SEAT)(ship, post, person, 1, 0, 1) == 0 {
            component::function::KILL.as_c_fn::<KillFn>()(person, NO_POST, Address::NULL, now);
        }
        let_go(person);
    }
    let_go(ship);
    Some(ship)
}

/// X4's `create` with its first six arguments and the place, and nothing that the new one is fitted with.
pub(super) fn unfitted(
    create: CreateFn,
    [world, to, parent, has_by, hangs_by, thing]: [Address; 6],
    pose: &Pose,
) {
    create(world, to, parent, has_by, hangs_by, thing, &raw const *pose, 0, 0, 0, 0, 0, 0, Address::NULL);
}

/// What `make` puts where it is told to, which we hold then. None: nothing.
fn made(make: impl FnOnce(Address)) -> Option<Address> {
    let mut own = Address::NULL;
    let to = Address::new(ptr::from_mut(&mut own).expose_provenance());
    make(to);
    Some(to.load_plain::<Address>()).filter(|own| !own.is_null())
}

/// We hold the `object` no longer, as X4 gives one back.
pub(super) fn let_go(object: Address) {
    let is_last = object.offset(component::REFERENCE_COUNT).decrement_i32() == 0;
    if is_last && object.offset(component::REFERENCE_STATE).compare_exchange_i32(HELD, GONE) == HELD {
        let counted = object.offset(COUNTED);
        let last = counted.load_plain::<Address>().load_plain::<Address>().as_c_fn::<LastFn>();
        last.into_iter().for_each(|last| last(counted));
    }
}
