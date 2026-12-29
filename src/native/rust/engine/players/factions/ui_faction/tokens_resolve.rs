//! Tokens: what a create answered the menu, and X4's ID for it (every client the same).
use x4::Ordering::SeqCst;

use super::c_api;
use super::state::STATE;
use super::types::{Mapping, TOKEN, TOKEN_MASK, TOKENS};

/// A guess of another slot's next number holds for so many steps: longer than a call is on its way.
const GUESS_STEPS: u64 = 120;
/// The numbers a token has room for.
const NUMBERS: u32 = 0xffff;

/// The value is one of our tokens (uifac_is_token).
pub fn is_token(value: i32) -> bool {
    (value as u32 & TOKEN_MASK) == TOKEN
}

/// The token of `slot`'s create number `number` (from 1).
pub fn token_of(slot: u32, number: u32) -> u32 {
    TOKEN | (slot << 16) | number
}

/// The token of this PC's own next create.
pub fn next_own(slot: u32) -> u32 {
    numbered(slot, STATE.token_seq.get().wrapping_add(1))
}

/// The token of `slot`'s `count`th create of the session: the numbers go round.
fn numbered(slot: u32, count: u32) -> u32 {
    token_of(slot, count.wrapping_sub(1) % NUMBERS + 1)
}

/// The number of `slot`'s last create that ran, 0 none kept.
fn last_ran(slot: u32) -> u32 {
    let (kept, next) = (STATE.map_count.get() as usize, STATE.map_next.get() as usize);
    (1..=kept)
        .map(|back| STATE.map.at((next + TOKENS - back) % TOKENS).token)
        .find(|&token| token & !NUMBERS == token_of(slot, 0))
        .map_or(0, |token| token & NUMBERS)
}

/// The token of a create `slot`'s PC makes for all: `made`, its number there, once it has run; else (0) the next.
pub fn theirs(slot: u32, made: u32) -> u32 {
    if made == 0 { next_theirs(slot) } else { numbered(slot, made) }
}

/// While `slot`'s PC gives an answer for all (gate.ui_replay_mute): the token its same create gets there, as far as it
/// can be told here: the number behind its last one that ran, or behind the one guessed a moment ago.
pub fn next_theirs(slot: u32) -> u32 {
    theirs_at(slot, c_api::issued())
}

/// `next_theirs` at step `now`.
fn theirs_at(slot: u32, now: u64) -> u32 {
    let ran = last_ran(slot);
    let (of, guessed, step) = STATE.guess.get();
    let fresh = of == slot && guessed > ran && now.wrapping_sub(step) <= GUESS_STEPS;
    let number = if fresh { guessed } else { ran } % NUMBERS + 1;
    STATE.guess.set((slot, number, now));
    token_of(slot, number)
}

/// Keeps a token's X4 ID in the ring, the oldest one going (uifac_map_put).
pub fn put(kind: u32, token: u32, id: i32) {
    let next = STATE.map_next.get();
    STATE.map.set_at(next as usize, Mapping { token, id, kind: kind as u8, pad: [0; 3] });
    STATE.map_next.set((next + 1) % TOKENS as u32);
    if STATE.map_count.get() < TOKENS as u32 {
        STATE.map_count.bump();
    }
    STATE.tokens_mapped.fetch_add(1, SeqCst);
}

/// X4's ID of a token of `kind`, the first kept (uifac_map_find).
pub fn find(kind: u32, token: u32) -> Option<i32> {
    for i in 0..STATE.map_count.get() as usize {
        let entry = STATE.map.at(i);
        if entry.token == token && u32::from(entry.kind) == kind {
            return Some(entry.id);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A silent PC names the answerer's next creates, also two in one step, and goes on from what ran.
    #[test]
    fn the_answerers_next_number() {
        STATE.map_count.set(0);
        STATE.map_next.set(0);
        STATE.guess.set((0, 0, 0));
        assert_eq!(theirs_at(1, 100), 0x7f01_0001);
        assert_eq!(theirs_at(1, 100), 0x7f01_0002);
        put(1, 0x7f01_0001, 7);
        put(1, 0x7f02_0009, 8);
        assert_eq!(theirs_at(1, 101), 0x7f01_0003);
        assert_eq!(theirs_at(2, 101), 0x7f02_000a);
        put(1, 0x7f01_0005, 9);
        assert_eq!(theirs_at(1, 102), 0x7f01_0006);
        // A guess whose create never ran is forgotten.
        assert_eq!(theirs_at(1, 102 + GUESS_STEPS), 0x7f01_0007);
        assert_eq!(theirs_at(1, 103 + 2 * GUESS_STEPS), 0x7f01_0006);
        // An answer that has run says which it made; the numbers go round.
        assert_eq!((theirs(2, 3), theirs(2, 4)), (0x7f02_0003, 0x7f02_0004));
        assert_eq!((theirs(2, NUMBERS), theirs(2, NUMBERS + 1)), (0x7f02_ffff, 0x7f02_0001));
        STATE.map_count.set(0);
        STATE.map_next.set(0);
        STATE.guess.set((0, 0, 0));
    }
}
