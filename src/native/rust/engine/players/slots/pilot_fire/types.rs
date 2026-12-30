//! Pilot fire's own constants and records: the gun lease of a slot, its missile launchers and the last empty
//! lease's look at a ship (C: pilot_fire/types.h). The records are cells: pilot_aim, pilot_attack, pilot_death,
//! pilot_join_modules, pilot_aim_present and the tests read and write them through C under their C names.
use x4::{Address, Cell};

/// Guns (or launchers) leased per slot at most (PFIRE_GUNS).
pub const GUNS: usize = 16;
/// The receipt's seed domain: the ASCII text "PFIRE1V1" (PFIRE_DOMAIN).
pub const DOMAIN: u64 = 0x5046_4952_4531_5631;
/// The missiles' part of the receipt: the domain with this mixed in (C's `PFIRE_DOMAIN ^ 0x4d`).
pub const MISSILE_DOMAIN_MIX: u64 = 0x4d;
/// A ship's group index before any read (C's -2: no group read).
pub const NO_GROUP: i32 = -2;
/// The ship's active primary group holds the weapon; as a trigger: the primary one (PFIRE_PRIMARY).
pub const PRIMARY: u8 = 1;
/// The ship's active secondary group holds it; as a trigger: the secondary one (PFIRE_SECONDARY).
pub const SECONDARY: u8 = 2;
/// The slot is in the long-range scan mode: its secondary trigger charges the scan (PFIRE_SCANNING).
pub const SCANNING: u8 = 4;
/// A shooting launcher's flag: at the target, stopped when the target changes (PFIRE_AT_TARGET).
pub const AT_TARGET: u8 = 1;
/// A shooting launcher's flag: straight ahead, Mindless with its trigger set (PFIRE_AHEAD).
pub const AHEAD: u8 = 2;
/// Ticks of one firing cycle of the script mode.
pub const SCRIPT_CYCLE_TICKS: u64 = 120;
/// Ticks the script mode fires at the start of a cycle.
pub const SCRIPT_FIRING_TICKS: u64 = 30;
/// The script mode's offset of a slot's cycle, ticks per slot number.
pub const SCRIPT_SLOT_STAGGER_TICKS: u32 = 7;
/// Bytes of one runtime ID in a weapon group's list.
pub const GROUP_ID_BYTES: usize = 8;

/// The fire modes (C's PFIRE_OFF, PFIRE_RECORD, PFIRE_SCRIPT).
pub mod mode {
    /// Not armed.
    pub const OFF: i32 = 0;
    /// The record's trigger.
    pub const RECORD: i32 = 1;
    /// A schedule: 30 of 120 ticks.
    pub const SCRIPT: i32 = 2;
}

/// One leased gun as a value (a lease's work list before it is stored).
#[derive(Clone, Copy)]
pub struct GunValue {
    /// The gun.
    pub object: Address,
    /// Our Mindless controller (NULL until taken).
    pub controller: Address,
    /// The gun's runtime ID.
    pub runtime: u64,
    /// The trigger we wrote last.
    pub flag: u8,
    /// The simulation replaced our controller.
    pub foreign: u8,
    /// The active groups that hold it (PRIMARY, SECONDARY).
    pub groups: u8,
}

impl GunValue {
    /// No gun.
    pub const ZERO: Self =
        Self { object: Address::NULL, controller: Address::NULL, runtime: 0, flag: 0, foreign: 0, groups: 0 };
}

/// One leased gun (C's pfire_gun), field by field.
#[repr(C)]
pub struct Gun {
    /// The gun.
    pub object: Cell<Address>,
    /// Our Mindless controller.
    pub controller: Cell<Address>,
    /// The gun's runtime ID.
    pub runtime: Cell<u64>,
    /// The trigger we wrote last.
    pub flag: Cell<u8>,
    /// The simulation replaced our controller (the gun is let go or taken back).
    pub foreign: Cell<u8>,
    /// The active groups that hold it: made anew at every step (follow), never sent to a joiner.
    pub groups: Cell<u8>,
}
x4::cell_struct!(Gun { object, controller, runtime, flag, foreign, groups });

impl Gun {
    /// No gun.
    pub const fn zero() -> Self {
        Self {
            object: Cell::new(Address::NULL),
            controller: Cell::new(Address::NULL),
            runtime: Cell::new(0),
            flag: Cell::new(0),
            foreign: Cell::new(0),
            groups: Cell::new(0),
        }
    }

    /// The gun as a value.
    pub fn load(&self) -> GunValue {
        GunValue {
            object: self.object.get(),
            controller: self.controller.get(),
            runtime: self.runtime.get(),
            flag: self.flag.get(),
            foreign: self.foreign.get(),
            groups: self.groups.get(),
        }
    }

    /// The gun set to a value, in the record's field order.
    pub fn store(&self, value: GunValue) {
        self.object.set(value.object);
        self.controller.set(value.controller);
        self.runtime.set(value.runtime);
        self.flag.set(value.flag);
        self.foreign.set(value.foreign);
        self.groups.set(value.groups);
    }
}

/// One slot's lease (C's pfire_slot): written by the MoveWorker at path_release.
#[repr(C)]
pub struct FireSlot {
    /// Guns leased.
    pub count: Cell<u32>,
    /// The lease was made.
    pub leased: Cell<u32>,
    /// Leases that found no gun.
    pub empty: Cell<u32>,
    /// The active primary group the lease is of.
    pub group: Cell<i32>,
    /// The guns, in group order.
    pub guns: [Gun; GUNS],
}
x4::cell_struct!(FireSlot { count, leased, empty, group, guns });

