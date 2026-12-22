//! The saver's packing of the seats' flags, the players' own words and the controllers' words that a load does not
//! restore (pilot_state's seat_flags, pk_fields and pctl blobs).
use x4::Address;
use x4::data;

use super::c_api;
use super::state::STATE;
use super::types::{
    OFD_MAX, OFD_MEMORY, OFD_NODE_EXPIRY, OFD_NODE_ID, OFD_NODE_LEFT, OFD_NODE_PARENT, OFD_NODE_RIGHT,
    OFD_TREE, OFD_TREE_COUNT, OFD_TREE_LEFTMOST, OFD_TREE_ROOT, OfdEntry, PCTL_WORDS, PK_WORDS,
    SEAT_FLAG_BYTES, SLOTS,
};

/// P_k's own fields the resume's rebuild (vps_make) starts at their defaults: a word with a flag inside, and two
/// times (-1.0 on a new player); C's pjoin_pk_offsets.
pub const PK_OFFSETS: [usize; PK_WORDS] =
    [data::player::WORD_6A08, data::player::TIME_6E48, data::player::TIME_6E50];

/// Slot k's seat flags from pilot_slots: authority, assist[2], agent_mode, no_highway, throttle, length
/// (pjoin_seat_pack).
pub fn seat_pack(k: u32) {
    let flags = &mut STATE.seat_flags.bytes_mut()[k as usize * SEAT_FLAG_BYTES..][..SEAT_FLAG_BYTES];
    flags.fill(0);
    flags[0] = c_api::slot_authority(k);
    flags[1] = c_api::slot_assist(k, 0);
    flags[2] = c_api::slot_assist(k, 1);
    flags[3] = c_api::slot_agent_mode(k);
    flags[4] = c_api::slot_no_highway(k);
    flags[5..9].copy_from_slice(&c_api::slot_throttle_bits(k).to_le_bytes());
    flags[9..13].copy_from_slice(&c_api::slot_length(k).to_le_bytes());
}

/// Each slot's three P_k words, read from the live player; 0 for a word that cannot be read (pjoin_pk_pack).
pub fn pk_pack() {
    let fields = STATE.pk_fields.bytes_mut();
    fields.fill(0);
    for k in 2..=SLOTS as u32 {
        let mut i = 0;
        while !c_api::slot_player(k).is_null() && i < PK_WORDS {
            let at = (k as usize * PK_WORDS + i) * 8;
            if !c_api::slot_player(k).offset(PK_OFFSETS[i]).read_into(&mut fields[at..at + 8]) {
                fields[at..at + 8].fill(0);
            }
            i += 1;
        }
    }
}

/// Slot k's PlayerController: slot 1 X4's own (pilot_native's), slot k pilot_slots' (pjoin_pctl_of).
pub fn pctl_of(k: u32) -> Address {
    if k == 1 {
        c_api::native_controller()
    } else if k as usize <= SLOTS {
        c_api::slot_controller(k)
    } else {
        Address::NULL
    }
}

/// Each slot controller's words of the offsets table, [k][0] = 1 when carried; a slot whose controller is absent
/// or unreadable carries nothing (pjoin_pctl_pack).
pub fn pctl_pack() {
    let words = STATE.pctl.bytes_mut();
    words.fill(0);
    for k in 1..=SLOTS as u32 {
        let row = k as usize * (PCTL_WORDS + 1);
        let controller = pctl_of(k);
        let mut ok = !controller.is_null();
        let mut i = 0;
        while ok && i < PCTL_WORDS {
            let at = (row + i + 1) * 8;
            let offset = usize::from(c_api::pctl_offset(i as u32));
            ok = controller.offset(offset).read_into(&mut words[at..at + 8]);
            i += 1;
        }
        if ok {
            super::word_set(words, row, 1);
        } else {
            words[row * 8..(row + PCTL_WORDS + 1) * 8].fill(0);
        }
    }
}

