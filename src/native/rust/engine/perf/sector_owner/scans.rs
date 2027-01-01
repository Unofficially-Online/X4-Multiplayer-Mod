//! What a player finds out by looking: how well that player knows a station's modules (the scan levels), what a data leak
//! gives when it is unlocked, and the end of a ship's deep scan. X4 keeps the levels in the player object, and both scans
//! run on every PC for every player: they go by where the player's ship and the thing are, by the angle between them and by
//! the time. By the rule `near` a player's own place has an owner, too, and there the other PCs have that ship where it
//! was told last: they would find the thing in another step, or never, or something else beside it.
//! So the PC that works out the place a player is in looks for that player alone (`is_anothers`), and what comes of it is
//! told. In the record's step every PC, the owner too, has X4 do it: the levels (`FOUND`), the gifts of a leak with the
//! values the owner's X4 drew for them, and the end of a deep scan, which every PC does at that player's own turn in the
//! step (`end_of`), where X4's functions find that player as theirs.
//! With the same scan X4 looks whether the player has gone too far from a station that gave wares which vanish then, and
//! takes them out of the pocket. That is told, too (`GONE`): the owner's player keeps them until the record comes.
//! X4 learns levels in one more place: when a radar of the player's has seen new offers of a station. Every PC's radars
//! look at all sectors, but in an owned one the owner's alone count, as for what becomes known (`known`). That is on X4's
//! main thread, where nothing can be told, so the finds wait for the owner's next message.
//! When the place a player is in gets an owner, another one or none, a scan that has begun begins anew on every PC: how far
//! it was only its owner knows. The noise of a leak that was near ends, for X4 makes it of what its last scan found.
//! That the leak itself goes needs nothing here: a script all PCs run does it when it hears of the unlocking (`happened`; whose
//! word that is: `theirs`, `LEAKS`).
//! X4 MARKS A LEAK AS OPEN ON THE PC THAT SCANNED IT, and there alone (READING, 0x71cf10). A save keeps that mark (0x650cd0), the
//! list of offers leaves out what hangs on a closed leak (0x114f180), and a scan looks for closed ones: behind a Resync from
//! another PC's save, or when the place had another owner, the leak could be opened once more. Now that is told, too (`OPENED`).
//! `sown_sc_opened`: so many, the same on every PC.
//! Not covered: when each PC's radars last saw a station's offers (`+0x7410`) is its own; a player in a place of another
//! player's PC does not see the deep scan's bar move and does not hear the sound of a leak that was found.
//! `sown_sc_sum` is made of all that was done by record: equal on all PCs. `X4MP_SECTOR_SCANS=1`, the host's, for a test:
//! also by the rule `far`.
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};

use x4::data::{component, player, universe};
use x4::{Address, Cell, Row, gate, guard, image, lockstep, net};

use super::events::count;
use super::known::Finds;
use super::near::Rule;
use super::passes::is_leak;
use super::stores;
use super::trade::sites::{self, Site};
use super::values::{self, Reader};
use super::wanted::x4s;
use super::{Decides, PLAN, built, decides, leave, local, news, owner_now, price_memory, records, told};
use crate::determinism::attention::view_points::PLAYERS_MAX;
use crate::players::slots::pilot_slots;

/// The switch.
const SWITCH: &CStr = c"X4MP_SECTOR_SCANS";
/// The word news of this kind begins with (`news`).
pub(super) const CODE: u32 = 8;
/// The word behind it: players know some objects better,
const FOUND: u32 = 1;
/// a station's next bonus has its time,
const LATER: u32 = 2;
/// a price of a station's is another one for the player,
const DEAL: u32 = 3;
/// its commission is,
const SHARE: u32 = 4;
/// the player has some of a blueprint,
const PLAN_OF: u32 = 5;
/// a deep scan is over,
const OVER: u32 = 6;
/// the player has gone too far from the station that gave wares which vanish then,
const GONE: u32 = 7;
/// a station has left the sight of a company's radars (`price_memory`),
const SIGHT: u32 = 8;
/// the player has opened a leak.
const OPENED: u32 = 9;

