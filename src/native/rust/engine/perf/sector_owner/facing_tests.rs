//! Which way a point of a way faces that comes behind a highway.
extern crate std;

use super::roads::{BEGINNING, goes_back};

/// A gate that stands turned, some 300 km out: what it calls right and ahead, by the sector.
const RIGHT: [f64; 2] = [0.8, 0.6];
const AHEAD: [f64; 2] = [-0.6, 0.8];
/// Where in that gate the new point lies, as X4 cuts it off.
const POINT: [f32; 2] = [3000.0, 0.0];

/// The end of a highway as the gate sees it, right and ahead: X4 adds where the highway's frame lies and how far the end is from there.
fn seen_by_gate(end: [f64; 2], frame: [f32; 2], gate: [f32; 2]) -> [f32; 2] {
    let off = [0, 1].map(|n| ((end[n] - f64::from(frame[n])) as f32 + frame[n]) - gate[n]);
    [RIGHT, AHEAD].map(|axis| off[0] * axis[0] as f32 + off[1] * axis[1] as f32)
}

/// The new point faces away from there.
fn faces([right, ahead]: [f32; 2]) -> [u32; 2] {
    let [x, z] = [POINT[0] - right, POINT[1] - ahead];
    let far = (x * x + z * z).sqrt() + 1e-27;
    [x / far, z / far].map(f32::to_bits)
}

/// The place in the gate is the same everywhere, for X4 cuts it off at the edge, and yet the point faces another way on each PC as long
/// as the end of the highway counts from the frame next to its player. From the beginning of the way there is one direction for all.
#[test]
fn a_point_behind_a_highway_faces_one_way() {
    let (gate, end) = ([300_500.0_f32, 212_750.0], [260_250.189_f64, 240_100.057]);
    let players = [[-54_049.71_f32, 31_007.3], [258_113.45_f32, 239_871.9]];
    let one_and_other = players.map(|frame| faces(seen_by_gate(end, frame, gate)));
    assert_ne!(one_and_other[0], one_and_other[1]);
    // `facing` asks a stand-in: its frame lies at the beginning of the way, wherever this PC's own does.
    let beginning = [0.0_f32, 0.0];
    let cured = [0.31_f32, 0.77].map(|lies| {
        let at = if goes_back(lies) { BEGINNING } else { lies };
        let frame = if at == BEGINNING { beginning } else { players[0] };
        faces(seen_by_gate(end, frame, gate))
    });
    assert_eq!(cured[0], cured[1]);
}
