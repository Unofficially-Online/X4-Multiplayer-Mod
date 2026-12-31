//! The last answers, kept in memory (frame thread): a desync writes those around its first unlike step to the log.
use x4::c::c_char;
use x4::{Cell, Row, gate};

use crate::determinism::scripts::md::script_rng;

/// How many are kept: about two are given a step, in the thick of a big fight about twenty.
const ROWS: u64 = 8192;
/// Of a script's name.
pub(super) const NAME: usize = 40;

/// One answer.
#[derive(Clone, Copy)]
pub(super) struct Said {
    /// Its step; `keep` fills it, as the name.
    pub(super) tick: u64,
    /// Which one (`told`).
    pub(super) kind: u8,
    /// Who asked; 0: whose script it was.
    pub(super) owner: u64,
    /// Of whom.
    pub(super) target: u64,
    /// How that one was.
    pub(super) state: u64,
    /// What it hangs on.
    pub(super) target_in: u64,
    /// What the asker hangs on.
    pub(super) owner_in: u64,
    /// The script that asked.
    pub(super) name: [c_char; NAME],
}

impl Said {
    /// Nothing said yet.
    pub(super) const NONE: Self =
        Self { tick: 0, kind: 0, owner: 0, target: 0, state: 0, target_in: 0, owner_in: 0, name: [0; NAME] };
}

/// The answers, number `n` (from 1) at `(n - 1) % ROWS`.
static KEPT: [Cell<Said>; ROWS as usize] = [const { Cell::new(Said::NONE) }; ROWS as usize];
/// How many there were in this session.
static COUNT: Cell<u64> = Cell::new(0);

/// A new session.
pub(super) fn forget() {
    COUNT.set(0);
}

/// How many there were.
pub(super) fn count() -> u64 {
    COUNT.get()
}

/// One more answer, given in this step to the script that runs.
pub(super) fn keep(mut said: Said) {
    said.tick = gate::tick();
    if let Some((owner, name)) = script_rng::running_as() {
        said.name = core::array::from_fn(|n| name[n]);
        if said.owner == 0 {
            said.owner = owner;
        }
    }
    put(said);
}

/// `said` behind the others.
fn put(said: Said) {
    let count = COUNT.get();
    KEPT[(count % ROWS) as usize].set(said);
    COUNT.set(count + 1);
}

/// Answer number `n` as text; false: there is none, or it is no longer kept.
pub(super) fn write(n: u64, row: &mut Row<'_>) -> bool {
    let count = COUNT.get();
    if n == 0 || n > count || count - n >= ROWS {
        return false;
    }
    let said = KEPT[((n - 1) % ROWS) as usize].get();
    row.u64("tick", said.tick).uint("kind", u32::from(said.kind));
    row.hex64("owner", said.owner).hex64("target", said.target).hex64("state", said.state);
    row.hex64("target_in", said.target_in).hex64("owner_in", said.owner_in);
    let (name, length) = printable(&said.name);
    if length == 0 {
        row.text("name", "-");
    } else {
        row.chars("name", &name[..length]);
    }
    true
}

/// A name's bytes that can stand in a row, and how many.
pub(super) fn printable(name: &[c_char; NAME]) -> ([u8; NAME], usize) {
    let bytes = name.map(|c| if (33..127).contains(&(c as u8)) || c == 0 { c as u8 } else { b'_' });
    (bytes, bytes.iter().position(|&byte| byte == 0).unwrap_or(NAME))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Only answers that are still kept are written, and a name ends at its end.
    #[test]
    fn an_answer_is_written_while_it_is_kept() {
        forget();
        let mut out = [0u8; 512];
        assert!(!write(1, &mut Row::begin(&mut out)));
        for target in 1..=ROWS + 1 {
            put(Said { kind: 9, target, ..Said::NONE });
        }
        assert_eq!(count(), ROWS + 1);
        assert!(!write(1, &mut Row::begin(&mut out)));
        assert!(!write(ROWS + 2, &mut Row::begin(&mut out)));
        assert!(write(2, &mut Row::begin(&mut out)));
        assert!(write(ROWS + 1, &mut Row::begin(&mut out)));
        assert!(out.windows(23).any(|part| part == b"target=0000000000002001"));
        forget();
        let mut name = [0; NAME];
        name[..3].copy_from_slice(&[b'a' as c_char, b' ' as c_char, b'b' as c_char]);
        let (bytes, length) = printable(&name);
        assert_eq!(&bytes[..length], b"a_b");
    }
}
