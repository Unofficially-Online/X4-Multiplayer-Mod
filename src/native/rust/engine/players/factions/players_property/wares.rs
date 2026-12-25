//! X4's wares by a key that is the same on every PC: the low half of X4's own hash of the ware's ID.
use x4::data::{faction_tree_node as node, std_string, ware, ware_db, ware_tree_node};
use x4::{Address, image};

use super::tree;

/// The start of X4's hash.
const HASH_START: u32 = 0x811c_9dc5;
/// Its factor.
const HASH_FACTOR: u32 = 0x0100_0193;
/// The longest ID.
const ID: usize = 128;

/// X4's hash of an ID, its low half; never 0.
fn hash(id: &[u8]) -> u32 {
    // X4 takes the characters with their sign
    id.iter().fold(HASH_START, |hash, &c| hash.wrapping_mul(HASH_FACTOR) ^ i32::from(c as i8) as u32).max(1)
}

/// The key of the ware at `at`, None when it has no readable ID.
pub(in crate::players) fn key_of(at: Address) -> Option<u32> {
    let text = at.offset(ware::ID);
    let length = text.offset(std_string::SIZE).read::<usize>()?;
    let room = text.offset(std_string::CAPACITY).read::<usize>()?;
    let inline = room <= std_string::proposed::INLINE_CAPACITY as usize;
    let first = if inline { text } else { text.read::<Address>()? };
    let mut id = [0; ID];
    let id = id.get_mut(..length).filter(|id| !id.is_empty())?;
    first.read_into(id).then(|| hash(id))
}

/// The ware with key `key`.
pub(in crate::players) fn with_key(key: u32) -> Option<Address> {
    let wares = Address::new(image::read_global::<usize>(&ware_db::global::DATABASE).filter(|&at| at != 0)?);
    tree::find(wares.offset(ware_db::DATABASE_MAP), |at| {
        let full = at.offset(node::proposed::KEY).read::<u64>()?;
        if (full as u32).max(1) != key {
            return None;
        }
        at.offset(ware_tree_node::proposed::WARE).read::<Address>().filter(|ware| !ware.is_null())
    })
}

#[cfg(test)]
mod tests {
    use super::hash;

    /// The factor comes before the character, a character above 127 is negative, and no ID is 0.
    #[test]
    fn the_hash_is_x4s() {
        assert_eq!(hash(b""), HASH);
        assert_eq!(hash(b"a"), 0x811c_9dc5u32.wrapping_mul(0x0100_0193) ^ 0x61);
        assert_eq!(hash(&[0xff]), !0x811c_9dc5u32.wrapping_mul(0x0100_0193));
    }

    /// Nothing hashed.
    const HASH: u32 = 0x811c_9dc5;
}
