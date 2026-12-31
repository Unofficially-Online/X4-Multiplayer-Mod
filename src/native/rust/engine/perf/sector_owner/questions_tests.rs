//! What X4's action is given for a call, and whose a call is.
extern crate std;
use std::vec::Vec;

use x4::{Address, Cell};

use super::questions::{
    Action, go, handle, handle_here, handle_told, lay_out, node_of, parameters, read_whose, write_whose,
};
use super::values::{Reader, Writer, first_letters};
use crate::presentation::ui::menus::md_media::questions_told::Whose;

/// The names of the parameters of the action at `at`, in the order X4 goes through them.
fn names(at: Address) -> Vec<Vec<u8>> {
    parameters(at).map(|node| first_letters(node.offset(0x28), 40).bytes().to_vec()).collect()
}

/// The hashes that go with them.
fn hashes(at: Address) -> Vec<u64> {
    parameters(at).map(|node| node.offset(0x20).load_plain::<u64>()).collect()
}

/// The parameters are found again, each once and in order, with its hash, and an action without one has none.
#[test]
fn parameters_are_laid_out_as_x4_reads_them() {
    let all: [(u64, &[u8]); 4] =
        [(u64::MAX, b"npcref"), (7, b"a name that is longer than sixteen"), (1 << 63, b"x"), (0, b"")];
    for count in 0..=all.len() {
        let mut action = Action::new();
        lay_out(action.at(), &all[..count]);
        let (hashes_of, names_of): (Vec<u64>, Vec<&[u8]>) = all[..count].iter().copied().unzip();
        assert_eq!(names(action.at()), names_of, "{count}");
        assert_eq!(hashes(action.at()), hashes_of, "{count}");
    }
}

/// X4's own trees have nodes on both sides.
#[test]
fn a_tree_of_x4s_is_read_from_left_to_right() {
    let mut action = Action::new();
    let at = action.at();
    lay_out(at, &[(2, b"b"), (3, b"c"), (1, b"a")]);
    let [b, c, a] = [0, 1, 2].map(|i| node_of(at, i));
    let link = |of: Address, word: usize, to: usize| of.offset(word * 8).store_plain::<usize>(to);
    // a stands to the left of b, c to its right.
    link(b, 1, a.value());
    link(c, 2, 0);
    link(a, 0, b.value());
    link(at.offset(0x40), 4, a.value());
    assert_eq!(names(at), [b"a", b"b", b"c"]);
}

/// Any other number of a script stays as it is, and so does the handle of a call that nobody here has.
#[test]
fn only_a_calls_handle_goes_by_another_number() {
    for held in [0, 5, 1 << 32 | 5, 2 << 32 | 5, 3 << 32 | 5, 2 << 32 | 1 << 31 | 5, u64::MAX] {
        assert_eq!((handle_told(held), handle_here(held)), (held, held), "{held:x}");
    }
    let mut all: Vec<u64> = (1..=8).flat_map(|slot| [1, 2, 300].map(|n| handle(slot << 32 | n))).collect();
    assert!(all.iter().all(|own| own >> 31 == 5), "2 above, then the mark");
    all.sort_unstable();
    all.dedup();
    assert_eq!(all.len(), 24);
}

/// Who sees it, whose monitor it takes and in whose scope it ran come back; the name stands for who calls.
#[test]
fn whose_a_call_is_comes_back() {
    let room = [const { Cell::new(0) }; 4];
    for whose in [
        Whose { owner: 0, show: 1, scope: 0, caller: None },
        Whose { owner: 8, show: 8, scope: 8, caller: None },
        Whose { owner: 2, show: 0, scope: 3, caller: None },
    ] {
        let mut out = Writer::new(&room, |_| None, |_| ());
        write_whose(&mut out, &whose);
        let bytes: Vec<u8> = room[..1].iter().flat_map(|word| word.get().to_le_bytes()).collect();
        assert_eq!(read_whose(&mut Reader(&bytes), 7), Some(Whose { caller: Some(7), ..whose }));
    }
    assert!(go(Reader(&[]), true).is_none(), "nothing was told");
    assert!(go(Reader(&[0; 8]), true).is_none(), "a call has a name");
}
