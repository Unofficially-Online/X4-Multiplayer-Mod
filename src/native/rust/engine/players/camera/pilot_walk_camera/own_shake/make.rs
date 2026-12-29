//! What X4's shake maker does for the camera, once more for this client's own player.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::{Address, math, tls};

use super::list::LIST;
use super::parts::{Aligned, Parts};
use super::{LINKS, NEAR, Pose, RUMBLES, turn};
use crate::players::camera::pilot_eye::c_api::time_now;

/// X4's rumble: its memory, what it is made of, how strong, when.
pub type Rumble = extern "C" fn(usize, usize, f32, f64) -> usize;

/// The effect's definition, and the shake in it.
const DEFINITION: usize = 0x298;
/// See `DEFINITION`.
const SHAKE: usize = 0xe8;
/// The shake's list of shaking links, and its two rumbles.
const SHAKES: usize = 0x08;
/// See `SHAKES`.
const RUMBLE: [usize; 2] = [0x10, 0x18];
/// Whether there is a jolt; its strength along each axis; its curve's three times.
const JOLT: usize = 0x28;
/// See `JOLT`.
const JOLT_ALONG: usize = 0x30;
/// See `JOLT`.
const JOLT_TIMES: usize = 0x40;
/// One of the list: four numbers for the swing, the pose, whether it is thrown; its bytes.
const POSE: usize = 0x10;
/// See `POSE`.
const IS_THROWN: usize = 0x50;
/// See `POSE`.
const ENTRY: usize = 0x60;
/// The controller's lists for the two rumbles.
const LISTS: [usize; 2] = [0x9188, 0x9178];
/// The bytes of a jolt's link, of its curve, of a rumble; X4 aligns all to `ALIGNED`.
const JOLT_BYTES: usize = 0xb0;
/// See `JOLT_BYTES`.
const CURVE_BYTES: usize = 0x60;
/// See `JOLT_BYTES`.
const RUMBLE_BYTES: usize = 0x68;
/// See `JOLT_BYTES`.
const ALIGNED: u32 = 16;
/// Where the jolt's link holds its tables and its curve.
const BASES: [usize; 3] = [0x10, 0x08, 0xa8];
/// See `BASES`.
const CURVE: usize = 0x90;
/// What stands before the jolt's inner part: its distance less this.
const INNER: i32 = 0x98;
/// Shorter reaches are none.
const NO_REACH: f32 = 0.0001;
/// More links than these are no fight: pictures that nobody draws do not take them off.
const MOST_LINKS: usize = 1024;
/// More shakes in one effect are no list of X4's.
const MOST_SHAKES: usize = 64;

/// The word our numbers come from, never the game's.
static WORD: AtomicU64 = AtomicU64::new(0x9e37_79b9_7f4a_7c15);

/// The next number between 0 and 1, by X4's own sum.
fn dice() -> f64 {
    let next = WORD
        .load(Relaxed)
        .wrapping_mul(0x5851_f42d_4c95_7f2d)
        .wrapping_add(0x1405_7b7e_f767_814f)
        .rotate_right(30);
    WORD.store(next, Relaxed);
    f64::from(next as u32) / 4_294_967_296.0
}

/// `body`, in which X4 throws from our word. The caller gives the game's back.
fn with_own_word<R>(body: impl FnOnce() -> R) -> R {
    tls::set_random_word(WORD.load(Relaxed));
    let result = body();
    if let Some(word) = tls::random_word() {
        WORD.store(word, Relaxed);
    }
    result
}

/// How strong an effect of strength `own` and reach `reach` is at `distance`; None: out of reach.
fn strength(own: f32, reach: f32, fades: f32, distance: f32) -> Option<f32> {
    let reach = reach * own;
    (distance < reach && reach.abs() >= NO_REACH).then(|| (1.0 - distance * fades / reach) * own)
}

/// A pose from its place and turn.
fn pose(place: [f32; 4], rows: &turn::Rows) -> Aligned {
    let mut pose = [0.0; 16];
    pose[..4].copy_from_slice(&place);
    for (to, from) in pose[4..].chunks_exact_mut(4).zip(rows) {
        for (to, from) in to.iter_mut().zip(from) {
            *to = *from as f32;
        }
    }
    Aligned(pose)
}

/// The effect seen from `own` (its place) and how strong it is there; None: it does not reach him.
fn reach(parts: &Parts, effect: Address, shake: Address, own: Address, now: f64) -> Option<([f32; 4], f32)> {
    let mut seen = Aligned([0.0; 16]);
    (parts.relative)(effect.value(), &mut seen, now, own.value(), 0);
    let [x, y, z, w, ..] = seen.0;
    let distance = math::sqrtf(x * x + y * y + z * z);
    let [reach, fades] = shake.load_plain::<[f32; 2]>();
    let strong = strength((parts.strength)(effect.value()), reach, fades, distance)?;
    Some(([x, y, z, w].map(|along| along / distance.max(f32::MIN_POSITIVE)), strong))
}

