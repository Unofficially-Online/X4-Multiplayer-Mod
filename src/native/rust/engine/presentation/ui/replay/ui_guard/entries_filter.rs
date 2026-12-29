//! Which table entries the guard decides and installs: an armed group's entries no armed replay family captures
//! below the entry, and every claimed entry.
use super::c_api;
use super::state::STATE;
use super::types::{GROUP_READS, MAX};

/// The group (a bit number) is armed (C's uiguard_selected of an entry of that group). X4's readers change nothing:
/// only a claim installs them, and what it leaves runs.
pub fn is_group_armed(group: u32) -> bool {
    group != GROUP_READS && (STATE.groups.get() >> group) & 1 != 0
}

/// Entry `index`'s group is armed (uiguard_selected(&uiguard_tab[index])).
pub fn is_selected(index: u32) -> bool {
    is_group_armed(c_api::entry_group(index))
}

/// Entry `index` is installed: selected and no armed replay family captures it below the entry; or claimed
/// (uiguard_wanted).
pub fn is_wanted(index: u32) -> bool {
    (is_selected(index) && c_api::families() & c_api::entry_covered(index) == 0)
        || ((index as usize) < MAX && STATE.claimed.at(index as usize) != 0)
}
