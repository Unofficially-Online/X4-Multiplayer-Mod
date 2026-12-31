//! How fast the others take a player's ship to be: the same on every PC, whatever each had last.
use x4::Address;
use x4::data::{navigation_agent, pathing_state};

use super::hushed;
use super::swift::{says, sum, waits};

/// How it moves: words, as X4 has four small numbers in two of them.
const NOW: [u64; 4] = [0x4100_0000_3f80_0000, 0x4240_0000, 0x3dcc_cccd_0000_0000, 0];
/// Words of an Agent up to the end of its second bank.
const AGENT: usize = (navigation_agent::STATE_BANKS + 2 * pathing_state::BANK_SIZE as usize) / 8;

/// Two PCs that wrote the speed at other times, one of them into one bank alone, have the same Agent behind it. Nothing else of it
/// is touched. One that had it already says so.
#[test]
fn both_banks_say_how_fast_it_is_on_every_pc() {
    let after = |first: u64, second: u64| {
        let mut agent = [7u64; AGENT];
        let bank =
            |of: usize| (navigation_agent::STATE_BANKS + of * pathing_state::BANK_SIZE as usize + 0x40) / 8;
        agent[bank(0)..bank(0) + 4].fill(first);
        agent[bank(1)..bank(1) + 4].fill(second);
        let at = Address::new(agent.as_mut_ptr() as usize);
        let had_other = says(at, NOW);
        assert!(!says(at, NOW), "a second time nothing is another one");
        (agent, had_other)
    };
    let (one, had_other) = after(11, 11);
    let (two, _) = after(12, 13);
    assert!(had_other);
    assert_eq!(one, two);
    let touched = one.iter().filter(|&&word| word != 7).count();
    assert_eq!(touched, 8, "speed and spin in two banks");
}

/// A PC whose copy changed its zone in this step has an order of X4 waiting that would write the older speed over both banks:
/// it says the new one. What waits for other ships, and other orders to this one, stay.
#[test]
fn an_order_that_waits_says_the_same() {
    const SPEEDS: u64 = 0x2c5_1498;
    let mut orders =
        [[SPEEDS, 0, 1, 2, 3, 4], [SPEEDS, 0, 1, 2, 3, 4], [hushed::STANDS_THERE, 0, 1, 2, 3, 4]];
    let mut nodes = [[0usize; 4]; 4];
    let place = |own: &[usize; 4]| core::ptr::from_ref(own) as usize;
    let places: [usize; 4] = core::array::from_fn(|at| place(&nodes[at]));
    let (list, end) = ([places[0]], 4);
    for (at, ship) in [(1, 21), (2, 22), (3, 21)] {
        nodes[at][0] = places[(at + 1) % end];
        nodes[at][2] = ship;
        nodes[at][3] = orders[at - 1].as_mut_ptr() as usize;
    }
    nodes[0][0] = places[1];
    let list = Address::new(list.as_ptr() as usize);
    let class = |order: Address| order.load_plain::<u64>();
    assert_eq!(waits(list, 21, NOW, class), 1);
    assert_eq!(waits(list, 0, NOW, class), 0);
    let [first, second, third] = orders.map(|own| [own[2], own[3], own[4], own[5]]);
    assert_eq!((first, second, third), (NOW, [1, 2, 3, 4], [1, 2, 3, 4]));
}

/// The number is another one for another ship, another step, and every word of how it moves.
#[test]
fn the_number_has_all_that_has_to_be_the_same() {
    let all = sum(5, NOW, 100);
    assert_ne!(all, sum(6, NOW, 100));
    assert_ne!(all, sum(5, NOW, 101));
    for word in 0..NOW.len() {
        let mut other = NOW;
        other[word] ^= 1;
        assert_ne!(all, sum(5, other, 100), "{word}");
    }
}
