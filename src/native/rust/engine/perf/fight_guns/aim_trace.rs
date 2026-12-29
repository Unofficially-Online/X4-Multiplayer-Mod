//! X4MP_FIGHT_GUNS_LOG=1 (unset: 0), a measurement: what every gun that aims in a step aims with, one line a step in
//! the client's note file. Two clients' files side by side name the first step, the gun and the input that part.
//! `aim step=N <gun>:<p|s><words>,...`: p on a worker, s on the main thread; the words of `WORDS`, 16 bits each. It
//! reads only, and nothing reads it back. A gun that does not aim in a step is not in that step's line.
use core::sync::atomic::{AtomicU32, Ordering::Relaxed};

use x4::data::{component, thread_state, weapon};
use x4::lockstep::mix;
use x4::{Address, Cell, Row, image, registry, tls};

use super::batch::{self, Batch, CAP};
use super::{evasion, x4_needs as n};
use crate::diagnostics::crash_note::note_write;
use crate::perf::bank_writer::speeds;
use crate::perf::switches;

/// The words of a gun: thread (view selector, bank, the two times); the gun's own published pose and speed; the same of
/// all above it, who they are, their poses, their speeds; the target's runtime ID (its low 32 bits, two words), its own
/// published pose and speed; the poses and the speeds of all above it; the speed the controller keeps; the joints before;
/// what the solver asks for (direction, angular velocity); how hard the target's ship is to hit and since when (evasion.rs;
/// they count only where the answer parts: a gun that did not ask may see them before or after another gun's ask).
const WORDS: usize = 16;
/// Not read yet.
const UNREAD: u32 = u32::MAX;
/// Ancestors looked at.
const DEPTH: usize = 12;
/// Joints looked at in a group.
const JOINTS: usize = 8;
/// The line goes out when this much is in it.
const FULL: usize = 1 << 17;
/// Room behind it for one more step.
const ROOM: usize = FULL + (1 << 16);

/// The switch.
static SWITCH: AtomicU32 = AtomicU32::new(UNREAD);
/// The step's guns, by their place in the list: 0 did not aim, 1 on a worker, 2 on the main thread.
static AIMED: Cell<[u8; CAP]> = Cell::new([0; CAP]);
/// Their words.
static SEEN: Cell<[[u16; WORDS]; CAP]> = Cell::new([[0; WORDS]; CAP]);
/// Lines not written yet.
static TEXT: Cell<[u8; ROOM]> = Cell::new([0; ROOM]);
/// Their length.
static LENGTH: Cell<usize> = Cell::new(0);

/// Asked for.
#[inline]
pub(super) fn on() -> bool {
    let known = SWITCH.load(Relaxed);
    if known != UNREAD {
        return known == 1;
    }
    let mut text = [0u8; 4];
    let asked = switches::setting(c"X4MP_FIGHT_GUNS_LOG", &mut text) == 1 && text[0] == b'1';
    SWITCH.store(u32::from(asked), Relaxed);
    asked
}

/// `words` into `hash`.
fn add(hash: u64, words: &[u64]) -> u64 {
    words.iter().fold(hash, |hash, &word| mix(hash ^ word))
}

/// Four words at `at`.
fn four(at: Address) -> [u64; 4] {
    at.load_plain::<[u64; 4]>()
}

/// `object`'s published pose and speed in bank `bank` into the two hashes.
fn published(object: Address, bank: usize, pose: &mut u64, speed: &mut u64) {
    let view = object.offset(component::VIEW_CACHE + bank * component::VIEW_CACHE_STRIDE);
    let block = view.offset(n::POSE_BLOCK).load_plain::<Address>();
    if !block.is_null() {
        *pose = add(add(*pose, &four(block)), &four(block.offset(0x20)));
        *speed = add(*speed, &four(block.offset(n::BLOCK_SPEED)));
    }
}

