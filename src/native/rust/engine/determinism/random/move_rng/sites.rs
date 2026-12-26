//! The vtable entries this module swaps: the Move of U::NPC and U::SignalLeak, and the character base class's three
//! animation answers (C's mrng_sites, bclk_targets, bclk_shas).
use x4::data::{character_base_class, character_class, component, npc, s_character_base_class, signal_leak};
use x4::facts::{Function, Global, Slot};

/// One kind's Move entry: its vtable, X4's Move, the pin of its head and the kind's name in the rows.
pub struct MoveSite {
    /// The class's vtable.
    pub vtable: &'static Global,
    /// X4's Move of that class (the entry's value).
    pub target: &'static Function,
    /// The pin of the Move's first 0x40 bytes.
    pub head: &'static Function,
    /// The kind's name in MOVE_RNG_ROW.
    pub name: &'static str,
}

/// The two kinds with an entry, C's order (the index is the kind: 0 NPC, 1 SignalLeak).
pub const MOVE_SITES: [MoveSite; 2] = [
    MoveSite {
        vtable: &npc::global::VTABLE,
        target: &npc::proposed::function::MOVE,
        head: &npc::proposed::pin::MOVE_HEAD,
        name: "npc",
    },
    MoveSite {
        vtable: &signal_leak::global::VTABLE,
        target: &signal_leak::proposed::function::MOVE,
        head: &signal_leak::proposed::pin::MOVE_HEAD,
        name: "leak",
    },
];

/// The byte offset of the Move entry in a component's vtable (component slot 674; C's MRNG_SLOT).
pub const MOVE_SLOT_OFFSET: usize = component::slot::MOVE.offset();
/// The bytes of each Move's pinned head (C's MRNG_HEAD).
pub const MOVE_HEAD_BYTES: u32 = npc::proposed::pin::MOVE_HEAD.size;

/// The vtable entry's RVA of a kind's Move.
pub fn move_entry(site: &MoveSite) -> u32 {
    site.vtable.rva + MOVE_SLOT_OFFSET as u32
}

/// One of the character class's three answers: its slot, X4's function and the pin of its head.
pub struct AnswerSite {
    /// The slot in the character base class's vtable.
    pub slot: Slot,
    /// X4's answer (the entry's value).
    pub target: &'static Function,
    /// The pin of its first 0x20 bytes.
    pub head: &'static Function,
}

/// The three answers, C's order: active (slot 26), remaining (27), elapsed (28).
pub const ANSWER_SITES: [AnswerSite; 3] = [
    AnswerSite {
        slot: character_class::proposed::slot::ANIMATION_ACTIVE,
        target: &character_class::proposed::function::ANIMATION_ACTIVE,
        head: &character_class::proposed::pin::ANIMATION_ACTIVE_HEAD,
    },
    AnswerSite {
        slot: character_class::proposed::slot::ANIMATION_REMAINING,
        target: &character_class::proposed::function::ANIMATION_REMAINING,
        head: &character_class::proposed::pin::ANIMATION_REMAINING_HEAD,
    },
    AnswerSite {
        slot: character_class::proposed::slot::ANIMATION_ELAPSED,
        target: &s_character_base_class::proposed::function::ELAPSED,
        head: &s_character_base_class::proposed::pin::ELAPSED_HEAD,
    },
];

/// The character class's table and the byte offset in it of slot 31: a motion's whole length (class, motion). Only
/// called, never swapped.
pub const LENGTH_ENTRY: (u32, usize) = (character_base_class::global::VTABLE.rva, Slot(31).offset());

/// The vtable entry's RVA of an answer.
pub fn answer_entry(site: &AnswerSite) -> u32 {
    character_base_class::global::VTABLE.rva + site.slot.offset() as u32
}
