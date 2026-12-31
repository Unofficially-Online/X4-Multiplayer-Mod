//! The number an answer names its question by on every PC. Without dynamic sector loading that is the notification's
//! number in the order of starts. With it a script near one player alone starts notifications the other PCs do not
//! have, and every later number would differ: the number is then made of when the notification started, in whose scope
//! and who calls.
use x4::Cell;
use x4::lockstep::mix;

use super::c_api;
use super::state::STATE;
use super::types::{PICTURES, Picture};

/// Each picture's number (its place in STATE.pictures), used with dynamic sector loading alone.
static NUMBERS: Cell<[u32; PICTURES]> = Cell::new([0; PICTURES]);

/// Whether the PCs may have started different notifications.
fn apart() -> bool {
    x4::perf_hooks::satt_mode() == 2
}

/// The number of a notification from its facts, unlike the `taken` ones: those of the same step, scope and caller.
fn number_of(time: f64, scope: u32, caller: u64, taken: &[u32]) -> u32 {
    let facts = mix(mix(time.to_bits() ^ u64::from(scope)) ^ caller);
    let mut nth = 0;
    loop {
        let number = mix(facts ^ nth) as u32 | 1;
        if !taken.contains(&number) {
            return number;
        }
        nth += 1;
    }
}

/// The picture that has just started gets its number; `caller`: who calls, when that was told (`questions_told`).
pub fn give(picture: &Picture, caller: Option<u64>) {
    let Some(at) = STATE.pictures.iter().position(|p| core::ptr::eq(p, picture)) else {
        return;
    };
    let mut taken = [0u32; PICTURES];
    for (i, own) in taken.iter_mut().enumerate() {
        if i != at && STATE.pictures[i].used.get() != 0 {
            *own = NUMBERS.at(i);
        }
    }
    let own = || super::x4_needs::actor(picture.note.get()).map_or(0, |id| c_api::portable_of(id));
    let caller = caller.unwrap_or_else(own);
    let time = c_api::now().unwrap_or(0.0);
    NUMBERS.set_at(at, number_of(time, u32::from(picture.scope.get()), caller, &taken));
}

/// A picture's number for the other PCs.
pub fn number(at: usize) -> u32 {
    if apart() { NUMBERS.at(at) } else { STATE.pictures[at].seq.get() }
}

/// The picture with this number, on this PC.
pub fn find(wanted: u32) -> Option<&'static Picture> {
    if wanted == 0 {
        return None;
    }
    (0..PICTURES)
        .find(|&at| STATE.pictures[at].used.get() != 0 && number(at) == wanted)
        .map(|at| &STATE.pictures[at])
}

/// Whether this PC still asks the question of that number.
pub fn asks(wanted: u32) -> bool {
    super::pictures_find::live()
        && find(wanted).and_then(super::pictures_find::valid).is_some_and(|picture| {
            picture.answered.get() == 0 && super::questions_find::interaction_id(picture) != 0
        })
}

#[cfg(test)]
mod tests {
    use super::number_of;

    /// The same on two PCs whatever each started before; another step, scope or caller is another number.
    #[test]
    fn a_number_does_not_count_notifications() {
        let own = number_of(5390.32, 2, 77, &[]);
        assert_eq!(own, number_of(5390.32, 2, 77, &[1, 3, 5]));
        assert_ne!(own, number_of(5390.35, 2, 77, &[]));
        assert_ne!(own, number_of(5390.32, 0, 77, &[]));
        assert_ne!(own, number_of(5390.32, 2, 78, &[]));
        assert_ne!(own, 0);
    }

    /// Two of one step, scope and caller are told apart by their order.
    #[test]
    fn twins_have_two_numbers() {
        let first = number_of(1.0, 2, 77, &[]);
        let second = number_of(1.0, 2, 77, &[first]);
        assert_ne!(first, second);
        assert_eq!(second, number_of(1.0, 2, 77, &[first, 9]));
    }
}