/// X4's functions for the gifts of a leak: when the station gives the next one,
pub(super) const BONUS: u32 = 0x72_5140;
/// a price,
pub(super) const PRICE: u32 = 0x72_3810;
/// a commission,
pub(super) const COMMISSION: u32 = 0x72_3930;
/// a blueprint.
pub(super) const BLUEPRINT: u32 = 0x72_1930;
/// Those for a player who has gone too far from a station: the player needs to hear of it no longer, if nothing else asks
/// for that,
pub(super) const UNHEARD: u32 = 0x71_9cc0;
/// and the wares that vanish go out of the pocket.
pub(super) const TAKE_OUT: u32 = 0x72_e870;
/// The player, the object, how well the player knows it from now on. Whether that is new.
pub(super) type FoundFn = extern "C" fn(Address, Address, i32) -> u8;
/// The player, the station, the gift's name, when.
pub(super) type BonusFn = extern "C" fn(Address, Address, Address, f64);
/// The player, the station, the gift's name, how much, for how long, for which wares, one more yes or no.
pub(super) type PriceFn = extern "C" fn(Address, Address, Address, f32, f64, Address, u8);
/// The same without the last.
pub(super) type CommissionFn = extern "C" fn(Address, Address, Address, f32, f64, Address);
/// The player, the macro, three times the same number.
pub(super) type BlueprintFn = extern "C" fn(Address, Address, f64, f64, f64);
/// The player, the station, one more yes or no.
pub(super) type UnheardFn = extern "C" fn(Address, Address, u8);
/// The player.
pub(super) type TakeOutFn = extern "C" fn(Address);

/// In a player: the object that was found last by looking at it, and the one that is looked at;
const LOOKED_AT: [usize; 2] = [0x7350, 0x7358];
/// when X4 looks again, and since when the player looks at that one;
const LOOKS_AT: [usize; 2] = [0x7390, 0x73a0];
/// how near the nearest leak is, squared, which X4 makes the leak's noise of;
const NEAREST: usize = 0x7370;
/// when a leak may give something again, which a save has, too;
const NEXT_GIFT: usize = 0x7398;
/// the station whose wares that vanish the player has in the pocket;
const POCKET: usize = 0x8_a5f0;
/// how well the player knows what, as `values::entry` looks for it,
const LEVELS: usize = 0x1_3000;
/// and a level in a node of that.
const LEVEL: usize = 0x28;
/// X4's event that says so (the table of U::SignalUnlockFinishedEvent), and where it has the leak's runtime ID;
const IS_DONE: u32 = 0x2ba_6720;
/// see `IS_DONE`
const ITS_LEAK: usize = 0x18;
/// and X4's mark in a leak that is open.
const MARK: usize = 0x2e0;
/// X4's "no time".
const NEVER: f64 = -1.0;
/// X4's "no leak is near".
const NOWHERE: f32 = 1e10;

/// Finds that wait for a message at most: a radar that sees the offers of a large station finds more than a hundred.
const FINDS: usize = 2048;
/// Words of one find in the news: the player, the object, the level.
const WORDS: usize = 5;
/// Finds in one piece of news, which is what goes in one step: behind its length, `CODE`, `FOUND` and their number.
const EACH: usize = (news::WORDS - 4) / WORDS;
/// So many records stay free for all else.
const SPARE: usize = records::ROOM / 2;
/// Where a level stands beside a player's runtime ID.
const LEVEL_AT: u32 = 56;

/// What this PC found: the object, and `with_level` of the player.
static FINDS_HERE: Finds<FINDS> = Finds::new();
/// The deep scans that are over on every PC, until the player's turn: the player's runtime ID, the target's key, the level
/// and 1, or 0 when it was broken off.
static OVERS: Kept = Kept::new();
/// The players whose deep scan this PC has said is over,
static SAID: Kept = Kept::new();
/// and those of whom it has said that they have gone too far from a station.
static SAID_GONE: Kept = Kept::new();
/// Who worked out the place of the player in slot index + 1 after the last step.
static OWNERS: [AtomicU32; PLAYERS_MAX] = [const { AtomicU32::new(0) }; PLAYERS_MAX];
/// By the rule `far`, too.
static ALL: AtomicBool = AtomicBool::new(false);

