//! X4's side: what a ship is fitted with, who is aboard and what it carries for its weapons, read and set with X4's
//! own function for whole loadouts; and a refit that was done on its player's PC only.
use x4::data::{
    build_task, class_id, container, control_position_names, control_post, controllable, defensible, r#macro,
    macro_db, npc_roles, order, order_registry, player, std_string, upgrade_plan as plan,
};
use x4::facts::{Function, Site};
use x4::{Address, Cell, Component, guard, image, mem, pin_ok, registry, tls};

use super::book::SETS;
use super::fittings::{Item, NAME, Set};
use crate::players::factions::players_property::wares;
use crate::players::slots::ship_lost::world as ships;

/// The set of the parts and software,
pub(super) const PARTS: usize = 0;
/// and that of the crew. The third is what the ship carries for its weapons.
const CREW: usize = 1;

/// Words of a plan, X4's list of what a ship has or shall have.
const PLAN: usize = plan::proposed::BYTES as usize / size_of::<u64>();
/// Entries of one kind in a plan, and people aboard, at most.
const ENTRIES: usize = 512;
/// Orders looked at in one queue, at most.
const QUEUE: usize = 128;
/// Refits of one ship that are taken off at once, at most.
const TASKS: usize = 8;
/// The least room of a text by which X4 follows its pointer.
const ROOM: usize = 31;
/// The number under which X4's registry of orders and trades knows any of them.
const ANY: u32 = 0;
/// All percent, as the chance that an entry is meant.
const CERTAIN: u64 = 100f32.to_bits() as u64;

/// A plan's lists of parts in slots of their own, by the number the messages say them by.
const SLOTS: [usize; 4] =
    [plan::proposed::ENGINES, plan::proposed::WEAPONS, plan::proposed::SHIELDS, plan::proposed::TURRETS];
/// Its lists of parts in groups.
const GROUPS: [usize; 2] = [plan::proposed::SHIELD_GROUPS, plan::proposed::TURRET_GROUPS];
/// Its lists of what a ship carries for its weapons.
const STOCK: [usize; 2] = [plan::proposed::MISSILES, plan::proposed::UNITS];

/// See `upgrade_plan::proposed::pin::MAKE_EMPTY` and `function::LET_GO`.
type PlanFn = extern "C" fn(Address);
/// X4 compares a ship with a plan: the ship; what stays, what comes, what goes; the plan; two lists and a container
/// (none); a state for what stays; 1: only compare; 1: set that state; which parts; 1: what is not in the plan goes.
type CompareFn = extern "C" fn(
    Address,
    Address,
    Address,
    Address,
    Address,
    Address,
    Address,
    Address,
    u32,
    u8,
    u8,
    Address,
    u8,
);
/// See `controllable::proposed::function::ADD_PERSON`.
type AddFn = extern "C" fn(Address, Address, u8) -> Address;
/// See `controllable::proposed::function::REMOVE_PERSON`.
type RemoveFn = extern "C" fn(Address, Address) -> u64;
/// See `container::proposed::function::CANCEL_BUILD_TASK`.
type CancelFn = extern "C" fn(Address, u64) -> u64;
/// X4's look for a macro: all of them, the name and its length, 0.
type MacroFn = extern "C" fn(Address, Address, u8) -> Address;
/// X4's look into the registry: the registry, the number, the kind.
type FindFn = extern "C" fn(Address, u64, u32) -> Address;

/// X4's functions this module calls, but for the next.
const CALLED: [&Function; 7] = [
    &plan::proposed::pin::MAKE_EMPTY,
    &plan::proposed::function::LET_GO,
    &controllable::proposed::function::ADD_PERSON,
    &controllable::proposed::function::REMOVE_PERSON,
    &container::proposed::function::CANCEL_BUILD_TASK,
    &macro_db::proposed::pin::FIND_HEAD,
    &order_registry::proposed::function::LOOKUP,
];

