//! How far a rock of a field has turned.
use x4::Address;

use super::spun::{evens, forget, keeps, returns, since, words};

/// What a cell says of a rock: where it lies, its axes, how it drifts and turns, since when, and more of it.
#[derive(Clone, Copy)]
#[repr(C, align(16))]
struct Known([f32; 24], f64, [f32; 6]);

impl Known {
    /// A rock that turns since `from`.
    fn new(from: f64) -> Self {
        let turns = core::array::from_fn(|at| if (16..20).contains(&at) { 0.0 } else { at as f32 * 0.25 });
        Self(turns, from, [7.0; 6])
    }

    /// Where it stands.
    fn at(&mut self) -> Address {
        Address::new(core::ptr::from_mut(self).expose_provenance())
    }
}

/// THE FAULT: two PCs filled one cell 16 s apart, and one rock lay otherwise on each. The moment all PCs know is the same for
/// both, and for whoever fills the cell hours later.
#[test]
fn a_rock_turns_since_a_moment_every_pc_knows() {
    assert_eq!([since(0.0), since(4_775.77), since(4_791.9), since(32_767.9)], [0.0; 4]);
    assert_eq!([since(32_768.0), since(360_000.5)], [32_768.0, 327_680.0]);
    let (mut one, mut other) = (Known::new(4_700.0), Known::new(4_716.1));
    evens(one.at(), 4_775.77);
    evens(other.at(), 4_775.77);
    assert!(one.1 == other.1 && one.0 == other.0 && one.2 == other.2);
    assert_eq!(words(one.at()), words(other.at()));
}

/// One that drifts would lie hours of its way off: X4's moment stays.
#[test]
fn a_rock_that_drifts_keeps_its_moment() {
    let mut rock = Known::new(4_700.0);
    rock.0[17] = -0.5;
    evens(rock.at(), 4_775.77);
    assert_eq!(rock.1.to_bits(), 4_700.0_f64.to_bits());
}

/// THE FAULT'S OTHER HALF: one PC made a rock and it came to rest, another never did. When it goes back its record is what the
/// other's still is. One that was moved stays where it is, and one this PC knows nothing of is as X4 says.
#[test]
fn a_rock_goes_back_as_if_nobody_had_made_it() {
    forget();
    let before = Known::new(0.0);
    let mut record = before;
    keeps(0x5_1f2f, words(record.at()), |_| false);
    // At rest, turned, a hair from its place, at another moment.
    let at_rest = |by: f32| {
        let mut rock = before;
        rock.0[0] += by;
        rock.0[4..16].reverse();
        rock.0[20..24].fill(0.0);
        rock.1 = 4_779.8;
        rock
    };
    let mut rock = at_rest(0.05);
    returns(0x5_1f2f, rock.at(), 4_990.0);
    assert!(rock.0 == before.0 && rock.1 == before.1 && rock.2 == before.2);
    let mut rock = at_rest(0.05);
    returns(0x5_1f2f, rock.at(), 4_990.0);
    assert!(rock.0 == at_rest(0.05).0 && rock.1 == 4_779.8, "it is no longer remembered");
    keeps(0x5_1f2f, words(record.at()), |_| false);
    let mut rock = at_rest(3.0);
    returns(0x5_1f2f, rock.at(), 4_990.0);
    assert!(rock.0[0] == before.0[0] + 3.0 && rock.0[4..] == before.0[4..] && rock.1 == 0.0);
    // One that was shot gives its place free when all are taken.
    (1..=20_000).for_each(|name| keeps(name, words(record.at()), |_| false));
    keeps(30_000, words(record.at()), |_| true);
    let mut rock = at_rest(0.05);
    returns(30_000, rock.at(), 4_990.0);
    assert!(rock.0 == before.0 && rock.1 == before.1);
    forget();
}
