//! What the C unit sees of the registry while C code still reads it (tools/dev/rust_shell.py).
use core::ffi::c_void;

use x4::c::{Volatile, c_int, c_uint, flag};
use crate::win_ffi::c_long;

use super::state::{ACTOR_COMPONENTS, ACTOR_IDS, LEAN_MODE, OBSERVING, STATE};
use super::{observing_get, roles_get, types};

x4::c_api! {
    module "determinism/creation/registry" prefix x4reg;
    state {
        // Read by actor_all and path_parallel's row only: a getter is enough.
        lean_hint_bad: Volatile<i64> = STATE.lean_hint_bad;
    }
    hubs {
        actor_components: [*mut c_void; 30] = ACTOR_COMPONENTS;
        actor_ids: [u64; 30] = ACTOR_IDS;
        lean_mode: c_int = LEAN_MODE;
        registry_observing: Volatile<c_long> = OBSERVING;
    }
    functions {
        fn actor_role(actor: c_uint) -> c_uint = roles_get::role(actor).value();
        fn actor_is_ship(actor: c_uint) -> c_int = flag(roles_get::is_ship(actor));
        fn actor_is_dock(actor: c_uint) -> c_int = flag(roles_get::is_dock(actor));
        fn actor_number_is_ship(actor: f64) -> c_int = flag(roles_get::number_is_ship(actor));
        fn actor_rng_identity(actor: c_uint) -> u64 = roles_get::rng_identity(actor);
        fn registry_is_observing() -> c_int = flag(observing_get::is_observing());
    }
    imports {
        fn dynamic_ship_handle(index: c_uint) -> u64 = "dynamic_ships[index].handle";
    }
    constants {
        ACTOR_FIXTURE_COUNT = types::FIXTURE_COUNT;
        ACTOR_DOCK_FIRST = types::DOCK_FIRST;
        ACTOR_DOCK_LAST = types::DOCK_LAST;
        ACTOR_DYNAMIC_FIRST = types::DYNAMIC_FIRST;
        ACTOR_DYNAMIC_COUNT = types::DYNAMIC_COUNT;
        ACTOR_CAPACITY = types::CAPACITY;
        ACTOR_NONE = types::ActorRole::NONE.0;
        ACTOR_FIXTURE_SHIP = types::ActorRole::FIXTURE_SHIP.0;
        ACTOR_DOCK_ANCHOR = types::ActorRole::DOCK_ANCHOR.0;
        ACTOR_DYNAMIC_SHIP = types::ActorRole::DYNAMIC_SHIP.0;
    }
}