/// `object` and all above it as published in bank `bank`: who, poses, speeds.
fn chain(mut object: Address, bank: usize) -> [u64; 3] {
    let [mut who, mut pose, mut speed] = [1u64; 3];
    for _ in 0..DEPTH {
        if object.is_null() {
            break;
        }
        who = add(who, &[object.offset(component::RUNTIME_ID.offset).load_plain::<u64>()]);
        published(object, bank, &mut pose, &mut speed);
        object = object.offset(component::VIEW_CACHE + bank * component::VIEW_CACHE_STRIDE).load_plain();
    }
    [who, pose, speed]
}

/// What the gun's controller aims at.
fn target(controller: Address) -> Address {
    if controller.is_null() {
        return Address::NULL;
    }
    let table = controller.load_plain::<Address>();
    if table == image::address(n::MULTIPLE) {
        return controller.offset(n::LAST_TARGET).load_plain();
    }
    if n::AIMS_AT_TARGET.iter().any(|&own| image::address(own) == table) {
        return controller.offset(n::TARGET).load_plain();
    }
    let id = controller.offset(n::TARGET_ID).load_plain::<u64>();
    if id == 0 {
        return Address::NULL;
    }
    registry::map()
        .and_then(|map| registry::find_in(map, id, batch::FIND_MODE))
        .map_or(Address::NULL, Address::of)
}

/// The evasion of the ship `object` is or is on, as bank `bank` has it.
fn evasion_of(mut object: Address, bank: usize) -> [u64; 2] {
    for _ in 0..DEPTH {
        if object.is_null() {
            break;
        }
        if let Some(seen) = evasion::seen(object) {
            return seen;
        }
        object = object.offset(component::VIEW_CACHE + bank * component::VIEW_CACHE_STRIDE).load_plain();
    }
    [0; 2]
}

/// The gun's turning joints: value, rate and target, time.
fn joints(gun: Address) -> u64 {
    let animations = gun.offset(n::ANIMATIONS).load_plain::<Address>();
    if animations.is_null() {
        return 0;
    }
    let skeleton = animations.offset(n::SKELETON).load_plain::<Address>();
    if skeleton.is_null() {
        return 0;
    }
    let [first, end] = skeleton.offset(n::JOINT_GROUPS).load_plain::<[usize; 2]>();
    let mut hash = 1;
    for group in (first..end).step_by(n::GROUP_STRIDE).take(JOINTS) {
        let [first, end] = Address::new(group).load_plain::<[usize; 2]>();
        for joint in (first..end).step_by(n::JOINT_STRIDE).take(JOINTS) {
            let at = Address::new(joint);
            hash = add(
                hash,
                &[
                    u64::from(at.offset(0x08).load_plain::<u32>()),
                    at.offset(0x10).load_plain::<u64>(),
                    at.offset(0x18).load_plain::<u64>(),
                ],
            );
        }
    }
    hash
}

/// The bank this thread reads what is published from.
fn bank_read() -> usize {
    let index = if tls::block_load::<u32>(thread_state::VIEW_SELECTOR).unwrap_or(0) != 0 {
        &component::global::VIEW_CACHE_LATEST_INDEX
    } else {
        &component::global::VIEW_CACHE_INDEX
    };
    image::read_global::<u32>(index).unwrap_or(0) as usize & 1
}

/// The gun with the portable key `key` aims now (any thread, the one that has it): with which speed of its target, for
/// the status row (`speeds::aimed`), with the log and without.
pub(super) fn count(gun: usize, key: u64) {
    let bank = bank_read();
    let theirs = target(Address::new(gun).offset(weapon::SHOOT_CONTROLLER).load_plain::<Address>());
    if theirs.is_null() {
        return;
    }
    let view = theirs.offset(component::VIEW_CACHE + bank * component::VIEW_CACHE_STRIDE);
    let block = view.offset(n::POSE_BLOCK).load_plain::<Address>();
    if !block.is_null() {
        speeds::aimed(view.value(), add(key, &four(block.offset(n::BLOCK_SPEED))));
    }
}

