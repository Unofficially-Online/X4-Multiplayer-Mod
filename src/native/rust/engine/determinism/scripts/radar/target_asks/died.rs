//! A large ship dies: whether X4 has marked it as a wreck (frame thread, in a step).
use x4::Address;
use x4::data::component;

use super::told;

/// `Component`'s table: its class, a wreck's too.
const CLASS: usize = 570;
/// The scripts' classes `ship_l` and `ship_xl`.
const LARGE: [u32; 2] = [0x5d, 0x5e];

/// The object's number; None: no object there any more.
fn number(object: Address) -> Option<u64> {
    object.offset(component::RUNTIME_ID.offset).read::<u64>()
}

/// Before X4 lets `ship` die: its number; None: it is no large one, or no step runs.
pub(crate) fn before(ship: Address) -> Option<u64> {
    if ship.is_null() || !super::in_step() {
        return None;
    }
    let slot = ship.load_plain::<Address>().offset(CLASS * size_of::<usize>()).load_plain::<Address>();
    let class = slot.as_c_fn::<extern "C" fn(Address) -> u32>()?;
    LARGE.contains(&class(ship)).then(|| number(ship))?
}

/// Behind it: the row, when the ship is still there.
pub(crate) fn after(ship: Address, asked: Option<u64>, reason: u32) {
    if asked.is_some() && number(ship) == asked {
        told::died(ship, reason);
    }
}
