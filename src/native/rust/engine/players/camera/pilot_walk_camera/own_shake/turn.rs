//! The turn of a shake as X4 makes it: thrown within its three angles, then as much of it as the hit was strong.
use x4::math;

/// Three rows of a turn.
pub type Rows = [[f64; 3]; 3];

/// No turn.
pub const STILL: Rows = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
/// A smaller sine is no turn, or half a round of which no axis is left.
const NO_SINE: f64 = 1e-9;

/// The turn by three angles: about the third axis, the first, the second.
fn turn([a, b, c]: [f64; 3]) -> Rows {
    let [(sa, ca), (sb, cb), (sc, cc)] = [a, b, c].map(|angle| (math::sin(angle), math::cos(angle)));
    [
        [ca * cc - sa * sb * sc, -sa * cb, ca * sc + sa * sb * cc],
        [sa * cc + ca * sb * sc, ca * cb, sa * sc - ca * sb * cc],
        [-cb * sc, sb, cb * cc],
    ]
}

/// `rows` thrown: each of its three angles between nothing and all of it by `dice`.
pub fn thrown(rows: &Rows, mut dice: impl FnMut(f64) -> f64) -> Rows {
    let a = dice(math::atan2(-rows[0][1], rows[1][1]));
    let b = dice(math::asin(rows[2][1].clamp(-1.0, 1.0)));
    turn([a, b, dice(math::atan2(-rows[2][0], rows[2][2]))])
}

/// `share` of the turn `rows`, about its own axis.
pub fn part(rows: &Rows, share: f64) -> Rows {
    let axis =
        [rows[1][2] - rows[2][1], rows[2][0] - rows[0][2], rows[0][1] - rows[1][0]].map(|twice| twice / 2.0);
    let sine = math::sqrt(axis.iter().map(|x| x * x).sum());
    if sine < NO_SINE {
        return STILL;
    }
    let [x, y, z] = axis.map(|part| part / sine);
    let angle = math::atan2(sine, (rows[0][0] + rows[1][1] + rows[2][2] - 1.0) / 2.0) * share;
    let (s, c) = (math::sin(angle), math::cos(angle));
    let d = 1.0 - c;
    [
        [c + d * x * x, d * x * y + s * z, d * x * z - s * y],
        [d * x * y - s * z, c + d * y * y, d * y * z + s * x],
        [d * x * z + s * y, d * y * z - s * x, c + d * z * z],
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Whether two turns are one.
    fn same(a: &Rows, b: &Rows) -> bool {
        a.iter().flatten().zip(b.iter().flatten()).all(|(a, b)| (a - b).abs() < 1e-9)
    }

    /// All of each angle is the turn itself, none is none.
    #[test]
    fn a_throw_stays_within_the_turn() {
        let rows = turn([0.02, 0.05, -0.03]);
        assert!(same(&thrown(&rows, |most| most), &rows));
        assert!(same(&thrown(&rows, |_| 0.0), &STILL));
    }

    /// Two halves of a turn are the turn, and a share of none is none.
    #[test]
    fn a_share_is_about_the_same_axis() {
        let rows = turn([0.2, -0.1, 0.3]);
        let half = part(&rows, 0.5);
        let mut twice = [[0.0; 3]; 3];
        for (row, half_row) in twice.iter_mut().zip(&half) {
            for (j, x) in row.iter_mut().enumerate() {
                *x = (0..3).map(|k| half_row[k] * half[k][j]).sum();
            }
        }
        assert!(same(&twice, &rows) && same(&part(&rows, 1.0), &rows));
        assert!(same(&part(&rows, 0.0), &STILL) && same(&part(&STILL, 0.7), &STILL));
    }
}
