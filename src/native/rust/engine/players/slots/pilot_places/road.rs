//! A SHIP ON A HIGHWAY is not kept in metres. Where a place's third number stands X4 has how much of the way is done, from 0 to 1,
//! and where a speed's stands, how fast that is for this highway; the other two are metres beside the middle of the way. Whoever
//! goes from the sector's metres to that or back needs two of X4's calls more than for a zone (READING, 0x5f6480, 0x5f6a20,
//! 0x5f6ee0, 0x5f7210; X4's own controllers make them whenever a ship comes into a space, 0xd98e50). In a zone they do nothing.
//! Ours went without, both ways:
//! - A told place was SET in metres. X4 took them for the way done, cut that to 1, and the ship stood at the far end. MEASURED
//!   (hl45f-loop, 0545f): from 831 to 1,533 player 2 rode the rings of two sectors their own PC worked out; the copy on PC 1 was
//!   put to such an end every 15 steps, up to 289 km from the ship.
//! - What a player's PC tells of its ship (`flown`) is in the highway's own numbers. Seen as metres it was where the frame of the
//!   highway lies, which is another place on each PC (`roads`), and from there a sector that opens puts the ship on all of them
//!   (READING, no game has shown it).
//! Now both go through X4's calls, with the stand-in of the highway whose frame lies at the beginning of the way: the same bits on
//! every PC. And a ship is flown on along the way, not straight on: at 13 km a second it would be beside it at once.
//! NOT COVERED: a copy that is still on the highway when its ship has left it: it is put to the edge of the way next to the ship.
//! In `PERF_NEWEST`: `sown_hw_put`, ships put on a highway, and the farthest one was from where it was told to be, in metres: each
//! PC's own. More than some hundred metres: that ship was on no highway any more. `sown_hw_told`: places told from one.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::call::vtable_entry_of_live;
use x4::data::highway;
use x4::facts::Slot;
use x4::math::sqrtf;
use x4::{Address, Component, Row, pin_ok};

use super::world::{Motion, Pose};
use crate::perf::sector_owner;

/// (highway, in and out: a pose).
type PoseFn = extern "C" fn(Address, *mut [f32; 4]);
/// (highway, in and out: a speed, the ship's pose in the highway's own numbers).
type SpeedFn = extern "C" fn(Address, *mut [f32; 4], *const [f32; 4]);

/// X4's pose on a highway in metres of its frame,
const POSE_OUT: Slot = Slot(676);
/// and the way back: to the nearest point of the way, at most as far beside it as the way is wide.
const POSE_IN: Slot = Slot(677);
/// The same for a speed.
const SPEED_OUT: Slot = Slot(678);
/// See `SPEED_OUT`.
const SPEED_IN: Slot = Slot(679);
/// Steps a ship is flown on along the way, at most (`place::Place::flown_on`).
const STEPS_MOST: u64 = 64;

/// Ships put on a highway,
static PUT: AtomicU64 = AtomicU64::new(0);
/// the farthest one was from where it was told to be, in metres,
static FAR: AtomicU64 = AtomicU64::new(0);
/// and places told from a highway.
static TOLD: AtomicU64 = AtomicU64::new(0);

/// X4 is the one this module knows: the function that lays a highway's frame is. The four calls stand beside each other in the
/// highway's own table.
pub(super) fn is_known() -> bool {
    pin_ok(&highway::proposed::pin::SET_SPLINE_PARAMETER)
}

/// From a highway's own numbers to metres of its frame, and back.
pub(super) trait Way {
    /// `pose` and `motion` are metres from now on.
    fn to_metres(&self, pose: &mut Pose, motion: &mut Motion);
    /// They were, and are the highway's own numbers from now on.
    fn to_way(&self, pose: &mut Pose, motion: &mut Motion);
}

/// The zone a ship hangs in, by which X4 keeps its place.
#[derive(Clone, Copy)]
pub(super) struct Frame {
    /// It; of a highway its stand-in,
    pub(super) at: Address,
    /// for it is one, and has a way.
    pub(super) is_road: bool,
}

impl Frame {
    /// That of the live `zone`, on the frame thread.
    pub(super) fn of(zone: Component) -> Self {
        let at = Address::of(zone);
        let is_road = zone.is_class(highway::proposed::CLASS_HIGHWAY as i32) == Some(true)
            && at.offset(highway::SPLINE).load_plain::<usize>() != 0;
        Self { at: if is_road { sector_owner::road_for_all(at) } else { at }, is_road }
    }

    /// X4 puts a ship that is at `told`, in metres of this frame, at `own` here, in its own numbers.
    pub(super) fn note(&self, told: &Pose, own: &Pose) {
        if !self.is_road {
            return;
        }
        PUT.fetch_add(1, Relaxed);
        let (mut got, mut still) = (*own, Motion::default());
        self.to_metres(&mut got, &mut still);
        let [x, y, z] = core::array::from_fn(|i| got.0[0][i] - told.0[0][i]);
        FAR.fetch_max(sqrtf(x * x + y * y + z * z) as u64, Relaxed);
    }

    /// One of the four calls' functions.
    fn function<F: Copy>(&self, slot: Slot) -> F {
        vtable_entry_of_live::<F>(self.at.as_c().cast(), slot)
    }
}

impl Way for Frame {
    fn to_metres(&self, pose: &mut Pose, motion: &mut Motion) {
        if self.is_road {
            // The speed first: it is asked for by the way done.
            self.function::<SpeedFn>(SPEED_OUT)(self.at, motion.0.as_mut_ptr(), pose.0.as_ptr());
            self.function::<PoseFn>(POSE_OUT)(self.at, pose.0.as_mut_ptr());
        }
    }

