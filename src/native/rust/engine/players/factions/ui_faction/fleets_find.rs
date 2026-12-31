//! X4's map of the fleets, read only: whose fleet a lost ship waits in to be built again (a fleet unit, by the number
//! the menus name it with; the numbers are alike on every PC).
use x4::Address;
use x4::data::x4_tree_node;

use super::c_api;
use super::rules_count::successor;
use super::rules_find::pointer_at;
use super::types::TREE_MAX;
use super::x4_needs::{FLEET_COMPANY, FLEET_UNITS, FLEETS};

/// The company whose fleet lists the fleet unit `number`; None: no fleet does, or the map cannot be read
/// (uifac_unit_company).
pub fn unit_company(number: u64) -> Option<Address> {
    let head = pointer_at(x4::image::address_in(c_api::image_base(), FLEETS))?;
    if number == 0 || head.is_null() {
        return None;
    }
    // the head keeps the least node where a node keeps its key
    let mut node = pointer_at(head.offset(x4_tree_node::KEY))?;
    let mut steps = 0u32;
    while !node.is_null() && node != head && steps <= TREE_MAX {
        let mut unit = pointer_at(node.offset(FLEET_UNITS[0]))?;
        let end = pointer_at(node.offset(FLEET_UNITS[1]))?;
        while unit != end && steps <= TREE_MAX {
            if unit.read::<u64>()? == number {
                return pointer_at(node.offset(FLEET_COMPANY));
            }
            unit = unit.offset(size_of::<u64>());
            steps += 1;
        }
        node = successor(node)?;
        steps += 1;
    }
    None
}
