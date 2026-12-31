//! Which PC decides for which sector: the switch's text, and the answer for one sector. The same text and the same list
//! of the players' sectors give the same owner on every PC.
use core::sync::atomic::{
    AtomicBool, AtomicU8, AtomicU16, AtomicU32, AtomicU64, AtomicUsize,
    Ordering::{Acquire, Relaxed, Release},
};

use x4::lockstep;

use super::back;
use super::near::Rule;

/// Sectors a session can have: every one of the universe. X4 with all it can be bought with has 152 (MEASURED), and mods add
/// more: with one too many no sector is shared out and the session stops. `OWN_SNAP_SCOPE_MAX` in C is the same number.
pub(super) const NAMED_MAX: usize = 512;
/// Rooms for where a key was found last (`Plan::place_of`): a power of two, some for each sector.
const HINTS: usize = 2048;
/// Most PCs a session has.
const PCS_MAX: u64 = 8;
/// The first step owners hold from when the switch names none: the load and the players' places have settled.
pub(super) const FROM_DEFAULT: u64 = 600;

/// The owners, written once at the session's arm.
pub(super) struct Plan {
    /// The sectors' portable keys.
    keys: [AtomicU64; NAMED_MAX],
    /// The slot of the PC that decides for each; 0: every PC works it out.
    slots: [AtomicU32; NAMED_MAX],
    /// The keys of the clusters they lie in; 0 with a list.
    clusters: [AtomicU64; NAMED_MAX],
    /// How many objects the save has in each.
    objects: [AtomicU64; NAMED_MAX],
    /// It has or had an owner in this session.
    were_owned: [AtomicBool; NAMED_MAX],
    /// How the step's check takes it: `back::IN` or why not.
    outside: [AtomicU8; NAMED_MAX],
    /// By a key's low bits: one more than the place it was found at last; 0: none. Asked again every time.
    hints: [AtomicU16; HINTS],
    /// See `sum`.
    first: AtomicU64,
    /// Sectors named; written last.
    count: AtomicUsize,
    /// The first step the owners hold.
    from: AtomicU64,
    /// The switch names a rule (`share`): the sectors are named in the first steps.
    rule: AtomicBool,
    /// By it owners change (`travel`): it is `far` or `near`.
    far: AtomicBool,
    /// It is `near`.
    near: AtomicBool,
}

/// One sector of a plan made by the rule.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Named {
    /// The save's key.
    pub(super) key: u64,
    /// The slot of its owner; 0: nobody's.
    pub(super) slot: u32,
    /// The cluster's key.
    pub(super) cluster: u64,
    /// The save's objects in it.
    pub(super) objects: u64,
}

impl Plan {
    /// No sector has an owner: every PC works out everything.
    pub(super) const fn new() -> Self {
        Self {
            keys: [const { AtomicU64::new(0) }; NAMED_MAX],
            slots: [const { AtomicU32::new(0) }; NAMED_MAX],
            clusters: [const { AtomicU64::new(0) }; NAMED_MAX],
            objects: [const { AtomicU64::new(0) }; NAMED_MAX],
            were_owned: [const { AtomicBool::new(false) }; NAMED_MAX],
            outside: [const { AtomicU8::new(back::IN) }; NAMED_MAX],
            hints: [const { AtomicU16::new(0) }; HINTS],
            first: AtomicU64::new(0),
            count: AtomicUsize::new(0),
            from: AtomicU64::new(FROM_DEFAULT),
            rule: AtomicBool::new(false),
            far: AtomicBool::new(false),
            near: AtomicBool::new(false),
        }
    }

    /// Take a text as `SWITCH` in `mod.rs` has it, a key decimal or 0x hex. None: not understood, no sector has an owner,
    /// and the session must not start on a guess.
    pub(super) fn take(&self, text: &[u8]) -> Option<()> {
        self.count.store(0, Release);
        self.from.store(FROM_DEFAULT, Relaxed);
        let mut parts = text.splitn(2, |&b| b == b'@');
        let sectors = parts.next()?;
        if let Some(from) = parts.next() {
            self.from.store(number(from).filter(|&step| step > 0)?, Relaxed);
        }
        self.near.store(sectors == b"near", Relaxed);
        self.far.store(matches!(sectors, b"far" | b"near"), Relaxed);
        let rule = matches!(sectors, b"all" | b"far" | b"near");
        self.rule.store(rule, Relaxed);
        if rule {
            return Some(());
        }
        let mut named = [Named::default(); NAMED_MAX];
        let mut count = 0;
        for item in sectors.split(|&b| b == b',') {
            let colon = item.iter().position(|&b| b == b':')?;
            let key = number(&item[..colon]).filter(|&key| key != 0)?;
            let slot = number(&item[colon + 1..]).filter(|slot| (1..=PCS_MAX).contains(slot))?;
            if named[..count].iter().any(|named| named.key == key) {
                return None;
            }
            *named.get_mut(count)? = Named { key, slot: slot as u32, cluster: 0, objects: 0 };
            count += 1;
        }
        self.fill(&named[..count]).then_some(())
    }

    /// Owners change: the rule is `far` or `near`.
    pub(super) fn is_far(&self) -> bool {
        self.far.load(Relaxed)
    }

    /// The rule by which owners change; None: they do not.
    pub(super) fn rule(&self) -> Option<Rule> {
        self.is_far().then(|| if self.near.load(Relaxed) { Rule::Near } else { Rule::Far })
    }

    /// The sectors are to be shared out by the rule, and are not yet.
    pub(super) fn waits(&self) -> bool {
        self.rule.load(Relaxed) && self.count() == 0
    }

