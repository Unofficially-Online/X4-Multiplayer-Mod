//! Path transforms: the pathing jobs read the simulation's transforms, not one client's view caches. Five
//! pathing calls, the route calculator's two calls, the Steering step's two dock calls, the dock/undock
//! behaviours' five calls, BigFightBehaviour's call (0x3dde10, b=NULL) and ChaseBehaviour's call (0x3df3f0,
//! b=NULL, velocity unused) go through stubs on a page near the image; on a pathing job inside a joined pass
//! the result is composed up the live parent chain at the pass's game time ('sim'), or by X4's own pathing walk
//! for the Steering step and behaviour calls; 'observe' compares both.
//! On in every session (native_gate_path_transforms = 'sim'). Stop reason 180. Diagnostics: PATH_TRANSFORMS rows,
//! dock rows, the row window. History: docs/native/history/path_transforms.md
mod c_api;
mod calls_resolve;
mod chains_read;
mod gates_count;
mod lua_export;
mod original_view_write;
pub(crate) mod places_kept;
mod rows_write;
mod sites_arm;
mod speed_read;
mod state;
mod status_write;
mod transforms_compose;
mod types;

pub(crate) use calls_resolve::read_again;
pub use chains_read::{has_agent_controller, has_player_controller, is_class};
pub(crate) use speed_read::{STANDS, Speed, asking_ship, carried, carried_by, speed_read};
pub use state::STATE;
pub(super) use transforms_compose::is_on;
pub(crate) use types::{IDENTITY, Matrix};
