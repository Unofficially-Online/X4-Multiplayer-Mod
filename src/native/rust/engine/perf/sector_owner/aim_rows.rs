//! WHAT A PLAYER'S GUN AIMS WITH WHILE IT IS LOCKED ON A TARGET, for the log of a test (check=true). Nothing is done about it.
//! MEASURED why (row 561, fightin1-0595w10-1, both whole logs): three minutes into a game the pilots' part went apart by
//! `PFIRE_1` alone, in 2,229 and in every step from there on. Trigger, last shot and magazine of all guns were alike, so it was an
//! aim. Player 2's guns were locked on a wreck that had just been shot, and the wreck stood at the same place on both PCs to the
//! last bit, in 2,241. No row said what the aim was made of.
//!
//! X4 works such an aim out from where the target and the gun are in the gun's zone and how fast each is (READING, 0x7e7460). All
//! four it takes from the copies for the picture, of which there are two, written by turns. So for the first gun of each player
//! who is locked on something there is a row a step, `SECTOR_OWNER_AIM`: the slot; `at`, the key of the target, 1 behind it when
//! that is a wreck, and how near somebody is to it and to the gun; then twice three numbers of each, by the copy and as the
//! simulation has it: `t` and `tv`, where the target is and how fast, `g` and `gv`, the same of the gun; and `to`, the point X4
//! gave. The bits of the numbers, so that two logs can be held side by side.
use x4::data::{component, thread_state};
use x4::{Address, gate, tls};

use super::attention::{here, runtime_of};
use super::just_put::{self, Aligned};
use super::{asks, leave, undone, wrote};

/// X4 has just given the first gun of slot `slot`, `gun`, the point `to` to aim at in `space`, for the live `target` (None: none).
pub(crate) fn note(slot: u32, gun: Address, target: Address, space: Address, to: Option<[f32; 3]>) {
    if !asks::wanted() {
        return;
    }
    let Some(now) = tls::block_load::<f64>(thread_state::GAME_TIME) else { return };
    let of = |thing: Address| {
        [just_put::places(thing, space, now), just_put::speeds(thing, space, now)].map(|own| own.map(|it| it.spot()))
    };
    let all = [of(target), of(gun)];
    wrote::write(|row| {
        row.append_text("SECTOR_OWNER_AIM").u64("tick", gate::tick()).uint("slot", slot).key("at");
        row.append_hex_u64(leave::key_by_all(runtime_of(target)).unwrap_or(0)).append_text("/");
        row.append_uint(undone::is_wreck(target).into());
        for thing in [target, gun] {
            row.append_text("/").append_int(here(thing));
        }
        for (names, own) in [["t", "tv"], ["g", "gv"]].into_iter().zip(&all) {
            for (name, two) in names.into_iter().zip(own) {
                row.key(name);
                two.iter().enumerate().for_each(|(i, spot)| bits(row, i, spot));
            }
        }
        row.key("to");
        bits(row, 0, &to.unwrap_or_default());
        true
    });
}

/// The bits of `spot` in the row, the `i`-th of some.
fn bits(row: &mut x4::Row<'_>, i: usize, spot: &[f32; 3]) {
    for (n, own) in spot.iter().enumerate() {
        row.append_text(if n > 0 { "." } else if i > 0 { "/" } else { "" }).append_hex_u64(own.to_bits().into());
    }
}