/// The push away from the effect, as X4 builds its link.
fn jolt(parts: &Parts, shake: Address, away: [f32; 4], strong: f32, now: f64) -> bool {
    let link = Address::new((parts.allocate)(JOLT_BYTES, 0, 0, 0, ALIGNED));
    let curve = (parts.allocate)(CURVE_BYTES, 0, 0, 0, ALIGNED);
    if link.is_null() || curve == 0 {
        return false;
    }
    let [a, b, c] = shake.offset(JOLT_TIMES).load_plain::<[f32; 3]>().map(f64::from);
    let curve = (parts.curve)(curve, 0, 1.0, 0.0, now, 0, a, b, c);
    for (at, table) in BASES.into_iter().zip(parts.bases) {
        link.offset(at).store_plain(table);
    }
    let along = shake.offset(JOLT_ALONG).load_plain::<[f32; 4]>();
    let place = core::array::from_fn(|i| away[i] * strong * along[i]);
    (parts.link)(link.value(), &pose(place, &turn::STILL), LIST.head().value(), now, 0);
    let inner = link.offset(BASES[0]).load_plain::<Address>().offset(size_of::<i32>()).load_plain::<i32>();
    link.store_plain(parts.jolt[0]);
    let at = |bytes: usize| Address::new(link.value().wrapping_add_signed(inner as isize) + bytes);
    at(BASES[0]).store_plain(parts.jolt[1]);
    at(BASES[0] - size_of::<i32>()).store_plain(inner - INNER);
    link.offset(CURVE).store_plain(curve);
    LIST.put(link.value());
    true
}

/// One of the shake's list: thrown when it says so, as strong as the hit.
fn swing(parts: &Parts, entry: Address, strong: f32) {
    let numbers = entry.load_plain::<[f32; 4]>();
    let own: Pose = entry.offset(POSE).load_plain();
    let mut place = [own[0], own[1], own[2], own[3]];
    let mut rows: turn::Rows =
        core::array::from_fn(|i| core::array::from_fn(|j| f64::from(own[4 + 4 * i + j])));
    if entry.offset(IS_THROWN).load_plain::<u8>() != 0 {
        rows = turn::thrown(&rows, |most| most * dice());
        for along in &mut place[..3] {
            *along *= dice() as f32;
        }
        place[3] = 0.0;
    }
    let pose = pose(place.map(|along| along * strong), &turn::part(&rows, f64::from(strong)));
    let [a, b, c, d] = numbers;
    with_own_word(|| (parts.swing)(LIST.camera().value(), &pose, a, b, c, d));
}

/// The links in the list, counted no further than `MOST_LINKS`.
fn links() -> usize {
    let mut link = LIST.head();
    let mut n = 0;
    while !link.is_null() && n < MOST_LINKS {
        link = link.offset(x4::data::camera_movement_controller::proposed::NEXT).load_plain();
        n += 1;
    }
    n
}

/// `effect` as `own` feels it. Player 1's shakes are X4's already: for him it is only counted.
pub fn shake(parts: &Parts, effect: Address, own: Address, slot: u32, rumble: Rumble) {
    let definition = effect.offset(DEFINITION).load_plain::<Address>();
    if definition.is_null() {
        return;
    }
    let shake = definition.offset(SHAKE).load_plain::<Address>();
    let mut now = 0.0;
    if shake.is_null() || !time_now(&mut now) {
        return;
    }
    let Some((away, strong)) = reach(parts, effect, shake, own, now) else { return };
    NEAR.fetch_add(1, Relaxed);
    if slot < 2 {
        return;
    }
    LIST.alone(|| {
        let before = links();
        if before >= MOST_LINKS {
            return;
        }
        if shake.offset(JOLT).load_plain::<u8>() != 0 {
            jolt(parts, shake, away, strong, now);
        }
        let list = shake.offset(SHAKES).load_plain::<Address>();
        if !list.is_null() {
            let [from, to] = list.load_plain::<[usize; 2]>();
            for n in 0..(to.saturating_sub(from) / ENTRY).min(MOST_SHAKES) {
                swing(parts, Address::new(from + n * ENTRY), strong);
            }
        }
        LINKS.fetch_add((links() - before) as i64, Relaxed);
    });
    let controller = parts.controller.load_plain::<Address>();
    if controller.is_null() {
        return;
    }
    for (what, list) in RUMBLE.into_iter().zip(LISTS) {
        let what = shake.offset(what).load_plain::<usize>();
        if what == 0 {
            continue;
        }
        let made = (parts.allocate)(RUMBLE_BYTES, 0, 0, 0, ALIGNED);
        if made != 0 {
            let made = rumble(made, what, strong, now);
            (parts.rumbles)(controller.offset(list).value(), &made);
            RUMBLES.fetch_add(1, Relaxed);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// As X4 sums it: whole at the effect, none out of its reach, the reach grows with the effect.
    #[test]
    fn strength_falls_with_the_distance() {
        assert!(strength(2.0, 50.0, 1.0, 0.0) == Some(2.0));
        assert!(strength(2.0, 50.0, 1.0, 50.0) == Some(1.0));
        assert!(strength(2.0, 50.0, 1.0, 100.0).is_none());
        assert!(strength(1.0, 50.0, 1.0, 60.0).is_none() && strength(0.0, 50.0, 1.0, 0.0).is_none());
    }

    /// Our numbers lie between 0 and 1, and are not all one.
    #[test]
    fn dice_stay_in_range() {
        let first = dice();
        assert!((0..100).map(|_| dice()).all(|n| (0.0..1.0).contains(&n)) && dice() != first);
    }
}
