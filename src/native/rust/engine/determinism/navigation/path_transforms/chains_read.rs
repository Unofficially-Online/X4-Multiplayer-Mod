//! Portable keys and live chains: what a call's components are and how they hang together, by guarded reads.
use x4::Address;
use x4::data::{
    class_id, component, controller, flight_control_model, image, navigation_agent, navigation_controller,
    player_controller,
};
use x4::guard::{self, Filter};

use super::c_api;
use super::types::{DEPTH, PortableRef};

/// Links walked up for a keyed ancestor at most (C's `depth <= 8`).
const KEY_DEPTH: u32 = 8;
/// A reference's depth when no link had a key.
const NO_KEY_DEPTH: u32 = 0xff;
/// A controller vtable outside the image (C's 0xffffffffu).
const NO_RVA: u32 = u32::MAX;

/// What a's live chain up to b holds.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Chain {
    /// b is not an ancestor within DEPTH links (or a link was unreadable).
    NotAncestor,
    /// b is an ancestor and no link is an Agent's object.
    Ancestor,
    /// A link has a NavigationController (an Agent's object).
    Navigated,
}

/// A chain's first object without a NavigationController and its controller's vtable RVA.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChainObject {
    /// The first class-0x49 link without one, NULL none.
    pub object: Address,
    /// Its controller's vtable RVA (NO_RVA outside the image), 0 none.
    pub ctrl_vt: u32,
}

impl ChainObject {
    /// No object found.
    pub const NONE: Self = Self { object: Address::NULL, ctrl_vt: 0 };
}

/// The parent a link holds (guarded); None when unreadable.
pub fn parent_of(link: Address) -> Option<Address> {
    link.offset(component::PARENT.offset).read::<Address>()
}

/// The parents above `link` as one number (their addresses folded): another number, another chain.
pub fn chain_mark(link: Address) -> u64 {
    let mut mark = 0u64;
    let mut at = parent_of(link);
    for _ in 0..DEPTH {
        let Some(parent) = at.filter(|p| !p.is_null()) else { break };
        mark = (mark ^ parent.value() as u64).wrapping_mul(0x0100_0000_01b3);
        at = parent_of(parent);
    }
    mark
}

/// A ship's flight controller holds `object` (an Agent's or a player's); false when unreadable.
pub fn has_agent_controller(object: Address) -> bool {
    controlled_by(object, &[navigation_controller::global::VTABLE.rva, player_controller::global::VTABLE.rva])
}

/// A player's controller holds `object` (any player's); false when unreadable.
pub fn has_player_controller(object: Address) -> bool {
    controlled_by(object, &[player_controller::global::VTABLE.rva])
}

/// `object`'s controller is of one of these classes (vtable RVAs; a slot's copy counts as X4's).
fn controlled_by(object: Address, classes: &[u32]) -> bool {
    let vtable = object
        .offset(x4::data::positional::MOVEMENT_CONTROLLER)
        .read::<Address>()
        .filter(|c| !c.is_null())
        .and_then(|c| c.read::<usize>())
        .map(c_api::canonical_vtable);
    classes.iter().any(|&rva| vtable == Some(x4::image::address(rva).value()))
}

/// The portable key of a component or of its nearest keyed ancestor (C's ptf_ref).
pub fn ref_read(component_at: Address) -> PortableRef {
    let mut found = PortableRef { key: 0, klass: c_api::world_key_none(), depth: 0 };
    let mut link = component_at;
    let mut depth = 0u32;
    while !link.is_null() && depth <= KEY_DEPTH {
        let Some(id) = link.offset(component::RUNTIME_ID.offset).read::<u64>() else {
            break;
        };
        let mut klass = 0u32;
        let key = if id != 0 { c_api::world_identity_key(id, &mut klass) } else { 0 };
        if key != 0 {
            found.key = key;
            found.klass = klass;
            found.depth = depth;
            return found;
        }
        let Some(parent) = parent_of(link) else {
            break;
        };
        link = parent;
        depth += 1;
    }
    found.depth = NO_KEY_DEPTH;
    found
}

/// Whether `link` is of class `class` by its IsClass entry, all reads guarded and the call under a guard;
/// None when unreadable or NULL vtable/entry or the call faults.
pub fn is_class(link: Address, class: u32) -> Option<bool> {
    let is_class = link.component()?.is_class_fn()?;
    guard::catch(Filter::Any, || c_api::is_class_call(is_class, link, class))
        .ok()
        .map(|answer| answer != 0)
}

