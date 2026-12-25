//! A look at every zone's traffic network, just before X4 writes a save.
//!
//! A zone has a container for its traffic, and the container the addresses of its networks: the first one's and a row
//! of further ones. In a player's game X4 fell while it wrote a periodic save: the first address was one too low, in a
//! zone far from everybody. Nothing had asked for it until the save asked every zone. One too low is what a count leaves
//! that is taken down once too often in memory that has got another owner. The likely maker is cured (the zone of
//! players 2 to 8 was held uncounted).
//!
//! The look puts right what is certain: an uneven address with the network's own function table one byte further on.
//! Any other word that is no network stays as it is and is counted. The save is written either way: it makes events
//! and numbers, and a PC that left one out would part from the others.
use core::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};

use x4::data::{mass_traffic_network, zone, zone_traffic_container};
use x4::{Address, Component, Row, gate, image, os, registry};

/// The looks, and what the last one saw: zones, networks, words that are no network, its microseconds.
static LOOKS: AtomicU32 = AtomicU32::new(0);
/// See `LOOKS`.
static LAST: [AtomicU32; 4] = [const { AtomicU32::new(0) }; 4];
/// Addresses put right since the start, and the last one of them: step, zone, address.
static MENDED: AtomicU32 = AtomicU32::new(0);
/// See `MENDED`.
static MENDED_LAST: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];

/// Further networks of one container looked at, at most: a count beyond it is no count.
const FURTHER_MAX: u64 = 4096;

/// What a container has at the place of a network's address.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Word {
    /// Nothing.
    Empty,
    /// A network.
    Whole,
    /// It was one too low; now it is the network's address.
    Mended,
    /// Neither: left as it is.
    Other,
}

/// The places where `container` keeps its networks' addresses, as X4's save goes through them (0x830bb0): the first
/// one's, then the further ones', in the container itself up to a hundred, else in a row of their own.
fn places(container: Address) -> impl Iterator<Item = Address> {
    use zone_traffic_container::proposed::{
        FIRST_OBJECT, OBJECTS, OBJECTS_CAPACITY, OBJECTS_COUNT, OBJECTS_INLINE_CAPACITY,
    };
    let word = |at: usize| container.offset(at).read::<u64>().unwrap_or(0);
    let inside = word(OBJECTS_CAPACITY) == u64::from(OBJECTS_INLINE_CAPACITY);
    let row = if inside { container.offset(OBJECTS) } else { Address::new(word(OBJECTS) as usize) };
    let count =
        Some(word(OBJECTS_COUNT)).filter(|&count| count <= FURTHER_MAX && !row.is_null()).unwrap_or(0);
    let further = (0..count as usize).map(move |at| row.offset(at * size_of::<usize>()));
    core::iter::once(container.offset(FIRST_OBJECT)).chain(further)
}

/// Looks at the network's address at `place` and puts it right when it is one too low. `table`: the function table of
/// a network.
fn mend(place: Address, table: usize) -> Word {
    let is_network = |at: usize| Address::new(at).read::<usize>() == Some(table);
    match place.read::<usize>() {
        None => Word::Other,
        Some(0) => Word::Empty,
        Some(at) if is_network(at) => Word::Whole,
        Some(at) => {
            let low = at % 2 == 1 && is_network(at.wrapping_add(1));
            if low && place.write(at.wrapping_add(1)) { Word::Mended } else { Word::Other }
        }
    }
}

/// Before X4 writes a save, of whatever kind.
fn look() {
    let Some(map) = registry::map() else { return };
    let began = os::performance_counter();
    let table = image::address(mass_traffic_network::proposed::global::VTABLE.rva).value();
    let [mut zones, mut networks, mut others] = [0; 3];
    registry::each_live(map, |object: Component| {
        if object.is_class(zone::CLASS_ZONE as i32) != Some(true) {
            return;
        }
        zones += 1;
        let container = Address::of(object).offset(zone::proposed::TRAFFIC_CONTAINER).read::<Address>();
        let Some(container) = container.filter(|container| !container.is_null()) else { return };
        for place in places(container) {
            match mend(place, table) {
                Word::Empty => {}
                Word::Whole => networks += 1,
                Word::Other => others += 1,
                Word::Mended => {
                    networks += 1;
                    MENDED.fetch_add(1, Relaxed);
                    let was = [gate::tick(), object.runtime_id().unwrap_or(0), place.load_plain()];
                    MENDED_LAST.iter().zip(was).for_each(|(last, now)| last.store(now, Relaxed));
                }
            }
        }
    });
    let spent = (os::performance_counter() - began) * 1_000_000 / os::performance_frequency().max(1);
    let seen = [zones, networks, others, u32::try_from(spent).unwrap_or(u32::MAX)];
    LAST.iter().zip(seen).for_each(|(last, now)| last.store(now, Relaxed));
    LOOKS.fetch_add(1, Relaxed);
}