/// Walk a guest player's OFD_MEMORY RB-tree in-order into `out`, returning `Some(got)` or `None` on corrupt/overflow
/// tree (zero entries when sentinel is absent or tree is empty).
fn read_ofd_tree_with(
    tree_addr: usize,
    out: &mut [OfdEntry],
    read_u64: impl Fn(usize) -> Option<u64>,
) -> Option<u32> {
    let Some(self_ptr) = read_u64(tree_addr) else {
        return Some(0);
    };
    if self_ptr as usize != tree_addr {
        return Some(0);
    }
    let (Some(root), Some(leftmost), Some(count)) = (
        read_u64(tree_addr + OFD_TREE_ROOT),
        read_u64(tree_addr + OFD_TREE_LEFTMOST),
        read_u64(tree_addr + OFD_TREE_COUNT),
    ) else {
        return Some(0);
    };
    if count == 0 || root == 0 || leftmost as usize == tree_addr {
        return Some(0);
    }
    if count as usize > out.len() {
        return None;
    }
    let mut cur = leftmost as usize;
    let mut visited = 0u64;
    let mut got = 0usize;
    let mut steps = 0u32;
    let max_steps = (count as u32).saturating_mul(4).saturating_add(64);
    while cur != 0 && cur != tree_addr && visited < count && steps < max_steps {
        let id = read_u64(cur + OFD_NODE_ID)?;
        let expiry_bits = read_u64(cur + OFD_NODE_EXPIRY)?;
        let right = read_u64(cur + OFD_NODE_RIGHT)? as usize;
        if id != 0 {
            out[got] = OfdEntry { id, expiry_bits };
            got += 1;
        }
        visited += 1;
        if right != 0 {
            cur = right;
            while steps < max_steps {
                steps += 1;
                let Some(left) = read_u64(cur + OFD_NODE_LEFT) else {
                    break;
                };
                if left == 0 {
                    break;
                }
                cur = left as usize;
            }
        } else {
            let mut p = read_u64(cur + OFD_NODE_PARENT)? as usize;
            while p != 0 && p != tree_addr && steps < max_steps {
                steps += 1;
                let p_left = read_u64(p + OFD_NODE_LEFT)? as usize;
                if p_left == cur {
                    break;
                }
                cur = p;
                p = read_u64(p + OFD_NODE_PARENT)? as usize;
            }
            cur = p;
        }
    }
    if visited != count || cur != tree_addr {
        return None;
    }
    Some(got as u32)
}

/// Each guest slot's OFD_MEMORY RB-tree packed for `pilot_state` (pjoin_ofd_pack).
pub fn ofd_pack() -> bool {
    STATE.ofd_count.fill(0);
    for k in 2..=SLOTS as u32 {
        if (c_api::slot_mask() >> (k - 1)) & 1 == 0 {
            continue;
        }
        let player = c_api::slot_player(k);
        if player.is_null() {
            continue;
        }
        let tree = player.offset(OFD_MEMORY + OFD_TREE).value();
        let got = STATE.ofd.with_mut(|rows| {
            read_ofd_tree_with(tree, &mut rows[k as usize][..OFD_MAX], |addr| {
                Address::new(addr).read::<u64>()
            })
        });
        let Some(got) = got else {
            return false;
        };
        STATE.ofd_count.set_at(k as usize, got);
    }
    true
}

#[cfg(test)]
mod tests {
    use super::{
        OFD_NODE_EXPIRY, OFD_NODE_ID, OFD_NODE_LEFT, OFD_NODE_PARENT, OFD_NODE_RIGHT, OFD_TREE_COUNT,
        OFD_TREE_LEFTMOST, OFD_TREE_ROOT, OfdEntry, read_ofd_tree_with,
    };

    fn write_u64(buf: &mut [u8], off: usize, v: u64) {
        buf[off..off + 8].copy_from_slice(&v.to_le_bytes());
    }