/// Levels learnt by record: the same on every PC,
static LEARNT: AtomicU64 = AtomicU64::new(0);
/// pieces of news they came in,
static LISTS: AtomicU64 = AtomicU64::new(0);
/// gifts,
static GIVEN: AtomicU64 = AtomicU64::new(0);
/// ends of deep scans,
static ENDED: AtomicU64 = AtomicU64::new(0);
/// players who went too far from a station that gave wares which vanish,
static EMPTIED: AtomicU64 = AtomicU64::new(0);
/// leaks opened,
static OPENS: AtomicU64 = AtomicU64::new(0);
/// scans begun anew under another owner,
static ANEW: AtomicU64 = AtomicU64::new(0);
/// and one number made of all that was done.
static SUM: AtomicU64 = AtomicU64::new(0);
/// What this PC told.
static TOLD: AtomicU64 = AtomicU64::new(0);
/// Finds of this PC's in another one's sectors: that one's count.
static ASIDE: AtomicU64 = AtomicU64::new(0);
/// Finds of what has no key yet: they come again.
static NAMELESS: AtomicU64 = AtomicU64::new(0);
/// Steps in which the finds had to wait.
static WAITS: AtomicU64 = AtomicU64::new(0);
/// Finds there was no room for,
static FULL: AtomicU64 = AtomicU64::new(0);
/// gifts that could not be told and are this PC's alone,
static UNSENT: AtomicU64 = AtomicU64::new(0);
/// what was told of somebody or something this PC does not have,
static MISSING: AtomicU64 = AtomicU64::new(0);
/// and gifts done outside that player's own scope: each must be none.
static UNSCOPED: AtomicU64 = AtomicU64::new(0);

/// Of some players one thing each.
struct Kept([Cell<(u64, u64, u32)>; PLAYERS_MAX]);

impl Kept {
    /// None.
    const fn new() -> Self {
        Self([const { Cell::new((0, 0, 0)) }; PLAYERS_MAX])
    }

    /// That of the player `who`.
    fn place(&self, who: u64) -> Option<&Cell<(u64, u64, u32)>> {
        self.0.iter().find(|own| own.get().0 == who)
    }

    /// `own` is kept, in the place of an older one of the same player.
    fn put(&self, own: (u64, u64, u32)) {
        if let Some(place) = self.place(own.0).or_else(|| self.place(0)) {
            place.set(own);
        }
    }

    /// That of the player `who`, which goes.
    fn take(&self, who: u64) -> Option<(u64, u64, u32)> {
        let place = self.place(who).filter(|_| who != 0)?;
        let own = place.get();
        place.set((0, 0, 0));
        Some(own)
    }

    /// None any longer.
    fn clear(&self) {
        self.0.iter().for_each(|own| own.set((0, 0, 0)));
    }
}

/// A deep scan that is over: its target, and the level the player knows it by from now on; None: it was broken off.
pub(crate) type End = Option<(Address, i32)>;

/// Another session begins.
pub(super) fn forget() {
    let mut text = [0u8; 4];
    let length = net::environment_variable(SWITCH, &mut text) as usize;
    ALL.store(text.get(..length) == Some(b"1"), Relaxed);
    while FINDS_HERE.take().is_some() {}
    OVERS.clear();
    SAID.clear();
    SAID_GONE.clear();
    OWNERS.iter().for_each(|owner| owner.store(0, Relaxed));
    for sum in [&LEARNT, &GIVEN, &ENDED, &EMPTIED, &OPENS, &ANEW, &SUM] {
        sum.store(0, Relaxed);
    }
}

/// What a player finds out is told.
fn is_on() -> bool {
    super::requested() && (ALL.load(Relaxed) || PLAN.rule() == Some(Rule::Near))
}

/// The runtime ID of the live object at `object`.
fn runtime_of(object: Address) -> u64 {
    object.offset(component::RUNTIME_ID.offset).load_plain::<u64>()
}

/// Who works out the place the player at `player` is in.
fn place_of(player: Address) -> Decides {
    if player.is_null() || !is_on() {
        return Decides::Everyone;
    }
    decides(local::sector_key(player.value()))
}

/// Another PC works out the place the player at `player` is in, and looks for that player: this one does not, and has no
/// leak near that player that makes a noise.
pub(crate) fn skips(player: Address) -> bool {
    let is_anothers = place_of(player) == Decides::Elsewhere;
    if is_anothers {
        player.offset(NEAREST).store_plain::<f32>(NOWHERE);
    }
    is_anothers
}

/// This PC works out the place the player at `player` is in, and what X4's scan does now is not what every PC does.
fn tells(player: Address) -> bool {
    !leave::is_everybodys() && !told::is_common() && place_of(player) == Decides::Here
}

