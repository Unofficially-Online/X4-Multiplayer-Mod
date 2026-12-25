//! Describe the stubs that can have a live return address during an unwind.
use x4::data::{mass_traffic, region};
use x4::patch::{self, UnwindOp};
use x4::{Address, Register};

use super::super::c_api;
use super::super::sites::forms_read;
use super::super::types::{JUMP_STRIDE, JUMPS, SITES, THUNK_SIZE, group, object};
use super::super::x4_needs::JUMP_SITES;

/// The pushes and stack reservations in the policy thunk, in instruction order.
const POLICY: [UnwindOp; 9] = [
    UnwindOp::push(1, Register::Rax),
    UnwindOp::push(2, Register::Rcx),
    UnwindOp::push(3, Register::Rdx),
    UnwindOp::push(5, Register::R8),
    UnwindOp::push(7, Register::R9),
    UnwindOp::push(9, Register::R10),
    UnwindOp::push(11, Register::R11),
    UnwindOp::alloc(12, 8),
    UnwindOp::alloc(19, 0x88),
];

/// Each of these three speed sites reserves the same space as the removed-zone path.
fn highway(rva: u32) -> bool {
    use x4::data::highway_flight_control_model::proposed::site;
    rva == site::INIT_SPEED_MULTIPLIER_SITE.rva
        || rva == site::STEP_WOBBLE_SEED_SITE.rva
        || rva == site::STEP_BUMP_SEED_SITE.rva
}

/// Traffic and scene jumps without calls have no entry. The early queue has no stack operations.
fn register_jump(base: Address, i: u32) -> bool {
    let jump = JUMP_SITES.at(i as usize);
    let rva = jump.rva;
    if rva == mass_traffic::proposed::site::RENDER_HOOK_SITE.rva
        || rva == mass_traffic::proposed::site::RENDER_START_TIME_SITE.rva
        || rva == mass_traffic::proposed::site::RENDER_END_TIME_SITE.rva
        || u32::from(jump.group) == group::VIEW_SCENES
    {
        return true;
    }
    let code = forms_read::jump_stub(i).unwrap_or(Address::NULL);
    if rva == mass_traffic::proposed::site::RENDER_EARLY_QUEUE_SITE.rva {
        return patch::add_unwind(base, c"traffic_rows early", code, JUMP_STRIDE, rva, &[]);
    }
    let stack = if highway(rva) || rva == region::proposed::site::GENERATE_ENTRY_ZONE_REMOVED_SITE.rva {
        0x30
    } else if rva == region::proposed::site::GENERATE_ENTRY_ZONE_SECTOR_SITE.rva {
        0x40
    } else {
        0x20
    };
    patch::add_unwind(base, c"region_camera jump", code, JUMP_STRIDE, rva, &[UnwindOp::alloc(4, stack)])
}

/// Register every policy entry first and stop on the first rejected registration.
pub fn unwind() -> i32 {
    let base = c_api::image_base();
    for i in 0..SITES as u32 {
        if c_api::site_object(i) != object::NONE {
            let code = forms_read::thunk(i).unwrap_or(Address::NULL);
            if !patch::add_unwind(base, c"region_camera thunk", code, THUNK_SIZE as u32, 0, &POLICY) {
                return 0;
            }
        }
    }
    i32::from((0..JUMPS).all(|i| register_jump(base, i)))
}