impl FireSlot {
    /// No lease.
    pub const fn zero() -> Self {
        Self {
            count: Cell::new(0),
            leased: Cell::new(0),
            empty: Cell::new(0),
            group: Cell::new(0),
            guns: [const { Gun::zero() }; GUNS],
        }
    }

    /// Gun `g` dropped: the ones after it move down one (C's memmove; the last entry keeps its old bytes).
    pub fn remove_gun(&self, g: usize) {
        let count = self.count.get() as usize;
        for j in g..count - 1 {
            self.guns[j].store(self.guns[j + 1].load());
        }
        self.count.set(self.count.get() - 1);
    }

    /// Every field zero (C's memset at arming).
    pub fn clear(&self) {
        self.count.set(0);
        self.leased.set(0);
        self.empty.set(0);
        self.group.set(0);
        for gun in &self.guns {
            gun.store(GunValue::ZERO);
        }
    }
}

/// One slot's missile launchers (C's pfire_missile_slot): written by the MoveWorker at path_release.
#[repr(C)]
pub struct MissileSlot {
    /// Launchers shooting.
    pub count: Cell<u32>,
    /// The launchers were given the target.
    pub shooting: Cell<u32>,
    /// The secondary group they are of.
    pub group: Cell<i32>,
    /// The soft target's runtime ID.
    pub target: Cell<u64>,
    /// The launchers.
    pub launchers: [Gun; GUNS],
}
x4::cell_struct!(MissileSlot { count, shooting, group, target, launchers });

impl MissileSlot {
    /// Not shooting.
    pub const fn zero() -> Self {
        Self {
            count: Cell::new(0),
            shooting: Cell::new(0),
            group: Cell::new(0),
            target: Cell::new(0),
            launchers: [const { Gun::zero() }; GUNS],
        }
    }

    /// Every field zero (C's memset at arming).
    pub fn clear(&self) {
        self.count.set(0);
        self.shooting.set(0);
        self.group.set(0);
        self.target.set(0);
        for launcher in &self.launchers {
            launcher.store(GunValue::ZERO);
        }
    }
}

impl MissileSlot {
    /// Launcher `l` dropped: the ones after it move down one (C's memmove).
    pub fn remove(&self, l: usize) {
        let count = self.count.get() as usize;
        for j in l..count - 1 {
            self.launchers[j].store(self.launchers[j + 1].load());
        }
        self.count.set(self.count.get() - 1);
    }
}

/// Leases let go (C's pfire_yields; status yielded=, captains=).
#[repr(C)]
pub struct Yields {
    /// Another player sits at the controls of the slot's last ship.
    pub other: Cell<u64>,
    /// The slot's player left the controls: the guns are the captain's.
    pub captain: Cell<u64>,
}
x4::cell_struct!(Yields { other, captain });

/// What one player's secondary trigger did (C's pfire_second_counts; status 2nd<k>=).
#[repr(C)]
pub struct SecondCounts {
    /// Steps it was held.
    pub held: Cell<u64>,
    /// Steps it was held with nothing in the active secondary group.
    pub none: Cell<u64>,
    /// Gun steps held by it.
    pub guns: Cell<u64>,
    /// Gun steps held by it with the gun in a shot.
    pub fired: Cell<u64>,
    /// Launchers started, by either trigger.
    pub started: Cell<u64>,
    /// Launcher steps with the launcher in a shot.
    pub launching: Cell<u64>,
    /// Steps a guided missile had no target.
    pub no_target: Cell<u64>,
}
x4::cell_struct!(SecondCounts { held, none, guns, fired, started, launching, no_target });

impl SecondCounts {
    /// Nothing yet.
    pub const fn zero() -> Self {
        Self {
            held: Cell::new(0),
            none: Cell::new(0),
            guns: Cell::new(0),
            fired: Cell::new(0),
            started: Cell::new(0),
            launching: Cell::new(0),
            no_target: Cell::new(0),
        }
    }

    /// Every count zero (C's memset at arming).
    pub fn clear(&self) {
        self.held.set(0);
        self.none.set(0);
        self.guns.set(0);
        self.fired.set(0);
        self.started.set(0);
        self.launching.set(0);
        self.no_target.set(0);
    }
}

/// Why a slot's ship had no gun to lease (C's pfire_why_entry): the last empty lease's look at its groups.
#[repr(C)]
pub struct WhyEntry {
    /// Primary groups.
    pub groups: Cell<u32>,
    /// The active group.
    pub active: Cell<u32>,
    /// IDs in the active group.
    pub ids: Cell<u32>,
    /// The first ID's object's vtable, as a 9.00 RVA.
    pub vtable: Cell<u32>,
    /// The first ID's object was found.
    pub found: Cell<u8>,
    /// It is under the ship.
    pub under: Cell<u8>,
}
x4::cell_struct!(WhyEntry { groups, active, ids, vtable, found, under });

impl WhyEntry {
    /// Nothing seen.
    pub const fn zero() -> Self {
        Self {
            groups: Cell::new(0),
            active: Cell::new(0),
            ids: Cell::new(0),
            vtable: Cell::new(0),
            found: Cell::new(0),
            under: Cell::new(0),
        }
    }

    /// Every field zero (C's memset).
    pub fn clear(&self) {
        self.groups.set(0);
        self.active.set(0);
        self.ids.set(0);
        self.vtable.set(0);
        self.found.set(0);
        self.under.set(0);
    }
}