    /// Name the sectors. False: too many; then none is named.
    pub(super) fn fill(&self, named: &[Named]) -> bool {
        if named.len() > NAMED_MAX {
            return false;
        }
        let mut sum = self.from();
        for (at, own) in named.iter().enumerate() {
            self.keys[at].store(own.key, Relaxed);
            self.clusters[at].store(own.cluster, Relaxed);
            self.objects[at].store(own.objects, Relaxed);
            self.were_owned[at].store(false, Relaxed);
            self.outside[at].store(back::IN, Relaxed);
            self.give(at, own.slot);
            sum = lockstep::mix(lockstep::mix(sum ^ own.key) ^ u64::from(own.slot));
        }
        self.first.store(sum, Relaxed);
        self.count.store(named.len(), Release);
        true
    }

    /// From now on the sector at place `at` belongs to `slot`; 0: to nobody.
    pub(super) fn give(&self, at: usize, slot: u32) {
        self.slots[at].store(slot, Relaxed);
        if slot != 0 {
            self.were_owned[at].store(true, Relaxed);
            self.outside[at].store(back::OUT, Relaxed);
        }
    }

    /// How the step's check takes the sector at place `at`.
    pub(super) fn outside(&self, at: usize) -> u8 {
        self.outside[at].load(Relaxed)
    }

    /// From now on the step's check takes it so: every PC in the same step.
    pub(super) fn set_outside(&self, at: usize, state: u8) {
        self.outside[at].store(state, Relaxed);
    }

    /// The step's check leaves out what is in the sector `key`, as the session began to play with it: it has or had an owner.
    pub(super) fn is_outside(&self, key: u64) -> bool {
        self.place_of(key).is_some_and(|at| self.outside(at) != back::IN)
    }

    /// The step's check leaves out how the ships in the sector `key` fly.
    pub(super) fn is_unseen(&self, key: u64) -> bool {
        self.place_of(key).is_some_and(|at| !matches!(self.outside(at), back::IN | back::AGAIN))
    }

    /// One number for the whole plan as it was made, the same on every PC that has the same. What changes later changes by
    /// records, on every PC in the same step.
    pub(super) fn sum(&self) -> u64 {
        if self.count() == 0 { self.from() } else { self.first.load(Relaxed) }
    }

    /// The place of the sector `key`. Scripts and X4's distances ask this some ten thousand times a step (MEASURED: 12,900
    /// lookups of a sector's key a step with the rule `far`, 3,100 without, from the first step on), so the place of the last
    /// answer is tried before all the keys are gone through: no two sectors have one key (`take`, `share`).
    pub(super) fn place_of(&self, key: u64) -> Option<usize> {
        let count = self.count();
        if key == 0 || count == 0 {
            return None;
        }
        let hint = &self.hints[lockstep::mix(key) as usize & (HINTS - 1)];
        let last = usize::from(hint.load(Relaxed)).wrapping_sub(1);
        if last < count && self.keys[last].load(Relaxed) == key {
            return Some(last);
        }
        let place = self.keys[..count].iter().position(|named| named.load(Relaxed) == key)?;
        hint.store(place as u16 + 1, Relaxed);
        Some(place)
    }

    /// The key of the cluster of the sector at place `at`.
    pub(super) fn cluster(&self, at: usize) -> u64 {
        self.clusters[at].load(Relaxed)
    }

    /// The save's objects in the sector at place `at`.
    pub(super) fn objects(&self, at: usize) -> u64 {
        self.objects[at].load(Relaxed)
    }

    /// On a PC that joined: so many had the sector at place `at` when the others named the sectors.
    pub(super) fn set_objects(&self, at: usize, objects: u64) {
        self.objects[at].store(objects, Relaxed);
    }

    /// The save's objects in the sectors of `slot`.
    pub(super) fn load_of(&self, slot: u32) -> u64 {
        let of = |&at: &usize| self.slots[at].load(Relaxed) == slot;
        (0..self.count()).filter(of).map(|at| self.objects[at].load(Relaxed)).sum()
    }

    /// The sector `key` has or had an owner.
    pub(super) fn was_owned(&self, key: u64) -> bool {
        self.place_of(key).is_some_and(|at| self.were_owned[at].load(Relaxed))
    }

    /// The slot of the PC that decides for sector `key`; 0: every PC works it out itself. A sector has no owner while a
    /// player is in it who keeps the named slot from having it (`kept_by_a_player`).
    pub(super) fn owner_of(&self, key: u64, kept_by_a_player: impl FnOnce(u32) -> bool) -> u32 {
        let slot = self.place_of(key).map_or(0, |at| self.slots[at].load(Relaxed));
        if slot != 0 && kept_by_a_player(slot) { 0 } else { slot }
    }

    /// The `index`-th named sector and the slot named for it; None past the last.
    pub(super) fn named(&self, index: usize) -> Option<(u64, u32)> {
        (index < self.count()).then(|| (self.keys[index].load(Relaxed), self.slots[index].load(Relaxed)))
    }

    /// The first step the owners hold.
    pub(super) fn from(&self) -> u64 {
        self.from.load(Relaxed)
    }

    /// The sectors named.
    pub(super) fn count(&self) -> usize {
        self.count.load(Acquire)
    }

    /// Of `all`, which has a room for each sector there may be, those of the sectors there are.
    pub(super) fn part<'a, T>(&self, all: &'a [T; NAMED_MAX]) -> &'a [T] {
        &all[..self.count()]
    }
}

/// A whole number, decimal or 0x hex.
pub(super) fn number(text: &[u8]) -> Option<u64> {
    let (digits, radix) = match text {
        [b'0', b'x', rest @ ..] => (rest, 16),
        _ => (text, 10),
    };
    let digits = core::str::from_utf8(digits).ok().filter(|digits| !digits.starts_with('+'))?;
    u64::from_str_radix(digits, radix).ok()
}
