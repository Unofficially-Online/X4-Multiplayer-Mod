//! In a session whose sectors have owners: X4 has filled a cell, and each list of new records is shown to
//! `perf/sector_owner/spun`, which gives them the moment they turn since. Region thread, under the entry's lock, which
//! X4 takes to hand a field its records and the fill to take one out.
use x4::Address;
use x4::data::{region_entry, region_entry_field, region_record_node};
use x4::sync::X4Lock;

use super::super::fill::tree_nodes_find::next;
use super::super::transform_get::thread_time;
use crate::perf::sector_owner::{requested, spun};

/// The word at `node + offset` as an address.
fn word(node: Address, offset: usize) -> Address {
    node.offset(offset).load_plain::<Address>()
}

/// The records in X4's `list`, in its order.
fn records(list: Address) -> impl Iterator<Item = Address> {
    let node = move |at: Address| Some(word(at, 0)).filter(|&node| node != list);
    core::iter::successors(node(list), move |&at| node(at))
        .map(|at| at.offset(region_record_node::proposed::RECORD))
}

/// X4 has just worked on `entry`, which has a zone.
pub fn filled(entry: Address) {
    if !requested() {
        return;
    }
    let now = thread_time();
    X4Lock::at(entry.offset(region_entry::proposed::LOCK))
        .plain(|| each(entry, |list| spun::fills(records(list), now)));
}

/// `sees` gets each record of `entry`, under its lock, if it has a zone and that `is_there`. The frame thread asks so for a script.
pub fn all_records(entry: Address, is_there: impl Fn(Address) -> bool, mut sees: impl FnMut(Address)) {
    X4Lock::at(entry.offset(region_entry::proposed::LOCK)).plain(|| {
        let zone = word(entry, region_entry::proposed::ZONE);
        if !zone.is_null() && is_there(zone) {
            each(entry, |list| records(list).for_each(&mut sees));
        }
    });
}

/// `shows` gets each list of records `entry` has.
fn each(entry: Address, mut shows: impl FnMut(Address)) {
    let header = entry.offset(region_entry::proposed::FIELDS_HEADER);
    let mut own = word(entry, region_entry::proposed::FIELDS_LEFTMOST);
    while own != header {
        shows(word(own, region_entry_field::proposed::LIST));
        own = next(own);
    }
}

#[cfg(test)]
mod tests {
    use x4::Address;

    use super::{each, records};

    /// Where `words` lie.
    fn at(words: &[u64]) -> u64 {
        words.as_ptr().expose_provenance() as u64
    }

    /// A cell with one field and two records: both are shown, in X4's order, and with an empty list or without a field none is.
    #[test]
    fn all_records_of_a_cell_are_shown() {
        let (mut entry, mut node) = ([0_u64; 8], [0_u64; 7]);
        let (mut list, mut first, mut last) = ([0_u64; 2], [0_u64; 20], [0_u64; 20]);
        let header = at(&entry) + 0x10;
        entry[3] = at(&node); // the header's left is the root
        entry[6] = at(&node); // and this the leftmost one
        node[0] = header;
        node[5] = at(&list);
        (first[0], last[0]) = (at(&last), at(&list));
        list = [at(&first), at(&last)];
        let shown = |entry: &[u64; 8]| {
            let (mut seen, mut many) = ([0_usize; 4], 0);
            each(Address::new(at(entry) as usize), |list| {
                records(list).for_each(|own| {
                    seen[many] = own.value();
                    many += 1;
                });
            });
            (seen, many)
        };
        let ours = [at(&first) as usize + 0x10, at(&last) as usize + 0x10, 0, 0];
        assert_eq!(shown(&entry), (ours, 2));
        list = [at(&list); 2];
        assert!(list[0] == node[5] && shown(&entry) == ([0; 4], 0));
        entry[6] = header;
        assert_eq!(shown(&entry), ([0; 4], 0));
    }
}
