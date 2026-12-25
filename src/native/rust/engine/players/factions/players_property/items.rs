//! What belongs to a player or to a company, by a name that is the same on every PC.

/// The player whose world everybody gets at a resync, a save and a late join.
pub(super) const THE_HOST: u8 = 1;

/// The sorts of what is told, by their number in a message.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Sort {
    /// A company's money, in cents.
    Money,
    /// A company's standing with a faction, in our units.
    Standing,
    /// How many of a ware a player carries.
    Ware,
    /// A blueprint in a player's library: 1 when it is there.
    Blueprint,
    /// A licence of a company: 1 when it has it.
    Licence,
}

impl Sort {
    /// All, each at its number.
    const ALL: [Self; 5] = [Self::Money, Self::Standing, Self::Ware, Self::Blueprint, Self::Licence];

    /// The sort with number `number`.
    pub(super) fn of(number: u8) -> Option<Self> {
        Self::ALL.get(usize::from(number)).copied()
    }
}

/// One thing that belongs to somebody.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Item {
    /// Whose: the player who carries a ware or has a blueprint, else the company's first player.
    pub(super) owner: u8,
    /// What.
    pub(super) sort: Sort,
    /// The key of the other faction, or of the ware; 0: money.
    pub(super) key: u32,
    /// The type of a licence, else 0.
    pub(super) kind: u32,
}

impl Item {
    /// The money of the company whose first player is `owner`.
    pub(super) const fn money(owner: u8) -> Self {
        Self { owner, sort: Sort::Money, key: 0, kind: 0 }
    }

    /// The standing of `owner`'s company with the faction of key `key`.
    pub(super) const fn standing(owner: u8, key: u32) -> Self {
        Self { owner, sort: Sort::Standing, key, kind: 0 }
    }

    /// The ware of key `key` player `owner` carries.
    pub(super) const fn ware(owner: u8, key: u32) -> Self {
        Self { owner, sort: Sort::Ware, key, kind: 0 }
    }

    /// The blueprint of the ware of key `key` in the library of player `owner`.
    pub(super) const fn blueprint(owner: u8, key: u32) -> Self {
        Self { owner, sort: Sort::Blueprint, key, kind: 0 }
    }

    /// The licence of type `kind` of the faction of key `key`.
    pub(super) const fn licence(owner: u8, key: u32, kind: u32) -> Self {
        Self { owner, sort: Sort::Licence, key, kind }
    }

    /// Whose PC names the settled value at a common look: what a player carries is their own PC's to say.
    pub(super) fn speaker(self) -> u8 {
        if self.sort == Sort::Ware { self.owner } else { THE_HOST }
    }
}