/// The status row's fields, once a save was written: looks; the last one's zones, networks, words that are no network
/// and microseconds; addresses put right since the start, and the last of them with step and zone.
pub(crate) fn fields(row: &mut Row<'_>) {
    let looks = LOOKS.load(Relaxed);
    if looks == 0 {
        return;
    }
    row.key("net_look").append_uint(looks);
    for seen in &LAST {
        row.append_text("/").append_uint(seen.load(Relaxed));
    }
    row.uint("net_mended", MENDED.load(Relaxed));
    if MENDED.load(Relaxed) != 0 {
        let [step, zone, address] = MENDED_LAST.each_ref().map(|last| last.load(Relaxed));
        row.u64("net_step", step).hex_u64("net_zone", zone).hex_u64("net_at", address);
    }
}

/// What session/join asks before X4 writes a save.
mod to_c {
    x4::c_api_function! { [] x4netm look() = super::look() }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Only the exact undo of one count too many is written.
    #[test]
    fn one_too_low_is_put_right_and_nothing_else() {
        const TABLE: usize = 0x1234_5678;
        let network = [TABLE, 0];
        let stranger = [TABLE + 8, 0];
        let [at, other] = [&network, &stranger].map(|object| object.as_ptr() as usize);
        for (word, says, after) in [
            (0, Word::Empty, 0),
            (at, Word::Whole, at),
            (at - 1, Word::Mended, at),
            (at - 2, Word::Other, at - 2),
            (at + 1, Word::Other, at + 1),
            (other, Word::Other, other),
            (other - 1, Word::Other, other - 1),
            (1, Word::Other, 1),
        ] {
            let mut held = [word];
            let place = Address::new(held.as_mut_ptr() as usize);
            assert_eq!(mend(place, TABLE), says, "{word:x}");
            assert_eq!(place.load_plain::<usize>(), after, "{word:x}");
        }
    }

    /// The first place, then the further ones: in the container, in a row of their own, none for a count that is none.
    #[test]
    fn the_places_of_a_container() {
        use zone_traffic_container::proposed::{
            FIRST_OBJECT, OBJECTS, OBJECTS_CAPACITY, OBJECTS_COUNT, OBJECTS_INLINE_CAPACITY,
        };
        const WORD: usize = size_of::<u64>();
        let row = [0u64; 3];
        let own = row.as_ptr() as u64;
        let inside = u64::from(OBJECTS_INLINE_CAPACITY);
        for (capacity, at, count, further) in
            [(inside, 0, 2, 2), (200, own, 3, 3), (200, 0, 3, 0), (inside, 0, u64::MAX, 0), (inside, 0, 0, 0)]
        {
            let mut words = [0u64; OBJECTS_COUNT / WORD + 1];
            words[OBJECTS / WORD] = at;
            words[OBJECTS_CAPACITY / WORD] = capacity;
            words[OBJECTS_COUNT / WORD] = count;
            let container = Address::new(words.as_ptr() as usize);
            let begins =
                if capacity == inside { container.offset(OBJECTS) } else { Address::new(at as usize) };
            let mut seen = places(container);
            assert_eq!(seen.next().map(Address::value), Some(container.offset(FIRST_OBJECT).value()));
            for step in 0..further {
                assert_eq!(seen.next().map(Address::value), Some(begins.offset(step * WORD).value()));
            }
            assert!(seen.next().is_none(), "{capacity} {count}");
        }
    }
}
