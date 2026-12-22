//! X4's mission and conversation managers, read only: the manager a global points to, a vector's entry count,
//! the conversation's state.
use x4::{Address, data, image};

use super::c_api;
use super::types::RAW_OFFERS_MAX;

/// The manager the image global at `rva` points to, NULL when unreadable (uimis_manager).
pub fn read_manager(rva: u32) -> Address {
    image::address_in(c_api::image_base(), rva).read::<Address>().unwrap_or(Address::NULL)
}

/// The number of entries of the vector (begin, end) at `manager` + `at`, -1 when unreadable or not a whole
/// number of `size`-byte entries (uimis_count; C's `long`).
pub fn read_count(manager: Address, at: usize, size: u32) -> i32 {
    let mut bounds = [0usize; 2];
    if manager.is_null() || !manager.offset(at).read_slice(&mut bounds) {
        return -1;
    }
    let [begin, end] = bounds;
    let size = size as usize;
    if end < begin || (end - begin) % size != 0 {
        return -1;
    }
    ((end - begin) / size) as i32
}

/// The conversation manager's state into `state` (-1 when unreadable) and whether it holds a conversation into
/// `current`; false when unreadable (uimis_conv_state).
pub fn read_conversation(state: &mut i32, current: &mut i32) -> bool {
    let manager = read_manager(data::conversation_manager::global::INSTANCE.rva);
    *state = -1;
    *current = 0;
    if manager.is_null() {
        return false;
    }
    match manager.offset(data::conversation_manager::STATE).read::<i32>() {
        Some(value) => *state = value,
        None => return false,
    }
    let Some(conversation) = manager.offset(data::conversation_manager::CURRENT).read::<usize>() else {
        return false;
    };
    *current = i32::from(conversation != 0);
    true
}

/// Every non-zero offer ID directly in X4's mission manager vector (UIMIS_MISSION_MANAGER + UIMIS_OFFERS),
/// unfiltered by player/scope/discovery (uimis_raw_offers). Returns count written or -1 when unreadable/invalid.
fn read_raw_offers_with(manager: usize, out: &mut [u64], read_u64: impl Fn(usize) -> Option<u64>) -> i32 {
    if manager == 0 {
        return -1;
    }
    let off = manager + data::mission_manager::OFFERS;
    let (Some(begin), Some(end)) = (read_u64(off), read_u64(off + 8)) else {
        return -1;
    };
    let begin = begin as usize;
    let end = end as usize;
    let size = data::mission_offer::proposed::SIZE as usize;
    if end < begin || (end - begin) % size != 0 {
        return -1;
    }
    let n = (end - begin) / size;
    if n == 0 {
        return 0;
    }
    if begin == 0 || n > RAW_OFFERS_MAX {
        return -1;
    }
    let mut got = 0usize;
    for i in 0..n {
        let Some(id) = read_u64(begin + i * size) else {
            return -1;
        };
        if id != 0 && got < out.len() {
            out[got] = id;
            got += 1;
        }
    }
    got as i32
}

/// Read raw offer IDs from the live mission manager global (uimis_raw_offers).
pub fn read_raw_offers(out: &mut [u64]) -> i32 {
    let manager = read_manager(data::mission_manager::global::INSTANCE.rva).value();
    read_raw_offers_with(manager, out, |addr| Address::new(addr).read::<u64>())
}

#[cfg(test)]
mod tests {
    use x4::data;

    use super::read_raw_offers_with;

    #[test]
    fn read_raw_offers_enumerates_all_nonzero_entries_unfiltered() {
        const SIZE: usize = data::mission_offer::proposed::SIZE as usize;
        const MGR: usize = 0x100;
        const LIST: usize = 0x200;
        let mut mem = [0u8; LIST + SIZE * 4];
        // Entry 0: id 31, flag 0; Entry 1: id 0 (empty, skipped); Entry 2: id 44, +0x2e0 flag 1 (still returned);
        // Entry 3: id 55, flag 0.
        mem[LIST..LIST + 8].copy_from_slice(&31u64.to_le_bytes());
        mem[LIST + 2 * SIZE..LIST + 2 * SIZE + 8].copy_from_slice(&44u64.to_le_bytes());
        mem[LIST + 2 * SIZE + 0x2e0] = 1;
        mem[LIST + 3 * SIZE..LIST + 3 * SIZE + 8].copy_from_slice(&55u64.to_le_bytes());

        let off = MGR + data::mission_manager::OFFERS;
        mem[off..off + 8].copy_from_slice(&(LIST as u64).to_le_bytes());
        mem[off + 8..off + 16].copy_from_slice(&((LIST + SIZE * 4) as u64).to_le_bytes());

        fn read_mem(buf: &[u8]) -> impl Fn(usize) -> Option<u64> + '_ {
            move |addr: usize| -> Option<u64> {
                let s = buf.get(addr..addr + 8)?;
                Some(u64::from_le_bytes(s.try_into().ok()?))
            }
        }

        let mut out = [0u64; 8];
        assert_eq!(read_raw_offers_with(MGR, &mut out, read_mem(&mem)), 3);
        assert_eq!(&out[..3], &[31, 44, 55]);

        // Cap respected.
        let mut capped = [0u64; 2];
        assert_eq!(read_raw_offers_with(MGR, &mut capped, read_mem(&mem)), 2);
        assert_eq!(&capped, &[31, 44]);

        // Empty vector (begin == end == 0) returns 0.
        mem[off..off + 16].fill(0);
        assert_eq!(read_raw_offers_with(MGR, &mut out, read_mem(&mem)), 0);

        // Misaligned end or null manager returns -1.
        mem[off..off + 8].copy_from_slice(&(LIST as u64).to_le_bytes());
        mem[off + 8..off + 16].copy_from_slice(&((LIST + 5) as u64).to_le_bytes());
        assert_eq!(read_raw_offers_with(MGR, &mut out, read_mem(&mem)), -1);
        assert_eq!(read_raw_offers_with(0, &mut out, read_mem(&mem)), -1);
    }
}