    fn reader(mem: &[u8]) -> impl Fn(usize) -> Option<u64> + '_ {
        move |addr| {
            let slice = mem.get(addr..addr + 8)?;
            Some(u64::from_le_bytes(slice.try_into().ok()?))
        }
    }

    /// Walks an X4-layout OFD_MEMORY RB-tree in ascending key order, preserving exact IEEE-754 expiry bits.
    #[test]
    fn read_ofd_tree_walks_balanced_rbtree_and_handles_edge_cases() {
        let mut mem = [0u8; 0x200];
        let tree = 0x10usize;
        let n0 = 0x60usize; // key 200 (root)
        let n1 = 0x90usize; // key 100 (left of 200)
        let n2 = 0xc0usize; // key 300 (right of 200)
        let n3 = 0xf0usize; // key 250 (left of 300)

        // Sentinel not initialized (self != tree): returns 0 safely (e.g. small test player buffer).
        let mut out = [OfdEntry::ZERO; 8];
        assert_eq!(read_ofd_tree_with(tree, &mut out, reader(&mem)), Some(0));

        // Empty initialized tree (self == tree, root == 0, leftmost == tree, count == 0).
        write_u64(&mut mem, tree, tree as u64);
        write_u64(&mut mem, tree + OFD_TREE_ROOT, 0);
        write_u64(&mut mem, tree + OFD_TREE_LEFTMOST, tree as u64);
        write_u64(&mut mem, tree + OFD_TREE_COUNT, 0);
        assert_eq!(read_ofd_tree_with(tree, &mut out, reader(&mem)), Some(0));

        // Populate 4-node RB-tree: root=200 -> left=100, right=300 -> left=250.
        let e100 = 123.45_f64.to_bits();
        let e200 = 234.56_f64.to_bits();
        let e250 = 345.67_f64.to_bits();
        let e300 = 456.78_f64.to_bits();

        write_u64(&mut mem, tree + OFD_TREE_ROOT, n0 as u64);
        write_u64(&mut mem, tree + OFD_TREE_LEFTMOST, n1 as u64);
        write_u64(&mut mem, tree + OFD_TREE_COUNT, 4);

        // node 0: root (200)
        write_u64(&mut mem, n0 + OFD_NODE_PARENT, tree as u64);
        write_u64(&mut mem, n0 + OFD_NODE_LEFT, n1 as u64);
        write_u64(&mut mem, n0 + OFD_NODE_RIGHT, n2 as u64);
        write_u64(&mut mem, n0 + OFD_NODE_ID, 0x200);
        write_u64(&mut mem, n0 + OFD_NODE_EXPIRY, e200);

        // node 1: left child (100)
        write_u64(&mut mem, n1 + OFD_NODE_PARENT, n0 as u64);
        write_u64(&mut mem, n1 + OFD_NODE_ID, 0x100);
        write_u64(&mut mem, n1 + OFD_NODE_EXPIRY, e100);

        // node 2: right child (300)
        write_u64(&mut mem, n2 + OFD_NODE_PARENT, n0 as u64);
        write_u64(&mut mem, n2 + OFD_NODE_LEFT, n3 as u64);
        write_u64(&mut mem, n2 + OFD_NODE_ID, 0x300);
        write_u64(&mut mem, n2 + OFD_NODE_EXPIRY, e300);

        // node 3: left of 300 (250)
        write_u64(&mut mem, n3 + OFD_NODE_PARENT, n2 as u64);
        write_u64(&mut mem, n3 + OFD_NODE_ID, 0x250);
        write_u64(&mut mem, n3 + OFD_NODE_EXPIRY, e250);

        assert_eq!(read_ofd_tree_with(tree, &mut out, reader(&mem)), Some(4));
        assert_eq!(
            &out[..4],
            &[
                OfdEntry { id: 0x100, expiry_bits: e100 },
                OfdEntry { id: 0x200, expiry_bits: e200 },
                OfdEntry { id: 0x250, expiry_bits: e250 },
                OfdEntry { id: 0x300, expiry_bits: e300 },
            ]
        );

        // Capacity overflow refuses (never silently truncates).
        let mut tiny = [OfdEntry::ZERO; 2];
        assert_eq!(read_ofd_tree_with(tree, &mut tiny, reader(&mem)), None);
    }
}
