//! WHAT ON A SHIP TURNS OR FOLDS BY ITSELF, for the log of a test (check=true). Nothing is done about it.
//! MEASURED (crowd101-0562) why: around the opening of 4fa79 one body of some 500 had its parts elsewhere on the two PCs, 53737, a
//! large mining ship: parts 1c and 1d of 44, the two flaps of a launch tube (see `fences`), by more than 4 mm, and the same
//! from 3,755 to 3,963, so they stood still. How hard the ship is to turn was unlike with it (`inert`), so the next hit turns it
//! otherwise. All guns of the sector were in their places and aimed at nobody but two of player 1's ship (`homeward`),
//! what the ship itself plays was alike (`loops`), and no line said what the tube plays, or whether X4 has made that at all.
//!
//! So each ship whose parts are named one by one (`poses`) has lines of its own: `Y` and its key, with every gun on it and all
//! else there that goes from state to state, in the order of their keys. Of each there are two words of four hex digits. The
//! first by its key: 8 a gun, 4 its joints are not in their places, 2 it has none that X4 has made, 1 nothing here plays
//! anything; then 8 a turret whose flag says that it is out, and how many of its parts are on the way to another state (7: or
//! more); then two digits of the states. The second one, `LATER`
//! above the key: when each state began and how the joints are, which each PC may have for itself where all is over long since.
use x4::{Address, lockstep};

use super::{asks, attention, built, homeward, leave, level, loops, pilot, poses};

/// The lines' letter.
const LETTER: u8 = b'Y';
/// How deep below a ship is looked,
const DEEP: usize = 6;
/// how many things on it are named at most,
const MOST: usize = 256;
/// and how many in one line, each with two words (`asks::LONG`).
const IN_LINE: usize = 30;
/// Where a line's number stands above the ship's key,
const LINES: u32 = 40;
/// and the sign of the second word above that of a thing.
const LATER: u64 = 1 << 60;
/// Where a turret has its flag (OWN_SNAP_TURRET_DEPLOYED, session/own_snap/drives_of.h).
const IS_OUT: usize = 0x368;

/// `each` of what hangs on the live thing `of`, but for other ships and what is on them.
fn on(of: Address, deep: usize, each: &mut impl FnMut(Address)) {
    for part in built::children(of).filter(|&part| !pilot::is_ship(part)) {
        each(part);
        if deep > 0 {
            on(part, deep - 1, each);
        }
    }
}

/// The two words of a thing: see the head. `joints` as `poses::joints` says it of a gun, `is_out` its flag, and what
/// `loops::shown` says.
pub(super) fn words(joints: Option<u64>, is_out: bool, shown: Option<[u64; 3]>) -> [u16; 2] {
    // Whether X4 has said yet that a gun is at rest is each PC's own.
    let joints = joints.map(|own| if own == homeward::AT_REST { homeward::IN_PLACE } else { own });
    let gun = joints.map_or(0, |joints| match joints {
        homeward::NO_JOINTS => 8 | 2,
        homeward::IN_PLACE => 8,
        _ => 8 | 4,
    });
    let [going, states, begun] = shown.unwrap_or_default();
    let first = (gun | u16::from(shown.is_none())) << 12
        | (u16::from(is_out) << 3 | going.min(7) as u16) << 8
        | (lockstep::mix(states) & 0xff) as u16;
    [first, (lockstep::mix(begun ^ lockstep::mix(joints.unwrap_or(0))) & 0xffff) as u16]
}

/// The lines of the ship at `ship` with this `key`.
pub(super) fn name(ship: Address, key: u64) {
    let (mut all, mut many) = ([(0, [0; 2]); MOST], 0);
    on(ship, DEEP, &mut |part| {
        let shown = loops::shown(part);
        let joints = level::is_gun(part).then(|| poses::joints(part));
        let is_out = level::is_turret(part) && part.offset(IS_OUT).load_plain::<u8>() != 0;
        if (shown.is_some() || joints.is_some())
            && let Some(to) = all.get_mut(many)
        {
            *to = (leave::key_by_all(attention::runtime_of(part)).unwrap_or(0), words(joints, is_out, shown));
            many += 1;
        }
    });
    let all = &mut all[..many];
    all.sort_unstable_by_key(|own| own.0);
    for (line, some) in (0u64..).zip(all.chunks(IN_LINE)) {
        asks::of_things(LETTER, key ^ line << LINES, |write| {
            for &(own, [first, second]) in some {
                write(own, first.into());
                write(LATER | own, second.into());
            }
        });
    }
}