/// The deep scan of the player at `player` is another PC's to go on with, or this one has said that it is over.
pub(crate) fn rests(player: Address) -> bool {
    match place_of(player) {
        Decides::Everyone => false,
        Decides::Elsewhere => true,
        Decides::Here => SAID.place(runtime_of(player)).is_some(),
    }
}

/// The deep scan of the player at `player` ends, at `level` or broken off: true, it ends on every PC when that is told, or
/// the player's PC asks again in the next step. False: X4 does it now, as every PC does.
pub(crate) fn says_over(player: Address, target: Address, level: Option<i32>) -> bool {
    if place_of(player) != Decides::Here {
        return false;
    }
    let mark = level.map_or(0, |level| level as u32 + 1);
    if send(OVER, player, leave::key_told(runtime_of(target)), [mark.into(), 0], &[]) {
        SAID.put((runtime_of(player), 0, 0));
    }
    true
}

/// On every PC in the same step, at that player's own turn: the deep scan of the player at `player` is over.
pub(crate) fn end_of(player: Address) -> Option<End> {
    if player.is_null() || !is_on() {
        return None;
    }
    let (_, key, mark) = OVERS.take(runtime_of(player))?;
    let level = mark.checked_sub(1);
    Some(level.and_then(|level| Some((leave::here(key)?, level as i32))))
}

/// Every PC does `run` in the same step, though no record's step is running: nothing of it is told or kept back.
pub(crate) fn as_everybodys(player: Address, run: impl FnOnce()) {
    if place_of(player) == Decides::Everyone {
        return run();
    }
    let as_is = leave::is_as_is();
    leave::as_is(true);
    guard::finally(run, || leave::as_is(as_is));
}

/// Tell that `what` came to the player at `player` of the thing with the key `about`.
fn send(what: u32, player: Address, about: Option<u64>, numbers: [u64; 2], name: &[u8]) -> bool {
    let keys = leave::key_told(runtime_of(player)).zip(about);
    let is_sent = gate::on_frame_thread()
        && keys.is_some_and(|(player, about)| {
            news::send(|out| {
                out.word(CODE);
                out.word(what);
                for long in [player, about, numbers[0], numbers[1]] {
                    out.long(long);
                }
                out.letters(name);
            })
        });
    count(if is_sent { &TOLD } else { &UNSENT });
    is_sent
}

/// X4's scan of the player at `player` posts `event` on them. Does it say that a leak is open? X4 has marked that leak then,
/// here, and where this PC alone scans for the player the others hear of it.
pub(crate) fn posts(player: Address, event: Address) {
    if !tells(player) || event.read::<Address>() != Some(image::address(IS_DONE)) {
        return;
    }
    let leak = event.offset(ITS_LEAK).load_plain::<u64>();
    send(OPENED, player, leave::key_told(leak), [0; 2], &[]);
}

/// Tell that the station with the key `station` has left the sight of the `company`.
pub(super) fn tells_sight(station: u64, company: u32) -> bool {
    gate::on_frame_thread()
        && news::send(|out| {
            out.word(CODE);
            out.word(SIGHT);
            out.long(station);
            out.word(company);
        })
}

/// A leak of `station`'s gives the player at `player` something, here. True: that was told, and comes with the record.
fn is_told(what: u32, player: Address, about: Option<u64>, numbers: [u64; 2], name: Address) -> bool {
    if !tells(player) {
        return false;
    }
    let letters = if name.is_null() { None } else { values::letters(name, 0) };
    if letters.is_none() && !name.is_null() {
        count(&UNSENT);
        return false;
    }
    send(what, player, about, numbers, letters.as_ref().map_or(b"".as_slice(), values::Letters::bytes))
}

/// What every PC knows the live object at `object` by.
fn key_of(object: Address) -> Option<u64> {
    leave::key_told(runtime_of(object))
}

/// X4's scan of a player's gives a station the time of its next bonus, behind the time for the player's next gift.
pub(super) extern "C" fn on_bonus(player: Address, station: Address, name: Address, when: f64) {
    let next = player.offset(NEXT_GIFT).load_plain::<u64>();
    if !is_told(LATER, player, key_of(station), [when.to_bits(), next], name) {
        x4s::<BonusFn>(BONUS)(player, station, name, when);
    }
}