/// X4's function for whole loadouts,
const FITTER: &Function = &defensible::proposed::function::LOADOUT_RANDOM_CALLER;
/// its bytes,
const FITTER_BYTES: usize = defensible::proposed::LOADOUT_RANDOM_CALLER_SIZE as usize;
/// and its two calls that our own `slot_walk` turns to itself in every game.
const WALKS: [&Site; 2] = [
    &defensible::proposed::site::LOADOUT_SLOT_WALK_FIRST,
    &defensible::proposed::site::LOADOUT_SLOT_WALK_SECOND,
];
/// Bytes of a call: its code, and the way to its target from its end.
const CALL_BYTES: usize = 5;

/// Plans, used by the frame thread: the one a ship is compared with; what stays, comes and goes.
static PLANS: [Cell<[u64; PLAN]>; 4] = [const { Cell::new([0; PLAN]) }; 4];
/// The entries of the first plan's lists: parts in slots,
static SLOT_ROWS: Cell<[[u64; 8]; ENTRIES]> = Cell::new([[0; 8]; ENTRIES]);
/// parts in groups,
static GROUP_ROWS: Cell<[[u64; 9]; ENTRIES]> = Cell::new([[0; 9]; ENTRIES]);
/// missiles and drones,
static STOCK_ROWS: Cell<[[u64; 3]; ENTRIES]> = Cell::new([[0; 3]; ENTRIES]);
/// and software.
static SOFTWARE_ROWS: Cell<[[u64; 2]; ENTRIES]> = Cell::new([[0; 2]; ENTRIES]);

/// X4's functions here are those this module knows.
pub(super) fn is_known() -> bool {
    CALLED.into_iter().all(pin_ok) && is_fitter_known()
}

/// So is its function for whole loadouts, wherever its calls in `WALKS` go: as X4's own bytes they go to X4's walk.
fn is_fitter_known() -> bool {
    let mut code: [u8; FITTER_BYTES] = image::bytes_in(Address::new(image::base() as usize), FITTER.rva);
    for walk in WALKS {
        let call = image::rva(walk.rva);
        put_target(&mut code, call - image::rva(FITTER.rva), call, image::rva(walk.target));
    }
    mem::hash_ok(&code, FITTER.sha())
}

/// The call at `at` in `code`, which is at `call` in X4, goes to `target` there.
fn put_target(code: &mut [u8], at: usize, call: usize, target: usize) {
    let way = target.wrapping_sub(call + CALL_BYTES) as u32;
    code[at + 1..at + CALL_BYTES].copy_from_slice(&way.to_le_bytes());
}

/// `work` between two steps: the thread's random word, every PC's common one there, is as before afterwards.
fn beside<R: Default>(work: impl FnOnce() -> R) -> R {
    let word = tls::random_word_address();
    let kept: u64 = word.load_plain();
    guard::finally(work, || word.store_plain(kept))
}

/// Where plan `at` lies.
fn plan_at(at: usize) -> Address {
    Address::new(PLANS[at].as_ptr() as usize)
}

/// The first plan is empty. What it had was never X4's to give back.
fn empty_plan() {
    plan::proposed::pin::MAKE_EMPTY.as_c_fn::<PlanFn>()(plan_at(0));
}

/// X4 compares `ship` with the first plan, about the parts `about`, and makes it like that when `real`. `work` sees
/// what goes: with an empty first plan, all the ship has.
fn compare<R>(ship: Component, real: bool, about: u32, work: impl FnOnce(Address) -> R) -> R {
    let made = [1, 2, 3].map(plan_at);
    for plan in made {
        plan::proposed::pin::MAKE_EMPTY.as_c_fn::<PlanFn>()(plan);
    }
    let [stays, comes, goes] = made;
    let mut about = [about];
    let about = Address::new(about.as_mut_ptr() as usize);
    let (none, only) = (Address::NULL, u8::from(!real));
    FITTER.as_c_fn::<CompareFn>()(
        Address::of(ship),
        stays,
        comes,
        goes,
        plan_at(0),
        none,
        none,
        none,
        0,
        only,
        0,
        about,
        1,
    );
    let result = work(goes);
    for plan in made {
        plan::proposed::function::LET_GO.as_c_fn::<PlanFn>()(plan);
    }
    result
}