    fn to_way(&self, pose: &mut Pose, motion: &mut Motion) {
        if self.is_road {
            self.function::<PoseFn>(POSE_IN)(self.at, pose.0.as_mut_ptr());
            self.function::<SpeedFn>(SPEED_IN)(self.at, motion.0.as_mut_ptr(), pose.0.as_ptr());
        }
    }
}

/// A ship at `pose` that moves as `motion` says, both in the numbers of `way`, rides on for so many `steps` of `step` seconds: as far
/// beside the middle of the way as it is, turned as it is, and as fast for that way.
pub(super) fn ride_on(way: &impl Way, pose: &mut Pose, motion: &Motion, steps: u64, step: f32) {
    for _ in 0..steps.min(STEPS_MOST) {
        let (mut next, mut speed) = (*pose, *motion);
        way.to_metres(&mut next, &mut speed);
        for (at, by) in next.0[0].iter_mut().zip(speed.0[0]).take(3) {
            *at += by * step;
        }
        way.to_way(&mut next, &mut speed);
        pose.0[0][2] = next.0[0][2];
    }
}

/// A place was told from the zone of `frame`.
pub(super) fn is_told(frame: &Frame) {
    TOLD.fetch_add(frame.is_road.into(), Relaxed);
}

/// Another session begins.
pub(super) fn forget() {
    [&PUT, &FAR, &TOLD].into_iter().for_each(|own| own.store(0, Relaxed));
}

/// The part of the `PERF_NEWEST` row.
pub(crate) fn newest_fields(row: &mut Row<'_>) {
    row.key("sown_hw_put").append_u64(PUT.load(Relaxed)).append_text("/").append_u64(FAR.load(Relaxed));
    row.u64("sown_hw_told", TOLD.load(Relaxed));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Metres from the middle of a ring to its way,
    const ROUND: f32 = 20_000.0;
    /// and how fast a ship rides that is as fast as the way, in metres a second.
    const FAST: f32 = 10_000.0;
    /// Seconds of a step.
    const STEP: f32 = 0.05;

    /// A ring about the middle of a sector. A ship's first number is how far outside the way it is.
    struct Ring;

    /// To the outside at `done` of the way, and along it.
    fn at(done: f32) -> [[f32; 2]; 2] {
        let angle = done * core::f32::consts::TAU;
        let (sine, cosine) = (x4::math::sinf(angle), x4::math::cosf(angle));
        [[sine, cosine], [cosine, -sine]]
    }

    impl Way for Ring {
        fn to_metres(&self, pose: &mut Pose, motion: &mut Motion) {
            let [beside, above, done, _] = pose.0[0];
            let ([outside, along], fast) = (at(done), motion.0[0][2] * FAST);
            motion.0[0] = [along[0] * fast, 0.0, along[1] * fast, 0.0];
            pose.0[0] = [outside[0] * (ROUND + beside), above, outside[1] * (ROUND + beside), 0.0];
        }

        fn to_way(&self, pose: &mut Pose, motion: &mut Motion) {
            let [x, above, z, _] = pose.0[0];
            let turns = x4::float::atan2(x.into(), z.into()) as f32 / core::f32::consts::TAU;
            pose.0[0] =
                [sqrtf(x * x + z * z) - ROUND, above, if turns < 0.0 { turns + 1.0 } else { turns }, 0.0];
            motion.0[0] = [0.0, 0.0, 1.0, 0.0];
        }
    }

    /// A ship that rides so far along, 30 m outside the way and 5 m above it, as fast as the way.
    fn rider(done: f32) -> (Pose, Motion) {
        let (mut pose, mut motion) = (Pose::default(), Motion::default());
        pose.0[0] = [30.0, 5.0, done, 0.0];
        motion.0[0][2] = 1.0;
        (pose, motion)
    }

    /// It goes on along the ring by its speed, over the place where the ring closes too, and stays as far beside the way.
    #[test]
    fn a_ship_rides_on_along_the_way() {
        let share = FAST * STEP / (core::f32::consts::TAU * ROUND);
        for (from, to) in [(0.2, 0.2 + 20.0 * share), (0.98, 0.98 + 20.0 * share - 1.0)] {
            let (mut pose, motion) = rider(from);
            ride_on(&Ring, &mut pose, &motion, 20, STEP);
            let [beside, above, done, _] = pose.0[0];
            assert!((done - to).abs() < 1.0e-3, "from {from}: {done}, not {to}");
            assert_eq!([beside, above], [30.0, 5.0]);
        }
    }

    /// It does not go on in no step, and not for ever.
    #[test]
    fn a_ship_rides_on_for_so_many_steps() {
        let ridden = |steps| {
            let (mut pose, motion) = rider(0.4);
            ride_on(&Ring, &mut pose, &motion, steps, STEP);
            pose.0[0][2]
        };
        assert_eq!(ridden(0), 0.4);
        assert_eq!(ridden(STEPS_MOST), ridden(9_999));
        assert!(ridden(1) > 0.4 && ridden(2) > ridden(1));
    }

    /// In a zone nothing changes, whatever is asked: X4 keeps metres there.
    #[test]
    fn in_a_zone_metres_stay_metres() {
        let zone = Frame { at: Address::new(0), is_road: false };
        let (mut pose, mut motion) = rider(1_234.5);
        zone.to_way(&mut pose, &mut motion);
        zone.to_metres(&mut pose, &mut motion);
        assert_eq!((pose.0, motion.0), (rider(1_234.5).0.0, rider(1_234.5).1.0));
    }
}
