//! The C tests' look at dodge.rs's two tests (determinism/physics/tests/test_body_pose.h has X4's own code in memory):
//! the jump, what other parts see there, where the two ways out lead, and our test run on a thing of its own.
use x4::data::{active_gravidar_unit, component};
use x4::patch::CodePage;
use x4::{Address, image};

use super::dodge::{self, DEAD_TEST, FAR_JUMP, JUMP, NOT_TAKEN, TESTS, VIEW_TEST};
use super::types::{PAGE_BYTES, VIEW_ACTIVE_BIT};

/// Our test with ways out of its own: (the bank's bytes, the thing) -> 1 taken, 0 not.
type Asks = extern "C" fn(usize, *const u8) -> i32;
/// `mov rax, rdx`: the thing stands where X4 has it at both places.
const THING: [u8; 3] = [0x48, 0x89, 0xd0];
/// `mov eax, 1; ret`.
const TAKEN: [u8; 6] = [0xb8, 1, 0, 0, 0, 0xc3];
/// `xor eax, eax; ret`.
const LEFT: [u8; 3] = [0x31, 0xc0, 0xc3];
/// Where the target stands in `jmp [rip+0]`.
const TARGET: usize = 6;

/// 0: both places are X4's; 1: ours, and they answer as they must; 2: a byte of the second one changed by somebody
/// else is seen, and gone again it is not.
fn dead_check(how: i32) -> bool {
    match how {
        0 => (0..TESTS.len()).all(|i| x4s(i) && raw(i) == VIEW_TEST),
        1 => (0..TESTS.len()).all(|i| x4s(i) && ours(i)),
        _ => {
            let at = image::address(TESTS[1]).offset(1);
            at.store_plain(at.load_plain::<u8>() ^ 1);
            let seen = !dodge::owned();
            at.store_plain(at.load_plain::<u8>() ^ 1);
            seen && dodge::owned()
        }
    }
}

/// What X4 runs at test `i`.
fn raw(i: usize) -> [u8; VIEW_TEST.len()] {
    image::address(TESTS[i]).load_plain()
}

/// Every other part sees X4's bytes at test `i`.
fn x4s(i: usize) -> bool {
    image::address(TESTS[i]).read::<[u8; VIEW_TEST.len()]>() == Some(VIEW_TEST)
}

/// Test `i` leaps to ours, which leaps back to where X4 takes the thing or lets it go, and answers right.
fn ours(i: usize) -> bool {
    let (now, site) = (raw(i), image::address(TESTS[i]));
    let leap = i32::from_le_bytes([now[1], now[2], now[3], now[4]]);
    let at = site.offset(JUMP).offset(leap as isize as usize);
    let taken = site.offset(VIEW_TEST.len());
    let way = |k: usize| at.offset(DEAD_TEST.len() + FAR_JUMP as usize * k + TARGET).load_plain::<Address>();
    now[..JUMP] == x4::patch::jump_bytes(i64::from(leap))
        && now[JUMP..] == VIEW_TEST[JUMP..]
        && way(0) == taken
        && way(1) == taken.offset(usize::from(NOT_TAKEN))
        && answers(at.load_plain::<[u8; DEAD_TEST.len()]>()) == Some(true)
}

/// `test` takes a thing whose published word and live byte both say yes, and no other, in both banks.
fn answers(test: [u8; DEAD_TEST.len()]) -> Option<bool> {
    let page =
        CodePage::<PAGE_BYTES>::near(&active_gravidar_unit::proposed::function::COPY_CONTACTS, |_| true)?;
    let end = (THING.len() + test.len()) as u32;
    let written = page.write(|code| {
        code.copy(0, &THING)
            && code.copy(THING.len() as u32, &test)
            && code.copy(end, &TAKEN)
            && code.copy(end + FAR_JUMP, &LEFT)
    });
    let asks = page.address_at(0)?.as_c_fn::<Asks>()?;
    let right = |k: usize| {
        let (published, lives, bank) = (k & 1 != 0, k & 2 != 0, (k >> 2) * component::VIEW_CACHE_STRIDE);
        let mut thing = [0u8; 0x200];
        let word = if published { VIEW_ACTIVE_BIT } else { !VIEW_ACTIVE_BIT };
        let at = component::VIEW_BANK_FLAGS + bank;
        thing[at..at + 4].copy_from_slice(&word.to_le_bytes());
        thing[component::IN_UNIVERSE.offset] = u8::from(lives);
        (asks(bank, thing.as_ptr()) != 0) == (published && lives)
    };
    Some(written && (0..8).all(right))
}

/// For the C tests.
mod to_c {
    x4::c_api_function! { [] x4dodge dead_check(how: i32) -> i32 = i32::from(super::dead_check(how)) }
}