/// It changes a price.
pub(super) extern "C" fn on_price(
    player: Address,
    station: Address,
    name: Address,
    much: f32,
    long: f64,
    wares: Address,
    is_more: u8,
) {
    if !is_told(DEAL, player, key_of(station), [much.to_bits().into(), long.to_bits()], name) {
        x4s::<PriceFn>(PRICE)(player, station, name, much, long, wares, is_more);
    }
}

/// It changes a commission.
pub(super) extern "C" fn on_commission(
    player: Address,
    station: Address,
    name: Address,
    much: f32,
    long: f64,
    wares: Address,
) {
    if !is_told(SHARE, player, key_of(station), [much.to_bits().into(), long.to_bits()], name) {
        x4s::<CommissionFn>(COMMISSION)(player, station, name, much, long, wares);
    }
}

/// It gives a part of a blueprint.
pub(super) extern "C" fn on_blueprint(player: Address, plan: Address, much: f64, more: f64, most: f64) {
    let name = if plan.is_null() { None } else { stores::name_of(plan) };
    if !is_told(PLAN_OF, player, name, [much.to_bits(), 0], Address::NULL) {
        x4s::<BlueprintFn>(BLUEPRINT)(player, plan, much, more, most);
    }
}

/// X4's scan finds the player at `player` too far from the `station` whose wares that vanish are in the pocket, and has
/// just forgotten that station. Where that is told, the player has it again until the record comes: another station's wares
/// take the place of these then as on every other PC.
pub(super) extern "C" fn on_unheard(player: Address, station: Address, more: u8) {
    if !tells(player) {
        return x4s::<UnheardFn>(UNHEARD)(player, station, more);
    }
    let own = runtime_of(player);
    player.offset(POCKET).store_plain::<u64>(runtime_of(station));
    if SAID_GONE.place(own).is_none() && send(GONE, player, key_of(station), [0; 2], &[]) {
        SAID_GONE.put((own, 0, 0));
    }
}

/// Right behind `on_unheard`: X4 takes the wares out, but where that is told.
pub(super) extern "C" fn on_take_out(player: Address) {
    if player.offset(POCKET).load_plain::<u64>() == 0 {
        x4s::<TakeOutFn>(TAKE_OUT)(player);
    }
}

/// A player who has wares of the station `held` in the pocket (0: of none) has gone too far from the station `left` (None:
/// there is none any longer): they go. Those of another station took the place of the others when they came.
pub(super) fn is_emptied(held: u64, left: Option<u64>) -> bool {
    held == 0 || left == Some(held)
}

/// Every PC in the same step: the player at `player` has gone too far from `station`.
fn empty(player: Address, station: Option<Address>) {
    let held = player.offset(POCKET);
    if !is_emptied(held.load_plain::<u64>(), station.map(runtime_of)) {
        return;
    }
    held.store_plain::<u64>(0);
    if let Some(station) = station {
        x4s::<UnheardFn>(UNHEARD)(player, station, 0);
    }
    x4s::<TakeOutFn>(TAKE_OUT)(player);
}

/// How well the player at `player` knows the object `runtime`; -1: not at all.
fn level_of(player: Address, runtime: u64) -> i32 {
    values::entry(player.offset(LEVELS), runtime).map_or(-1, |node| node.offset(LEVEL).load_plain::<i32>())
}

/// The runtime ID of a player and a level in one number; None: they do not fit.
pub(super) fn with_level(player: u64, level: i32) -> Option<u64> {
    let level = u8::try_from(level).ok()?;
    (player >> LEVEL_AT == 0).then_some(player | u64::from(level) << LEVEL_AT)
}

/// See `with_level`.
pub(super) fn split(own: u64) -> (u64, u32) {
    (own & ((1 << LEVEL_AT) - 1), (own >> LEVEL_AT) as u32)
}

/// A player finds out about an object, on any thread of X4's.
pub(super) extern "C" fn on_found(player: Address, object: Address, level: i32) -> u8 {
    let x4s_own = || sites::original::<FoundFn>(Site::Found)(player, object, level);
    if object.is_null() || !is_on() || leave::is_everybodys() || told::is_common() {
        return x4s_own();
    }
    match decides(local::sector_key(object.value())) {
        Decides::Everyone => return x4s_own(),
        Decides::Elsewhere => {
            count(&ASIDE);
            return 0;
        }
        Decides::Here => {}
    }
    let runtime = runtime_of(object);
    if level <= level_of(player, runtime) {
        return 0;
    }
    let is_kept = with_level(runtime_of(player), level).is_some_and(|own| FINDS_HERE.add(runtime, own));
    if !is_kept {
        count(&FULL);
    }
    is_kept.into()
}