/// The gun in place `i` aims now (any thread, the one that has it).
pub(super) fn note(i: usize, serial: bool, gun: usize, direction: usize, velocity: usize) {
    let gun = Address::new(gun);
    let selector = tls::block_load::<u32>(thread_state::VIEW_SELECTOR).unwrap_or(0);
    let bank = bank_read();
    let time = |at: usize| tls::block_load::<u64>(at).unwrap_or(0);
    let thread = add(
        1,
        &[u64::from(selector), bank as u64, time(thread_state::GAME_TIME), time(thread_state::PREVIOUS_TIME)],
    );
    let (mut pose, mut speed) = (1, 1);
    published(gun, bank, &mut pose, &mut speed);
    let above =
        gun.offset(component::VIEW_CACHE + bank * component::VIEW_CACHE_STRIDE).load_plain::<Address>();
    let ours = chain(above, bank);
    let controller = gun.offset(weapon::SHOOT_CONTROLLER).load_plain::<Address>();
    let theirs = target(controller);
    let (mut id, mut their_pose, mut their_speed, mut higher) = (0, 1, 1, [1; 3]);
    if !theirs.is_null() {
        id = theirs.offset(component::RUNTIME_ID.offset).load_plain::<u64>();
        published(theirs, bank, &mut their_pose, &mut their_speed);
        higher = chain(
            theirs.offset(component::VIEW_CACHE + bank * component::VIEW_CACHE_STRIDE).load_plain(),
            bank,
        );
    }
    let kept = if controller.is_null() {
        0
    } else {
        add(add(1, &four(controller.offset(n::KEPT))), &four(controller.offset(n::KEPT + 0x18)))
    };
    let [hard, since] = evasion_of(theirs, bank);
    let asked = add(
        add(1, &Address::new(direction).load_plain::<[u64; 2]>()),
        &Address::new(velocity).load_plain::<[u64; 2]>(),
    );
    // the hashes by their high 16 bits, the ID as it is
    let words = [
        thread,
        add(pose, &[speed]),
        ours[0],
        ours[1],
        ours[2],
        id << 32,
        id << 48,
        their_pose,
        their_speed,
        higher[1],
        higher[2],
        kept,
        joints(gun),
        asked,
        add(1, &[hard]),
        add(1, &[since]),
    ];
    SEEN.set_at(i, words.map(|word| (word >> 48) as u16));
    AIMED.set_at(i, if serial { 2 } else { 1 });
}

/// Main thread, the guns' two parts over: the step's line.
pub(super) fn give(guns: &Batch, tick: u64) {
    let mut length = LENGTH.get();
    TEXT.with_mut(|text| {
        let mut row = Row::begin(&mut text[length..]);
        row.append_text("aim step=").append_u64(tick);
        let mut between = " ";
        for i in 0..guns.listed() {
            let aimed = AIMED.at(i);
            if aimed == 0 {
                continue;
            }
            AIMED.set_at(i, 0);
            row.append_text(between).append_hex_u64(guns.item(i).key).append_text(if aimed == 2 {
                ":s"
            } else {
                ":p"
            });
            for word in SEEN.at(i) {
                row.append_hex_digits(u32::from(word), 4);
            }
            between = ",";
        }
        row.append_text("\n");
        length += usize::try_from(row.end()).unwrap_or(0);
    });
    if length >= FULL {
        TEXT.with_mut(|text| note_write::write(&text[..length]));
        length = 0;
    }
    LENGTH.set(length);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A hash takes every word and their order; nothing above an object is a hash of its own.
    #[test]
    fn hashes() {
        assert_ne!(add(1, &[2, 3]), add(1, &[3, 2]));
        assert_eq!(add(add(1, &[2]), &[3]), add(1, &[2, 3]));
        assert_eq!(chain(Address::NULL, 0), [1; 3]);
        assert_eq!(target(Address::NULL), Address::NULL);
        assert_eq!(evasion_of(Address::NULL, 0), [0; 2]);
    }
}
