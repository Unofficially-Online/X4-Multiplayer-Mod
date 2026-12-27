//! The picture table's lookups: whether the module acts now, a cutscene in the manager's list, whether two
//! pictures share a monitor, whether this client shows an owner's, an entry still valid, its running cutscene.
use core::sync::atomic::Ordering::SeqCst;

use x4::data::{cutscene, cutscene_descriptor, cutscene_manager, notification_manager, std_list, std_string};
use x4::{Address, gate, image};

use super::c_api;
use super::state::STATE;
use super::types::{INLINE_CAPACITY, KEY_BYTES, LIST_STEPS, Picture};

/// This module acts now: armed, a session running, on the frame thread (C: mdv_live).
pub fn live() -> bool {
    STATE.armed.get() != 0 && gate::active() && gate::on_frame_thread()
}

/// X4's cutscene manager in the module's image; None when the read fails (C's read of X4B(mdv_base, MDV_MANAGER)).
pub fn manager() -> Option<Address> {
    image::address_in(STATE.base.get(), cutscene_manager::global::INSTANCE.rva).read::<Address>()
}

/// X4's notification manager in the module's image; None when there is none.
pub fn notes() -> Option<Address> {
    image::address_in(STATE.base.get(), notification_manager::global::INSTANCE.rva)
        .read::<Address>()
        .filter(|notes| !notes.is_null())
}

/// The manager's listed cutscene that is `wanted`, or has the ID `id` when `wanted` is NULL; NULL: not listed (C:
/// mdv_find_listed).
pub fn find_listed(manager: Address, wanted: Address, id: i32) -> Address {
    if wanted.is_null() && id == 0 {
        return Address::NULL;
    }
    find_where(manager, |at| {
        if wanted.is_null() { at.offset(cutscene::ID).read::<i32>() == Some(id) } else { at == wanted }
    })
}

/// A key's characters with their count; None when it is empty, too long or cannot be read.
fn key_read(string: Address) -> Option<([u8; KEY_BYTES], usize)> {
    let size = usize::try_from(string.offset(std_string::SIZE).read::<u64>()?).ok()?;
    let capacity = string.offset(std_string::CAPACITY).read::<u64>()?;
    if size == 0 || size > KEY_BYTES {
        return None;
    }
    let at = if capacity <= INLINE_CAPACITY { string } else { string.read::<Address>()? };
    let mut key = [0; KEY_BYTES];
    at.read_into(&mut key[..size]).then_some((key, size))
}

/// The listed cutscene with the descriptor's key: X4's start refuses a second one of a key ("already playing"), by
/// this comparison (0x10f1500); NULL: none (C: mdv_find_key).
pub fn find_key(manager: Address, desc: Address) -> Address {
    match key_read(desc.offset(cutscene_descriptor::proposed::KEY)) {
        Some(key) => find_where(manager, |at| key_read(at.offset(cutscene::KEY)) == Some(key)),
        None => Address::NULL,
    }
}

/// The first cutscene of the manager's list that `matches`; NULL: none, or the list cannot be read.
fn find_where(manager: Address, matches: impl Fn(Address) -> bool) -> Address {
    let Some(sentinel) = manager.offset(cutscene_manager::CUTSCENES).read::<Address>() else {
        return Address::NULL;
    };
    if sentinel.is_null() {
        return Address::NULL;
    }
    let Some(mut node) = sentinel.read::<Address>() else {
        return Address::NULL;
    };
    let mut steps = 0;
    while !node.is_null() && node != sentinel && steps < LIST_STEPS {
        let Some(at) = node.offset(std_list::proposed::NODE_VALUE).read::<Address>() else {
            return Address::NULL;
        };
        if !at.is_null() && matches(at) {
            return at;
        }
        let Some(next) = node.read::<Address>() else {
            return Address::NULL;
        };
        node = next;
        steps += 1;
    }
    Address::NULL
}

/// The manager lists this cutscene (C: mdv_listed).
pub fn listed(manager: Address, wanted: Address) -> bool {
    !wanted.is_null() && !find_listed(manager, wanted, 0).is_null()
}

/// Two pictures share a monitor when one of them is everybody's or both are one player's (C: mdv_shares).
pub fn shares(a: u32, b: u32) -> bool {
    a == 0 || b == 0 || a == b
}

/// This client's monitor shows a picture of this owner (0: everybody's) (C: mdv_shown_here).
pub fn shown_here(owner: u32) -> bool {
    owner == 0 || owner == c_api::own_slot()
}

/// The entry while its notification is still the one it was made for; one that is gone leaves the table (C:
/// mdv_valid).
pub fn valid(picture: &Picture) -> Option<&Picture> {
    if picture.used.get() == 0 {
        return None;
    }
    if c_api::find(picture.id.get()) == picture.note.get() {
        return Some(picture);
    }
    STATE.gone.fetch_add(1, SeqCst);
    picture.clear();
    None
}

/// The cutscene the entry started while it runs (in the manager's list); else 0 (C: mdv_running).
pub fn running(picture: &Picture) -> i32 {
    let id = picture.cutscene.get();
    if id == 0 {
        return 0;
    }
    match manager() {
        Some(manager) if !manager.is_null() => {
            if find_listed(manager, Address::NULL, id).is_null() {
                0
            } else {
                id
            }
        }
        _ => 0,
    }
}

/// Set the speech picture switch and report its new value.
pub fn line_set(on: i32) -> i32 {
    let enabled = i32::from(on != 0);
    STATE.line_on.set(enabled);
    enabled
}

/// Only a newer live entry sharing this player's monitor can replace the candidate.
fn candidate(owner: u32, other: u32, seq: u32, best: u32, id: i32) -> bool {
    shares(owner, other) && seq > best && id != 0
}

/// Keep UI-owned cutscenes. Otherwise choose the requesting player's newest running call,
/// including shared calls. A missing match leaves this line without a picture.
pub fn line_picture(manager: Address, owner: u32, now: Address) -> Address {
    if !now.is_null()
        && listed(manager, now)
        && let Some(id) = now.offset(cutscene::ID).read::<i32>()
        && id != 0
        && !STATE.pictures.iter().any(|p| p.used.get() != 0 && p.cutscene.get() == id)
    {
        return now;
    }
    let (mut best, mut seq) = (Address::NULL, 0);
    for picture in &STATE.pictures {
        if picture.used.get() == 0
            || !candidate(owner, picture.owner.get(), picture.seq.get(), seq, picture.cutscene.get())
        {
            continue;
        }
        let at = find_listed(manager, Address::NULL, picture.cutscene.get());
        if !at.is_null() {
            best = at;
            seq = picture.seq.get();
        }
    }
    best
}

#[cfg(test)]
mod line_tests {
    use super::candidate;

    /// Check that only newer pictures from this player or a shared call can replace the current one.
    #[test]
    fn overlapping_calls_respect_owner_and_sequence() {
        assert!(candidate(3, 3, 2, 1, 7));
        assert!(candidate(8, 0, 2, 1, 7));
        assert!(!candidate(3, 1, 3, 2, 7));
        assert!(!candidate(3, 3, 2, 2, 7));
        assert!(!candidate(3, 3, 3, 2, 0));
    }
}