/// Whether `link` is of class "object" (`0x49`).
fn is_object(link: Address) -> Option<bool> {
    is_class(link, class_id::proposed::OBJECT)
}

/// The canonical vtable RVA of a controller's vtable, NO_RVA outside the image.
fn vtable_rva(vtable: usize) -> u32 {
    let canonical = c_api::canonical_vtable(vtable);
    let start = x4::image::address(0).value();
    let end = x4::image::address(image::rva::END).value();
    if canonical >= start && canonical < end {
        x4::image::rva900_of(Address::new(canonical)) as u32
    } else {
        NO_RVA
    }
}

/// a's live chain up to b, and its first object without a NavigationController (C's ptf_chain).
pub fn chain_read(a: Address, b: Address) -> (Chain, ChainObject) {
    let mut first = ChainObject::NONE;
    let mut link = a;
    let mut depth = 0;
    while depth < DEPTH && !link.is_null() {
        if link == b {
            return (Chain::Ancestor, first);
        }
        let Some(is_object) = is_object(link) else {
            return (Chain::NotAncestor, first);
        };
        if is_object {
            let controller_at = link
                .offset(x4::data::positional::MOVEMENT_CONTROLLER)
                .read::<Address>()
                .filter(|c| !c.is_null());
            let vtable = controller_at.and_then(|c| c.read::<usize>());
            if let (Some(controller_at), Some(vtable)) = (controller_at, vtable) {
                if c_api::canonical_vtable(vtable)
                    == x4::image::address(navigation_controller::global::VTABLE.rva).value()
                    && controller_at.offset(controller::OBJECT).read::<Address>() == Some(link)
                {
                    return (Chain::Navigated, first);
                }
                if first.object.is_null() {
                    first = ChainObject { object: link, ctrl_vt: vtable_rva(vtable) };
                }
            } else if first.object.is_null() {
                first.object = link;
            }
        }
        let Some(parent) = parent_of(link) else {
            return (Chain::NotAncestor, first);
        };
        link = parent;
        depth += 1;
    }
    (Chain::NotAncestor, first)
}

/// b is a live ancestor of a within DEPTH links (C's ptf_is_ancestor).
pub fn is_ancestor(a: Address, b: Address) -> bool {
    let mut link = a;
    let mut depth = 0;
    while depth < DEPTH && !link.is_null() {
        if link == b {
            return true;
        }
        let Some(parent) = parent_of(link) else {
            return false;
        };
        link = parent;
        depth += 1;
    }
    false
}

/// A link of x's live chain has another published parent than its live one (C's ptf_published_differs).
pub fn published_differs(x: Address) -> bool {
    let bank = match c_api::test_bank() {
        Some(bank) => bank,
        None => match x4::image::read_global::<u32>(&component::global::VIEW_CACHE_INDEX) {
            Some(bank) => bank,
            None => return false,
        },
    };
    if bank > 1 {
        return false;
    }
    let mut link = x;
    let mut depth = 0;
    while !link.is_null() && depth < DEPTH {
        let Some(live) = parent_of(link) else {
            return false;
        };
        let published_at = link.offset(component::VIEW_CACHE + component::VIEW_CACHE_STRIDE * bank as usize);
        let Some(published) = published_at.read::<Address>() else {
            return false;
        };
        if live != published {
            return true;
        }
        link = live;
        depth += 1;
    }
    false
}

/// A link of x's live chain (x included, DEPTH links at most) holds one of render_display's private pose blocks in
/// a view cache now: X4's transform walk would read a display pose (the picture tripwire).
pub fn overlaid(x: Address) -> bool {
    let mut link = x;
    let mut depth = 0;
    while !link.is_null() && depth <= DEPTH {
        if crate::presentation::render::render_display::overlaid(link) {
            return true;
        }
        let Some(parent) = parent_of(link) else {
            return false;
        };
        link = parent;
        depth += 1;
    }
    false
}

/// The ship whose update this thread runs: the Agent update's, else the Steering update's (C's
/// ptf_stepping_ship); NULL none.
pub fn stepping_ship() -> Address {
    let mut agent = c_api::agent_current();
    if agent.is_null() {
        let model = c_api::flight_current_model();
        if !model.is_null() {
            agent = model
                .offset(flight_control_model::proposed::AGENT)
                .read::<Address>()
                .unwrap_or(Address::NULL);
        }
    }
    if agent.is_null() {
        return Address::NULL;
    }
    agent.offset(navigation_agent::COMPONENT).read::<Address>().unwrap_or(Address::NULL)
}