/// X4's text at `at`, in `out`; None: it can not be read, or is longer than a name may be.
fn text(at: Address, out: &mut [u8; NAME]) -> Option<&[u8]> {
    let length = at.offset(std_string::SIZE).read::<usize>()?;
    let room = at.offset(std_string::CAPACITY).read::<usize>()?;
    let inline = room <= std_string::proposed::INLINE_CAPACITY as usize;
    let first = if inline { at } else { at.read::<Address>()? };
    let out = out.get_mut(..length)?;
    (out.is_empty() || first.read_into(out)).then_some(&*out)
}

/// The hash by which `set` names the macro at `part`; 0: none is there.
fn name_of(set: &mut Set, part: u64) -> Option<u32> {
    if part == 0 {
        return Some(0);
    }
    set.name(text(Address::new(part as usize).offset(r#macro::proposed::NAME_TEXT), &mut [0; NAME])?)
}

/// The entries of the list at `list`, each `size` bytes; None: it can not be read, or has more than we have room for.
fn entries(list: Address, size: u32) -> Option<impl Iterator<Item = Address>> {
    let [first, end] = list.read::<[usize; 2]>()?;
    let size = size as usize;
    (end.checked_sub(first)? <= ENTRIES * size).then(|| (first..end).step_by(size).map(Address::new))
}

/// X4's names of groups: the texts one after the other, first and end.
fn group_names() -> Option<[usize; 2]> {
    let all = image::load_global(&control_post::global::POSITION_NAMES);
    if all.is_null() {
        return None;
    }
    all.offset(control_position_names::proposed::BEGIN).read::<[usize; 2]>()
}

/// Bytes of one of them.
const GROUP_NAME: usize = 32;

/// The hash by which `set` names the group with the number `number`; 0: it has no name.
fn name_group(set: &mut Set, number: u32) -> Option<u32> {
    if image::read_global::<u32>(&player::global::CONTROL_POSITION_NONE)? == number {
        return Some(0);
    }
    let [first, end] = group_names()?;
    let at = Some(first + number as usize * GROUP_NAME).filter(|&at| at < end)?;
    set.name(text(Address::new(at), &mut [0; NAME])?)
}

/// The number of the group with the name `name`; None: X4 has none here.
fn group_with(name: &[u8]) -> Option<u32> {
    if name.is_empty() {
        return image::read_global::<u32>(&player::global::CONTROL_POSITION_NONE);
    }
    let [first, end] = group_names()?;
    let mut names = (first..end).step_by(GROUP_NAME);
    let at = names.position(|at| text(Address::new(at), &mut [0; NAME]) == Some(name))?;
    u32::try_from(at).ok()
}

/// The parts and software in the plan at `goes`, into `parts`. None: too much for it.
fn parts_of(goes: Address, parts: &mut Set) -> Option<()> {
    for (list, at) in (0..).zip(SLOTS) {
        for entry in entries(goes.offset(at), plan::proposed::SLOT_BYTES)? {
            let [part, _, _, _, _, _, ammo, mode] = entry.read::<[u64; 8]>()?;
            let path = parts.name(text(entry.offset(size_of::<u64>()), &mut [0; NAME])?)?;
            let (part, ammo) = (name_of(parts, part)?, name_of(parts, ammo)?);
            parts.add(Item::Slot { list, part, path, ammo, mode: mode as u32 })?;
        }
    }
    for (list, at) in (0..).zip(GROUPS) {
        for entry in entries(goes.offset(at), plan::proposed::GROUP_BYTES)? {
            let [part, _, _, _, _, group, most, ammo, mode] = entry.read::<[u64; 9]>()?;
            let path = parts.name(text(entry.offset(size_of::<u64>()), &mut [0; NAME])?)?;
            let (part, ammo) = (name_of(parts, part)?, name_of(parts, ammo)?);
            let group = name_group(parts, group as u32)?;
            let count = most as u32;
            parts.add(Item::Group { list, part, path, group, ammo, mode: mode as u32, count })?;
        }
    }
    for entry in entries(goes.offset(plan::proposed::SOFTWARE), plan::proposed::SOFTWARE_BYTES)? {
        parts.add(Item::Software(wares::key_of(entry.read::<Address>()?)?))?;
    }
    let thruster = goes.offset(plan::proposed::THRUSTER).read::<u64>()?;
    if thruster != 0 {
        let thruster = name_of(parts, thruster)?;
        parts.add(Item::Thruster(thruster))?;
    }
    Some(())
}

/// The missiles and drones in the plan at `goes`, into `stock`. None: too much for it.
fn stock_of(goes: Address, stock: &mut Set) -> Option<()> {
    for (list, at) in (0..).zip(STOCK) {
        for entry in entries(goes.offset(at), plan::proposed::STOCK_BYTES)? {
            let [part, counts, _] = entry.read::<[u64; 3]>()?;
            let part = name_of(stock, part)?;
            stock.add(Item::Stock { list, part, count: (counts >> 32) as u32 })?;
        }
    }
    Some(())
}

/// The bits of a person's flags that say its role.
fn roles() -> Option<u32> {
    let all = image::load_global(&npc_roles::proposed::global::INSTANCE);
    if all.is_null() { None } else { all.offset(npc_roles::proposed::ALL).read::<u32>() }
}

/// Who is aboard `ship`, into `crew`: also somebody who is still on the way.
fn crew_of(ship: Component, crew: &mut Set) -> Option<()> {
    let roles = roles()?;
    let people = Address::of(ship).offset(controllable::proposed::PEOPLE);
    for person in entries(people, controllable::proposed::PERSON_BYTES)? {
        let [body, seed, kind, _] = person.read::<[u64; 4]>()?;
        let body = name_of(crew, body)?;
        crew.add(Item::Person { body, role: kind as u32 & roles, skills: (kind >> 32) as u32, seed })?;
    }
    Some(())
}

/// The refits in the orders of `ship` that are not done yet: each one's number and X4's task go to `each`.
fn tasks_of(ship: Component, mut each: impl FnMut(u64, Address)) {
    let all = image::load_global(&order_registry::global::INSTANCE);
    let orders = Address::of(ship).offset(controllable::ORDERS).read::<[usize; 2]>();
    let (Some(own), Some([first, end]), false) = (ship.runtime_id(), orders, all.is_null()) else { return };
    let find = order_registry::proposed::function::LOOKUP.as_c_fn::<FindFn>();
    for at in (first..end).step_by(size_of::<usize>()).take(QUEUE) {
        let order = Address::new(at).read::<Address>();
        let number =
            order.and_then(|order| order.offset(order::proposed::BUILD_TASK).read::<u64>()).unwrap_or(0);
        if number == 0 {
            continue;
        }
        let task = find(all, number, ANY);
        if !task.is_null() && task.offset(build_task::VALID_SECOND).read::<u64>() == Some(own) {
            each(number, task);
        }
    }
}

/// What `ship` has, into `sets`: its key, and whether each set could be read and had the room. None: it has no key.
pub(super) fn read(ship: Component, sets: &mut [Set]) -> Option<(u64, [bool; SETS])> {
    let key = Some(ships::key_of(ship.runtime_id()?)).filter(|&key| key != 0)?;
    sets.iter_mut().for_each(Set::clear);
    let [parts, crew, stock] = sets else { return None };
    let (mut fitted, carried) = beside(|| {
        empty_plan();
        compare(ship, false, plan::proposed::EVERYTHING, |goes| {
            (parts_of(goes, parts).is_some(), stock_of(goes, stock).is_some())
        })
    });
    let mut tasks = 0;
    tasks_of(ship, |_, _| tasks += 1);
    if tasks != 0 {
        fitted &= parts.add(Item::Tasks(tasks)).is_some();
    }
    Some((key, [fitted, crew_of(ship, crew).is_some(), carried]))
}

/// The name with this hash in `set`, with its 0; the empty one for 0.
fn named(set: &Set, hash: u32) -> Option<&[u8]> {
    if hash == 0 { Some(b"\0") } else { set.named(hash) }
}

/// This PC's macro with the name that `set` gives this hash, 0 for none. None: X4 has none here.
fn macro_of(set: &Set, hash: u32) -> Option<u64> {
    if hash == 0 {
        return Some(0);
    }
    let name = set.named(hash)?;
    let mut name = [name.as_ptr() as u64, name.len() as u64 - 1];
    let all = image::load_global(&macro_db::global::INSTANCE);
    let find = macro_db::proposed::pin::FIND_HEAD.as_c_fn::<MacroFn>();
    let found = if all.is_null() { all } else { find(all, Address::new(name.as_mut_ptr() as usize), 0) };
    Some(found.value() as u64).filter(|&found| found != 0)
}

/// `name`, with its 0, as X4 keeps a text. X4 only reads it, while the set is there.
fn string(name: &[u8]) -> [u64; 4] {
    let length = name.len() - 1;
    [name.as_ptr() as u64, 0, length as u64, length.max(ROOM) as u64]
}

/// `row` becomes the last entry of the list at `list` of `plan`. A list's entries come one after the other, as a set's
/// do.
fn append<const WORDS: usize>(
    plan: &mut [u64],
    list: usize,
    rows: &Cell<[[u64; WORDS]; ENTRIES]>,
    used: &mut usize,
    row: [u64; WORDS],
) -> Option<()> {
    let at = Some(*used).filter(|&at| at < ENTRIES)?;
    *used += 1;
    rows.set_at(at, row);
    let first = rows.as_ptr() as usize + at * size_of::<[u64; WORDS]>();
    let end = (first + size_of::<[u64; WORDS]>()) as u64;
    let list = list / size_of::<u64>();
    if plan[list] == 0 {
        plan[list] = first as u64;
    }
    (plan[list + 1], plan[list + 2]) = (end, end);
    Some(())
}

/// `told` as the first plan. None: X4 does not know something here that it names.
fn want(told: &Set) -> Option<()> {
    empty_plan();
    PLANS[0].with_mut(|plan| {
        let (mut slots, mut groups, mut software, mut stock) = (0, 0, 0, 0);
        for item in told.items() {
            match item {
                Item::Slot { list, part, path, ammo, mode } => {
                    let [text, inline, length, room] = string(named(told, path)?);
                    let (part, ammo) = (macro_of(told, part)?, macro_of(told, ammo)?);
                    let row = [part, text, inline, length, room, 0, ammo, u64::from(mode)];
                    append(plan, *SLOTS.get(usize::from(list))?, &SLOT_ROWS, &mut slots, row)?;
                }
                Item::Group { list, part, path, group, ammo, mode, count } => {
                    let [text, inline, length, room] = string(named(told, path)?);
                    let (part, ammo) = (macro_of(told, part)?, macro_of(told, ammo)?);
                    let name = named(told, group)?;
                    let group = u64::from(group_with(&name[..name.len() - 1])?) | u64::from(count) << 32;
                    let most = u64::from(count);
                    let row = [part, text, inline, length, room, group, most, ammo, u64::from(mode)];
                    append(plan, *GROUPS.get(usize::from(list))?, &GROUP_ROWS, &mut groups, row)?;
                }
                Item::Software(ware) => {
                    let row = [wares::with_key(ware)?.value() as u64, CERTAIN];
                    append(plan, plan::proposed::SOFTWARE, &SOFTWARE_ROWS, &mut software, row)?;
                }
                Item::Thruster(part) => {
                    plan[plan::proposed::THRUSTER / size_of::<u64>()] = macro_of(told, part)?;
                }
                Item::Stock { list, part, count } => {
                    let row = [macro_of(told, part)?, u64::from(count) | u64::from(count) << 32, CERTAIN];
                    append(plan, *STOCK.get(usize::from(list))?, &STOCK_ROWS, &mut stock, row)?;
                }
                Item::Name(_) | Item::Tasks(_) | Item::Person { .. } => {}
            }
        }
        Some(())
    })
}

/// Aboard `ship`, where `own` are, are `told` from now on; who found no room, or no body here, is not.
fn set_crew(ship: Component, own: &Set, told: &Set) {
    let ship = Address::of(ship);
    for item in own.items().filter(|&item| !told.holds(item)) {
        if let Item::Person { seed, .. } = item {
            let mut person = [0, seed, 0, 0];
            let person = Address::new(person.as_mut_ptr() as usize);
            controllable::proposed::function::REMOVE_PERSON.as_c_fn::<RemoveFn>()(ship, person);
        }
    }
    for item in told.items().filter(|&item| !own.holds(item)) {
        if let Item::Person { body, role, skills, seed } = item
            && let Some(body) = macro_of(told, body)
        {
            let mut person = [body, seed, u64::from(role) | u64::from(skills) << 32, 0];
            let person = Address::new(person.as_mut_ptr() as usize);
            controllable::proposed::function::ADD_PERSON.as_c_fn::<AddFn>()(ship, person, 0);
        }
    }
}

/// `ship`, whose set `which` is `own`, has `told` from now on, as far as this PC's X4 lets it.
pub(super) fn set(ship: Component, which: usize, own: &Set, told: &Set) {
    beside(|| {
        if which == CREW {
            return set_crew(ship, own, told);
        }
        let about = if which == PARTS { plan::proposed::PARTS_AND_SOFTWARE } else { plan::proposed::STOCK };
        if want(told).is_some() {
            compare(ship, true, about, |_| ());
        }
        empty_plan();
    });
}

/// The refits of `ship` that are open on this PC are taken off; how many. The money stays spent: they are done, on the
/// ship's player's PC.
pub(super) fn end_tasks(ship: Component) -> u32 {
    let mut open = [(0, Address::NULL); TASKS];
    let mut count = 0;
    tasks_of(ship, |number, task| {
        if let Some(to) = open.get_mut(count) {
            *to = (number, task);
            count += 1;
        }
    });
    let ended = open[..count].iter().filter(|(number, task)| {
        let at = task.offset(build_task::VALID_FIRST).read::<u64>().and_then(registry::find);
        let Some(at) = at.filter(|at| at.is_class(class_id::proposed::CONTAINER as i32) == Some(true)) else {
            return false;
        };
        task.offset(build_task::proposed::TRANSFERRED).store_plain(0u64);
        task.offset(build_task::proposed::PAINT_TAKEN).store_plain(0u8);
        let cancel = container::proposed::function::CANCEL_BUILD_TASK.as_c_fn::<CancelFn>();
        beside(|| cancel(Address::of(at), *number) as u8 != 0)
    });
    ended.count() as u32
}

#[cfg(test)]
mod tests {
    use super::{CALL_BYTES, FITTER, FITTER_BYTES, WALKS, put_target};

    /// A call that was turned elsewhere is X4's again, and nothing beside it moves.
    #[test]
    fn a_turned_call_is_put_back() {
        let own = [0x90, 0xe8, 0xd8, 0xcc, 0xff, 0xff, 0x90];
        let mut code = own;
        code[2..6].copy_from_slice(&0x0071_1d98_u32.to_le_bytes());
        put_target(&mut code, 1, 0x4fe263, 0x4faf40);
        assert_eq!(code, own);
    }

    /// Both calls lie in the function.
    #[test]
    fn the_calls_lie_in_the_function() {
        for walk in WALKS {
            assert!(walk.rva >= FITTER.rva && (walk.rva - FITTER.rva) as usize + CALL_BYTES <= FITTER_BYTES);
        }
    }
}
