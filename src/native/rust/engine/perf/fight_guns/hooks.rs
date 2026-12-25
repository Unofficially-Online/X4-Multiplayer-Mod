//! C's struct `fight_guns` (core/gate/fight_guns.h): where the hooks that are C ask us, and one function of theirs.
use x4::{Address, gate};

/// `weapon(object) -> listed`.
pub(super) const WEAPON: usize = 0;
/// `bullet(object) -> listed`.
pub(super) const BULLET: usize = 8;
/// `animation()`.
pub(super) const ANIMATION: usize = 16;
/// `casting() -> bool`.
pub(super) const CASTING: usize = 24;
/// `ray(system, origin, ray, tail, hit)`.
pub(super) const RAY: usize = 32;
/// C's `claims(bullet, system, origin, ray, tail)`.
pub(super) const CLAIMS: usize = 40;

/// Frame thread, between two steps: field `at` = this function (0: none).
pub(super) fn set(at: usize, function: usize) {
    gate::fight_guns().offset(at).store_plain(function);
}

/// Field `at`.
pub(super) fn get(at: usize) -> Address {
    gate::fight_guns().offset(at).load_plain()
}
