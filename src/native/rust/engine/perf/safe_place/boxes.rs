//! X4's boxes: whether a place can touch one, and how X4 takes the asker's own box out of a list.
//!
//! A box is 28 floats: half its size, its middle, its radius; where it stands and the three rows of its turn, each of
//! the four rows with one float unused. X4's solver returns the place as it is when no box touches it.

/// Floats of a box.
pub(super) const FLOATS: usize = 28;
/// Bytes of a box.
pub(super) const BYTES: usize = FLOATS * size_of::<f32>();
/// A box as X4 keeps it.
pub(super) type Block = [f32; FLOATS];

/// Where the middle stands, the place, the first row of the turn; half the size is at 0.
const MIDDLE: usize = 4;
/// The place.
const PLACE: usize = 12;
/// The turn: a row every four floats.
const TURN: usize = 16;
/// Metres and the share of the distance added to every comparison, more than the rounding of X4's sums can take away.
const SLACK: [f32; 2] = [1.0, 1e-5];

/// Whether a ball of `size` round `place` can touch `block`: never false when X4's solver says it touches; true for
/// some that pass it by less than the slack, and for a place or box that is no number.
pub(super) fn touches(block: &Block, place: [f32; 3], size: f32) -> bool {
    let from: [f32; 3] = core::array::from_fn(|i| place[i] - block[PLACE + i]);
    let far: f32 = from.iter().map(|&way| if way < 0.0 { -way } else { way }).sum();
    let reach = size + SLACK[0] + far * SLACK[1];
    (0..3).all(|axis| {
        let row = TURN + 4 * axis;
        let along = from[0] * block[row] + from[1] * block[row + 1] + from[2] * block[row + 2];
        let away = along - block[MIDDLE + axis];
        let room = block[axis] + reach;
        !(away >= room || -away >= room)
    })
}

/// X4's way to take the asker and the ship it is docked at out of the first `own` entries of a list: the last entry
/// goes into the gap (`put(gap, last)`). How many stay.
pub(super) fn take_out(
    own: usize,
    [asker, dock]: [Option<usize>; 2],
    mut put: impl FnMut(usize, usize),
) -> usize {
    let (mut left, mut second) = (own, dock);
    if let Some(asker) = asker {
        let first = dock.map_or(asker, |dock| asker.min(dock));
        second = dock.map(|dock| asker.max(dock));
        left -= 1;
        if second == Some(left) {
            second = Some(first); // the last entry is the second one: it goes into the first gap and out from there
        }
        put(first, left);
    }
    if let Some(second) = second {
        left -= 1;
        put(second, left);
    }
    left
}

#[cfg(test)]
mod tests;
