/* Join world, kept C: the parts in include order, with the join watch (another module) between them.
 * A part in Rust keeps its C inside its file under #ifndef X4MP_RUST_JOIN_WORLD. Included by
 * session/join/join_world.h after its switch. */

#ifndef X4MP_RUST_JOIN_WORLD /* in Rust: rust.h includes it */
#include "session/join/join_world/types.h"
#endif
#include "session/join/join_world/health.h"
#ifndef X4MP_RUST_JOIN_WORLD /* parts with no C left in the Rust build */
#include "session/join/join_world/navigation.h"
#endif
#include "session/join/join_world/flight_1.h"
#include "session/join/join_world/flight_2.h"
#include "session/join/join_world/steering.h" /* its C part only in the C build; the shared steer reads (load_steer) in both */
#ifndef X4MP_RUST_JOIN_WORLD
#include "session/join/join_world/agent.h"
#include "session/join/join_world/pathing.h"
#endif
#include "x4/join/shot_growth.h" /* its code in the C build only */
#include "x4/join/picked_up.h"   /* the same */
#ifndef X4MP_RUST_JOIN_WORLD
#include "session/join/join_world/solver.h"
#endif
#include "session/join/join_world/avoidance.h" /* both builds: AVDC's rows (its walk: C build only) */
#include "session/join/join_world/radar.h"
#ifndef X4MP_RUST_JOIN_WORLD
#include "session/join/join_world/poses.h"
#endif
#include "session/join/join_world/radar_units.h"
#include "session/join/join_world/events.h"
#ifndef X4MP_RUST_JOIN_WORLD
#include "session/join/join_world/radar_views.h"
#include "session/join/join_world/keep_stamps_hook.h"
#include "session/join/join_world/lookups.h"
#endif
#include "session/join/join_watch.h"
#include "session/join/join_world/capture/views_weapons.h"
#include "session/join/join_world/capture/animation.h"
#include "session/join/join_world/capture/objects_1.h"
#include "session/join/join_world/capture/objects_2.h"
#include "session/join/join_world/capture/zone_tables.h"
#ifndef X4MP_RUST_JOIN_WORLD
#include "session/join/join_world/capture/listener_groups.h"
#include "session/join/join_world/capture/listeners_1.h"
#endif
#include "session/join/join_world/capture/listeners_2.h"
#include "session/join/join_world/capture/economy.h"
#ifndef X4MP_RUST_JOIN_WORLD
#include "session/join/join_world/capture/containers_1.h"
#endif
#include "session/join/join_world/capture/deferred_events.h"
#include "session/join/join_world/capture/plans.h"
#include "session/join/join_world/capture/spoken.h"
#include "session/join/join_world/capture/speakers.h"
#include "x4/join/turret_turns.h" /* its code in the C build only */
#include "x4/join/fuses.h"        /* the same */
#include "x4/join/next_clip.h"    /* the same */
#include "x4/join/part_rows.h"    /* the same */
#include "x4/join/scenes.h"       /* the same */
#include "x4/join/stay.h"         /* the same */
#ifndef X4MP_RUST_JOIN_WORLD
#include "session/join/join_world/capture/containers_2.h"
#include "x4/join/rock_cells.h"
#include "session/join/join_world/capture/dock_doors.h"
#include "session/join/join_world/capture/ship_state.h"
#include "session/join/join_world/capture/views_grav.h"
#include "session/join/join_world/capture/flight_models.h"
#endif
#include "session/join/join_world/capture/bodies_agents.h"
#ifndef X4MP_RUST_JOIN_WORLD
#include "session/join/join_world/capture/walk.h"
#include "session/join/join_world/capture/pool.h"
#endif
#include "session/join/join_world/dock_trace.h" /* both builds: the waiting docks diagnostic */

#include "session/join/join_world/admit/hwcf.h"
#ifndef X4MP_RUST_JOIN_WORLD
#include "session/join/join_world/admit/nav.h"
#endif
#include "session/join/join_world/admit/attention.h"
#include "session/join/join_world/admit/created.h"
#include "session/join/join_world/admit/path.h"
#ifndef X4MP_RUST_JOIN_WORLD
#include "session/join/join_world/admit/flight.h"
#endif
#include "session/join/join_world/admit/route.h"
#include "session/join/join_world/admit/steer.h"
#include "session/join/join_world/admit/grav.h"
#ifndef X4MP_RUST_JOIN_WORLD
#include "session/join/join_world/admit/splm.h"
#endif
#include "session/join/join_world/admit/anit.h"
#include "session/join/join_world/admit/views.h"
#include "session/join/join_world/motion_back.h" /* both builds: the views' motion after T+1 and T+2 */
#include "session/join/join_world/lines.h" /* both builds: UNDK with the numbers in the lines of the docks */
#include "session/join/join_world/admit/world.h"
