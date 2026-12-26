//! Policy rows for switches and the arrival test.
use x4::data::{mass_traffic_lane, mass_traffic_member, mass_traffic_object};
use x4::{Address, tls};

use super::c_api as c;
use super::types::{HASH_FACTOR, VIEW};

/// The calling thread's unguarded RNG word, or zero if the thread has no X4 block.
pub fn thread_word() -> u64 {
    tls::random_word().unwrap_or(0)
}

/// Record the delta from the native result to the preceding transform.
pub fn arrival(ship: Address, out: Address, time: f64) {
    if c::rows() == 0 || ship.is_null() || out.is_null() {
        return;
    }
    let place = super::x4_needs::arrival_place(out);
    let delta = core::array::from_fn::<_, 3, _>(|i| {
        let offset = i * size_of::<f32>();
        place.offset(offset).load_plain::<f32>() - out.offset(offset).load_plain::<f32>()
    });
    let words = [(time as f32).to_bits(), place.load_plain::<u32>(), out.load_plain::<u32>()];
    c::count_arrive();
    c::arrival_row(ship, &delta, &words);
}

/// Bounds for the lane vector. Members and the pending tree are sampled only after this check.
fn lanes(traffic: Address) -> Option<(Address, u32)> {
    use mass_traffic_object::proposed::{LANES, LANES_END};

    let first = traffic.offset(LANES).read::<Address>()?;
    let end = traffic.offset(LANES_END).read::<Address>()?;
    if first.is_null() {
        return None;
    }
    let count = end.value().checked_sub(first.value())? / size_of::<Address>();
    (count <= 4096).then_some((first, count as u32))
}

/// The lane count, number of whole members and low word of the tree header.
fn header(traffic: Address, count: u32) -> [u32; 3] {
    use mass_traffic_object::proposed::{MEMBERS, MEMBERS_END, TREE};

    let mut start = 0usize;
    let mut end = 0usize;
    let mut tree = 0u64;
    c::read_into(traffic.offset(MEMBERS), &mut start);
    c::read_into(traffic.offset(MEMBERS_END), &mut end);
    c::read_into(traffic.offset(TREE), &mut tree);
    let stride = mass_traffic_member::proposed::ENTRY_SIZE as usize;
    let members = end.checked_sub(start).map_or(u32::MAX, |size| (size / stride) as u32);
    [count, members, tree as u32]
}

/// Read both four-word endpoints before sampling the lane's speed.
fn lane(traffic: Address, index: u32, address: Address) {
    use mass_traffic_lane::proposed::{END, SPEED, START};

    let Some(lane) = address.read::<Address>().filter(|p| !p.is_null()) else {
        return;
    };
    let Some(start) = lane.offset(START).read::<[f32; 4]>() else {
        return;
    };
    let Some(end) = lane.offset(END).read::<[u32; 4]>() else {
        return;
    };
    let mut speed = 0u32;
    c::read_into(lane.offset(SPEED), &mut speed);
    let hash = end[0] ^ end[1].wrapping_mul(HASH_FACTOR) ^ end[2].wrapping_mul(2_246_822_507);
    c::lane_row(traffic, &start, &[index, hash, speed]);
}

/// In view mode the RNG word is recorded even when the lane vector is unreadable.
pub fn dump(traffic: Address) {
    if c::mode.get() != VIEW {
        return;
    }
    let word = thread_word();
    c::build_row(275, traffic, &[word as u32, (word >> 32) as u32, 0]);
    let Some((base, count)) = lanes(traffic) else {
        return;
    };
    c::build_row(279, traffic, &header(traffic, count));
    for i in 0..count.min(1200) {
        lane(traffic, i, base.offset(i as usize * size_of::<Address>()));
    }
}
