//! Join world: the hot join's world side table, the state X4's save rounds, resets or leaves out; the saver
//! captures it at the join's step T by portable ID, the joiner writes it into its loaded objects. In Rust so far:
//! the package's shape checks of the world sections (PATH, FLIGHT, AGENT, ROUTE, PARAM, DOCK, STEER, SPLM, SOLVER,
//! BULLET, GRAV, GRAVN, GRAVP, GRAVQ, JOBE, EVQT, GRAVD, VIEWK, HWCF), the record orders they test, the JOIN
//! status row's texts (cap_world, nav_fields, agent_fields, attn_high), the HEALTH / POSE / SHIELD reads (shield
//! group, pose form and lanes, shield fields, their orders), the listener key of LSTN and SRCS, the NAV / NAVT /
//! KEYS captures, the PATH and REGION savers, FLIGHT's and AGENT's reads (vectors, carried state ranges, AGENT
//! fields), and the ROUTE / PARAM / DOCK savers and reads (waypoint entries, parameter slots, dock controllers),
//! the STEER / STEERPT / UNDK savers and writes (model and behaviour ranges, path points, undock behaviour),
//! the Agent's other state (its navigation Agent, the AGCB / PEND / AGTT / ARES savers, PEND's admission, the
//! T+1 probe and its steering rows), the SOLVER / PCSV / BULLET savers, the radar's GRAV / GRAVC / GRAVP /
//! GRAVN / GRAVQ / GRAVD / GRAVB / VIEWL savers (GRAVB's and VIEWL's admissions), and the settled pose
//! restore and cached parent keep after T+1 and T+2, the event savers (JOBE, EVQ, EVQT, ANIT), and the view
//! and weapon savers (VIEWK, SHOOT, ATTK, LIVEF, SPEC, NAVC, with the save's time tests), and the skeleton and
//! animation savers (IKV with its admission, ANIS / ANIL), the per-object state a load resets (RCNT, ECOS,
//! TRDN, NPCA, CODE with the resume's hold, ENGR, TURT, BAYF) and the wreck parts' static movement
//! controllers (SMOV, with the admission's made controller), the steering ships' omega-switched
//! controllers (OMGS), the zones' space reservations (RESV) and the zone reference table (ZREF), the NPCs'
//! connections (CONN), the pending warps' destinations (WARP), the order of the sources' script listeners (LSTN),
//! the sources a script listener is registered on (SRCS), the body clock's notes (BCLK) and the events posted
//! deferred at T (DEFR).
//! The object lookup (join_object) is Rust too. Kept C: the admission's batch read, the shared state, records and
//! constants of session/join/join_world/ (the part plan: RESHAPE's card session-join-join_world.md).
//! History: docs/native/history/join_world.md
mod admit;
mod agent_state;
mod animation_capture;
pub(crate) mod avoidance_refresh;
mod c_api;
mod capture;
mod connections_warps;
mod deferred_posts;
mod events_capture;
mod flight_read;
mod health_read;
mod keep_stamps;
mod listener_key;
mod listener_order;
mod listener_sources;
mod native_calls;
mod nav_capture;
mod object_find;
mod objects_reset;
mod omega_switched;
mod path_capture;
mod poses_restore;
mod radar_capture;
mod radar_units;
mod radar_views;
mod records;
mod route_capture;
mod shapes_census;
mod shapes_flight;
pub(crate) mod solver_capture;
mod state;
mod static_movement;
mod status_write;
mod steer_capture;
mod steers_carry;
pub(crate) mod views_weapons;
mod x4_needs;
mod zone_tables;

pub(crate) use admit::steering_splines::NOBODY as STEER_NOBODY;
