//! The bodies' part of the stock status row (pilot_stock appends it; tools parse its keys).
use x4::{AtomicI64, Ordering, Row};

use super::c_api;
use super::state::STATE;

/// A counter's value as the row reads it.
fn n(counter: &AtomicI64) -> i64 {
    counter.load(Ordering::Relaxed)
}

/// The fields bodies= to drive= (pfbody_status_bodies).
fn bodies(row: &mut Row) {
    row.ctext("bodies", STATE.stage.get());
    row.ctext("bodies_why", STATE.why.get());
    row.hex("bodies_mask", STATE.mask.get());
    row.key("connects").append_i64(n(&STATE.connects)).append_text("/").append_i64(n(&STATE.disconnects));
    row.i64("body_checks", n(&STATE.checks));
    row.key("parks").append_i64(n(&STATE.parks)).append_text("/").append_i64(n(&STATE.unparks));
    row.i64("returns", n(&STATE.returns));
    row.key("kill").append_int(STATE.kill_installed.raw()).append_text("/").append_i64(n(&STATE.kill_off));
    row.append_text("/").append_i64(n(&STATE.kill_spared)).append_text("/").append_i64(n(&STATE.kill_late));
    row.i64("roomless", n(&STATE.roomless));
    row.i64("held", n(&STATE.held));
    row.key("placed").append_i64(n(&STATE.marks)).append_text("/").append_i64(n(&STATE.unmarks));
    row.key("moves").append_i64(n(&STATE.moves_scoped)).append_text("/").append_i64(n(&STATE.moves_parked));
    row.append_text("/").append_i64(n(&STATE.moves_plain));
    row.key("drive").append_int(STATE.room_installed.raw()).append_text("/").append_i64(n(&STATE.drives));
    row.append_text("/").append_i64(n(&STATE.drive_skips));
}

/// The fields room= to doors= (pfbody_status_room).
fn rooms(row: &mut Row) {
    row.key("room").append_i64(n(&STATE.rooms_held)).append_text("/").append_i64(n(&STATE.rooms_passed));
    row.append_text("/").append_i64(n(&STATE.rooms_moved)).append_text("/").append_i64(n(&STATE.rooms_home));
    row.append_text("/").append_i64(n(&STATE.room_notices));
    row.int("attn", STATE.drive_attention.get());
    row.i64("room_sat", n(&STATE.rooms_sat));
    let mut travel = [0i64; 4];
    let installed = c_api::transport_installed();
    c_api::transport_counts(&mut travel);
    row.key("travel").append_int(installed);
    for count in travel {
        row.append_text("/").append_i64(count);
    }
    let mut rests = [0i64; 3];
    c_api::travel_rest(&mut rests);
    row.key("travel_rest").append_i64(rests[0]);
    row.append_text("/").append_i64(rests[1]);
    row.append_text("/").append_i64(rests[2]);
    let mut doors = [0i64; 5];
    let installed = c_api::doors_installed();
    c_api::doors_counts(&mut doors);
    row.key("doors").append_int(installed);
    for count in doors {
        row.append_text("/").append_i64(count);
    }
}

/// The bodies' part of the stock row: bodies, the counters, then the parts' travel, doors, agent and people
/// (pfbody_status).
pub fn status(row: &mut Row) {
    bodies(row);
    rooms(row);
    let levels = STATE.park_levels.get();
    row.key("park_attn").append_int(levels[0]).append_text("/").append_int(levels[1]);
    row.append_text("/").append_int(levels[2]).append_text("/").append_i64(n(&STATE.park_attentions));
    let mut agent = [0i64; 7];
    let installed = c_api::agent_installed();
    c_api::agent_counts(&mut agent);
    row.key("agent").append_int(installed);
    for count in agent {
        row.append_text("/").append_i64(count);
    }
    row.key("people").append_int(c_api::people_installed()).append_text("/");
    row.append_int(i32::from(c_api::people_cell())).append_text("/").append_i64(c_api::people_changes());
    row.key("door_locks").append_int(c_api::locks_installed());
    row.append_text("/").append_i64(c_api::locks_updates());
    row.append_text("/").append_i64(c_api::locks_changed());
    row.append_text("/").append_i64(c_api::locks_faults());
    row.key("camera").append_int(STATE.parent_installed.raw());
    row.append_text("/").append_i64(n(&STATE.camera_guarded));
    row.append_text("/").append_i64(n(&STATE.camera_reverted));
    let caller = n(&STATE.camera_caller) as u64;
    row.key("camera_caller");
    if caller != 0 {
        row.append_hex_u64(caller);
    } else {
        row.append_text("-");
    }
    row.i64("made_unheard", c_api::made_unheard());
}