/// The owner, after a step: what was found goes now, as much as one piece of news holds.
fn say_found() {
    if records::free() < SPARE {
        count(&WAITS);
        return;
    }
    let mut own = [(0u64, 0u64); EACH];
    let mut many = 0;
    while many < EACH {
        let Some(found) = FINDS_HERE.take() else { break };
        if !own[..many].contains(&found) {
            own[many] = found;
            many += 1;
        }
    }
    let named = own.map(|(runtime, with)| {
        let (player, level) = split(with);
        let keys = if player == 0 { None } else { leave::key_told(player).zip(leave::key_told(runtime)) };
        keys.map(|(player, key)| (player, key, level))
    });
    let named = &named[..many];
    let whole = named.iter().flatten().count();
    NAMELESS.fetch_add((many - whole) as u64, Relaxed);
    if whole == 0 {
        return;
    }
    let is_sent = news::send(|out| {
        out.word(CODE);
        out.word(FOUND);
        out.word(whole as u32);
        for &(player, key, level) in named.iter().flatten() {
            out.long(player);
            out.long(key);
            out.word(level);
        }
    });
    if is_sent {
        count(&TOLD);
    } else {
        count(&WAITS);
        own[..many].iter().for_each(|&(runtime, with)| _ = FINDS_HERE.add(runtime, with));
    }
}

/// The player in slot `slot`, inside every slot's scope too; null: nobody is seated there.
pub(super) fn player_in(slot: u32) -> Address {
    if slot != 1 {
        return pilot_slots::slot_player(slot);
    }
    pilot_slots::set_aside().unwrap_or_else(x4s_player)
}

/// The player X4 has as its own at the moment: inside the scope of another slot that one's, else slot 1's.
pub(super) fn x4s_player() -> Address {
    let world = image::load_global(&universe::global::INSTANCE);
    if world.is_null() { world } else { world.offset(universe::PLAYER.offset).load_plain::<Address>() }
}

/// Every PC, after each step.
pub(super) fn say() {
    if !is_on() {
        return;
    }
    for (slot, last) in (1..).zip(&OWNERS) {
        let player = player_in(slot);
        let owner = if player.is_null() { 0 } else { owner_now(local::sector_key(player.value())) };
        if last.swap(owner, Relaxed) != owner && !player.is_null() {
            begin_anew(player);
        }
    }
    say_found();
}

/// Every PC in the same step: another PC than before works out where the player at `player` is, or all do. What that
/// player is looking at is looked at from the beginning. The wares that vanish stay in the pocket: whoever looks from now
/// on finds out when the player is too far from their station.
fn begin_anew(player: Address) {
    count(&ANEW);
    for at in LOOKED_AT {
        player.offset(at).store_plain::<u64>(0);
    }
    player.offset(NEAREST).store_plain::<f32>(NOWHERE);
    for at in LOOKS_AT.into_iter().chain([player::SCAN_GRACE_UNTIL]) {
        player.offset(at).store_plain::<f64>(NEVER);
    }
    player.offset(player::SCAN_PROGRESS).store_plain::<f32>(0.0);
}

/// `run` in the scope of the slot of the player at `player`, as X4's scan of that player runs.
pub(super) fn in_scope(player: Address, run: impl FnOnce()) {
    let slot = (2..=PLAYERS_MAX as u32).find(|&slot| pilot_slots::slot_player(slot) == player);
    let is_in = slot.is_some_and(pilot_slots::scope_enter);
    UNSCOPED.fetch_add(u64::from(slot.is_some() && !is_in), Relaxed);
    guard::finally(run, || {
        if let Some(slot) = slot.filter(|_| is_in) {
            UNSCOPED.fetch_add(u64::from(!pilot_slots::scope_leave(slot)), Relaxed);
        }
    });
}

/// Every PC adds `own` to the number made of all that was done.
fn add(own: [u64; 4]) {
    let [who, about, much, more] = own;
    SUM.store(lockstep::seed(SUM.load(Relaxed), gate::tick(), who, about, much, more), Relaxed);
}

