//! A cue reference from the wire resolved on this PC: the same cue, gone here, or another cue under that ID.
use super::checks_compute::compute_check;
use super::cues_find::cue;
use super::names_compute::Name;
use super::names_find;
use super::types::REF;

/// What a reference names on this PC.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Resolved {
    /// This client names the same cue (C's 1).
    Same,
    /// No cue under that ID here: the same everywhere (C's 0).
    Gone,
    /// Another cue under that ID: the session stops (C's -1).
    Mismatch,
}

impl Resolved {
    /// C's answer: 1, 0 or -1.
    pub fn as_c(self) -> i32 {
        match self {
            Resolved::Same => 1,
            Resolved::Gone => 0,
            Resolved::Mismatch => -1,
        }
    }
}

/// The reference's ID into `id` (always written) and what it names here (uimis_resolve). With dynamic sector loading
/// the ID is this PC's own cue of that name.
pub fn resolve_reference(input: &[u8; REF], id: &mut u64) -> Resolved {
    let mut id_bytes = [0u8; 8];
    id_bytes.copy_from_slice(&input[..8]);
    let mut check_bytes = [0u8; 4];
    check_bytes.copy_from_slice(&input[8..]);
    *id = u64::from_le_bytes(id_bytes);
    let check = u32::from_le_bytes(check_bytes);
    if names_find::on() {
        *id = names_find::own_id(Name { key: *id, alike: check });
        return if *id == 0 { Resolved::Gone } else { Resolved::Same };
    }
    let found = cue(*id);
    if found.is_null() {
        return Resolved::Gone;
    }
    if compute_check(found, *id) == check {
        Resolved::Same
    } else if crate::core::net::adaptive::replays() {
        Resolved::Gone // a journal replay on another build (test only): its cues have other IDs
    } else {
        Resolved::Mismatch
    }
}
