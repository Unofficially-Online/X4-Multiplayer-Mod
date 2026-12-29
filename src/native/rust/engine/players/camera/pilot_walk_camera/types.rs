//! The walk camera's own numbers and the answer of a chain walk.
use x4::Address;

/// The entry walk's bound: a loop guard (X4's seated chain is 2 links, plus a shake per effect).
pub const LINKS_BOUND: u32 = 64;
/// The ageing walk's bound: a loop guard.
pub const AGE_LINKS_BOUND: u32 = 4096;

/// Where each of the three known link classes sits in the module's vtable list (`pwcam_vtables`).
pub mod known {
    /// U::UIAnchorCameraMovementController, the seat's UI anchor link.
    pub const UI_ANCHOR: usize = 0;
    /// U::CockpitHeadCameraMovementController, the seated head link.
    pub const HEAD: usize = 1;
    /// U::ShakingCameraMovementController, an effect's shake link.
    pub const SHAKE: usize = 2;
}

/// What a walk over the camera's chain found (pwcam_seated_chain).
#[derive(Clone, Copy)]
pub enum Chain {
    /// Every link is a UI anchor, head, shake or hit jolt link.
    Seated {
        /// An effect's link (a shake or a hit jolt) is on it.
        shake: bool,
        /// A hit jolt is on it.
        jolt: bool,
        /// More than LINKS_BOUND links (or a loop), all of those classes.
        longer: bool,
    },
    /// A link of another class.
    Other {
        /// Its vtable as read, possibly part-read; NULL when the next pointer was unreadable.
        vtable: Address,
        /// The first link behind the effects' links the chain starts with; None: it starts with another link.
        behind_effects: Option<Address>,
    },
}