/// Every PC in the same step: this came to a player. What came of it, None when it is not whole.
pub(super) fn go(mut from: Reader<'_>) -> Option<&'static AtomicU64> {
    let what = from.word()?;
    if what == FOUND {
        return learn(from);
    }
    if what == SIGHT {
        let (station, company) = (from.long()?, from.word()?);
        add([station, company.into(), SIGHT.into(), 0]);
        price_memory::go(station, company);
        return Some(&LISTS);
    }
    let [who, about, much, more] = [from.long()?, from.long()?, from.long()?, from.long()?];
    let name = from.letters()?;
    add([who ^ u64::from(what), about, much, more ^ values::hash(name)]);
    let Some(player) = leave::here(who) else {
        return Some(&MISSING);
    };
    if what == OVER {
        SAID.take(runtime_of(player));
        OVERS.put((runtime_of(player), about, much as u32));
        return Some(&ENDED);
    }
    if what == OPENED {
        // A script may have taken it away by now.
        if let Some(leak) = leave::here(about).filter(|&own| is_leak(own)) {
            leak.offset(MARK).store_plain::<u8>(1);
        }
        return Some(&OPENS);
    }
    if what == GONE {
        SAID_GONE.take(runtime_of(player));
        let go = || {
            empty(player, leave::here(about));
            0
        };
        in_scope(player, || _ = built::with_word(who, about, go));
        return Some(&EMPTIED);
    }
    let thing = if what == PLAN_OF { stores::macro_of(about) } else { leave::here(about) };
    let Some(thing) = thing else {
        return Some(&MISSING);
    };
    let (text, no_wares) = (values::string(name), [0u64; 2]);
    let name = Address::new(text.as_ptr().expose_provenance());
    let wares = Address::new(no_wares.as_ptr().expose_provenance());
    let (part, long, number) = (f32::from_bits(much as u32), f64::from_bits(more), f64::from_bits(much));
    let give = || {
        match what {
            LATER => {
                player.offset(NEXT_GIFT).store_plain::<f64>(long);
                x4s::<BonusFn>(BONUS)(player, thing, name, number);
            }
            DEAL => x4s::<PriceFn>(PRICE)(player, thing, name, part, long, wares, 0),
            SHARE => x4s::<CommissionFn>(COMMISSION)(player, thing, name, part, long, wares),
            PLAN_OF => x4s::<BlueprintFn>(BLUEPRINT)(player, thing, number, number, number),
            _ => count(&MISSING),
        }
        0
    };
    in_scope(player, || _ = built::with_word(who, about, give));
    Some(&GIVEN)
}

/// Every PC in the same step: players know these objects better.
fn learn(mut from: Reader<'_>) -> Option<&'static AtomicU64> {
    for _ in 0..from.word()? {
        let (who, key, level) = (from.long()?, from.long()?, from.word()?);
        add([who, key, level.into(), 0]);
        let Some((player, object)) = leave::here(who).zip(leave::here(key)) else {
            count(&MISSING);
            continue;
        };
        sites::original::<FoundFn>(Site::Found)(player, object, level as i32);
        count(&LEARNT);
    }
    Some(&LISTS)
}

/// The part of the `PERF_NEAR` row. The first eight are the same on every PC.
pub(super) fn fields(row: &mut Row<'_>) {
    for (name, value) in [
        ("sown_sc_learnt", &LEARNT),
        ("sown_sc_lists", &LISTS),
        ("sown_sc_given", &GIVEN),
        ("sown_sc_ended", &ENDED),
        ("sown_sc_emptied", &EMPTIED),
        ("sown_sc_opened", &OPENS),
        ("sown_sc_anew", &ANEW),
    ] {
        row.u64(name, value.load(Relaxed));
    }
    row.hex64("sown_sc_sum", SUM.load(Relaxed));
    for (name, value) in [
        ("sown_sc_told", &TOLD),
        ("sown_sc_aside", &ASIDE),
        ("sown_sc_nameless", &NAMELESS),
        ("sown_sc_waits", &WAITS),
        ("sown_sc_full", &FULL),
        ("sown_sc_unsent", &UNSENT),
        ("sown_sc_missing", &MISSING),
        ("sown_sc_unscoped", &UNSCOPED),
    ] {
        row.u64(name, value.load(Relaxed));
    }
}
