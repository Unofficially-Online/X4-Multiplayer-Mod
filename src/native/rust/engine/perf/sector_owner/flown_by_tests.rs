//! `flown_by`: both banks of an autopilot say which model it has.
extern crate std;
use std::boxed::Box;

use x4::Address;

use super::flown_by::says;

/// Where the number is in the two banks.
const WORDS: [usize; 2] = [0xad0 + 0xc8, 0xad0 + 0x1a0 + 0xc8];

/// As X4's function of one model has it: `mov eax, 5; ret`.
const FIVE: [u8; 6] = [0xb8, 5, 0, 0, 0, 0xc3];

/// A new model's number is in the bank that is written, and the one X4 reads says there is none: both have it from then on, and
/// nothing beside it changes.
#[test]
fn both_banks_say_which_model_flies() {
    let mut own = Box::new([0u64; 0xf90 / 8]);
    let agent = Address::new(own.as_mut_ptr() as usize);
    let mut code = FIVE;
    let table = [code.as_mut_ptr() as usize; 16];
    let model = [table.as_ptr() as usize];
    let word = |at: usize| agent.offset(at).load_plain::<u32>();
    agent.offset(0xf10).store_plain::<usize>(model.as_ptr() as usize);
    for at in WORDS {
        agent.offset(at - 4).store_plain::<u32>(7);
        agent.offset(at + 4).store_plain::<u32>(9);
    }
    agent.offset(WORDS[1]).store_plain::<u32>(5);
    assert_eq!(says(agent), Some(([0, 5], 5)), "THE FAULT: the bank X4 reads has none");
    assert_eq!(WORDS.map(word), [5, 5]);
    assert_eq!(says(agent), Some(([5, 5], 5)), "it is the same already");
    let own = Address::new(code.as_mut_ptr() as usize);
    own.offset(5).store_plain::<u8>(0x90);
    assert_eq!(says(agent), None, "it does more than say a number: nothing is written");
    assert_eq!(WORDS.map(word), [5, 5]);
    agent.offset(0xf10).store_plain::<usize>(0);
    assert_eq!(says(agent), Some(([5, 5], 0)), "nothing flies it any longer");
    assert_eq!(WORDS.map(word), [0, 0]);
    assert_eq!(WORDS.map(|at| [word(at - 4), word(at + 4)]), [[7, 9]; 2]);
}
