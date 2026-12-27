//! X4's sorted maps, read in the order of their keys.
use x4::Address;
use x4::data::faction_tree_node as node;

/// Levels of a map, at most: enough for millions of entries.
const LEVELS: usize = 48;

/// The first answer `ask` gives for a node of the map whose anchor is at `anchor`, in the order of the keys. Every read is
/// guarded: a map that changes under us ends early.
pub(in crate::players) fn find<T>(anchor: Address, mut ask: impl FnMut(Address) -> Option<T>) -> Option<T> {
    let link = |at: Address, side: usize| at.offset(side).read::<Address>().unwrap_or(Address::NULL);
    let mut above = [Address::NULL; LEVELS];
    let mut depth = 0;
    let mut at = link(anchor, node::proposed::LEFT);
    while !at.is_null() || depth != 0 {
        while !at.is_null() {
            *above.get_mut(depth)? = at;
            depth += 1;
            at = link(at, node::proposed::LEFT);
        }
        depth -= 1;
        if let Some(answer) = ask(above[depth]) {
            return Some(answer);
        }
        at = link(above[depth], node::proposed::RIGHT);
    }
    None
}
