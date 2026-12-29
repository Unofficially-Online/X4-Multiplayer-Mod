//! This client's own player's links: X4's objects, in a list that stands where a camera's chain would.
use x4::data::{camera, camera_movement_controller as link};
use x4::facts::Slot;
use x4::sync::SrwLock;
use x4::{Address, Cell, Ordering};

use super::super::chain_restore;
use super::parts::Aligned;
use super::{AGED, Pose};

/// X4's place of a chain, or of one link: (link, out, time, 1: over what stands there).
type PoseFn = extern "C" fn(Address, *mut Aligned, f64, u8);
/// Words of a camera X4's link makers touch: the chain's, and room behind it.
const WORDS: usize = 16;
/// A pose that moves nothing.
const STILL: Pose = [0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];

/// What X4's link makers take for a camera, and who may change its chain.
pub struct List {
    /// Zeros but for the chain's first link.
    camera: Cell<[usize; WORDS]>,
    /// The step makes links, the picture's thread takes finished ones off.
    lock: SrwLock,
}

/// The one list.
pub static LIST: List = List { camera: Cell::new([0; WORDS]), lock: SrwLock::new() };

impl List {
    /// The camera X4's makers get.
    pub fn camera(&self) -> Address {
        Address::new(self.camera.as_ptr() as usize)
    }

    /// The word with the first link.
    fn chain(&self) -> Address {
        self.camera().offset(camera::MOVEMENT_CONTROLLER)
    }

    /// The first link, null: none.
    pub fn head(&self) -> Address {
        self.chain().load_plain()
    }

    /// `link` in front.
    pub fn put(&self, link: usize) {
        self.chain().store_plain(link);
    }

    /// `body` while nobody else changes the list.
    pub fn alone<R: Default>(&self, body: impl FnOnce() -> R) -> R {
        self.lock.with_exclusive_finally(body, || ())
    }
}

/// Before a picture, on its thread: the links X4 calls finished at this moment go, so that X4's own camera finds none
/// among them while they stand on it.
pub fn age() {
    if LIST.head().is_null() {
        return;
    }
    let aged = LIST.alone(|| chain_restore::age(LIST.camera()));
    AGED.fetch_add(aged, Ordering::Relaxed);
}

/// The links are left to themselves: another session's, or a camera's that kept them.
pub fn forget() {
    LIST.alone(|| LIST.put(0));
}

/// The chain from `link` at `now` as X4 composes it.
pub fn pose(link: Address, now: f64) -> Option<Pose> {
    asked(link, link.read()?, link::proposed::slot::POSE, now)
}

/// What the one `link` of the class `table` does at `now`.
pub fn own_pose(link: Address, table: Address, now: f64) -> Option<Pose> {
    asked(link, table, link::slot::APPLY_POSE, now)
}

/// The answer of the function in `slot` of the class `table` for `link`.
fn asked(link: Address, table: Address, slot: Slot, now: f64) -> Option<Pose> {
    let answer = table.offset(slot.offset()).read::<Address>()?.as_c_fn::<PoseFn>()?;
    let mut out = Aligned(STILL);
    answer(link, &mut out, now, 1);
    Some(out.0)
}
