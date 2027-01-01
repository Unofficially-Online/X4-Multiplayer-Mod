//! A sector that is handed over stands still for X4's pathing pass, too. The pass goes over every ship of the world and works
//! out, for a far one in one step of twelve, where it flies next. Behind a sector's last turn every PC did that for itself,
//! until the sector was nobody's, and it did not come out alike (MEASURED in two games with a join: 42 of 59 proofs found
//! ships that were otherwise, nearly always in how they fly and steer alone). That cost 65 turns more for 71 sectors, and
//! once the owner had a zone more that nobody was told of, and the PCs parted (s82-pairs; that the pass had made it is
//! READING).
//!
//! X4 has another way for a far ship in the steps between: it carries over what there is, works nothing out and makes
//! nothing. A ship of a sector that is handed over goes that way in its own step as well. The far ships' flight model keeps
//! the time of its last turn in full, and flies all that has gone by since in its next one (READING): so a ship loses no way
//! by it, but the first step behind the hand-over takes it as far as it would have flown meanwhile. That time is in the
//! flight a turn tells, and in what `equal` compares: they all go as far.
//!
//! That holds on the owner's PC from the reading of the closing turn, on the others from the step its first part is done in
//! (`turns::all_shut`), and on all until the sector is nobody's. In between it may have turns more: each finds the ships as
//! the one before left them. An ordinary turn stops no ship: X4 takes a far ship's place from what the pass wrote, so the
//! owner's would fly slower, and on another player's map they would stand and jump.
//! Nor does one stop in a sector that flies while it is handed over (`flies`). On the PCs that are some steps behind there
//! it is flown on through them when the sector is theirs (`missed`), its turns too; till then nothing of it changes in the
//! pass, not even a way point whose time is over by now: it was not when the ship came there (`Paused::holds`).
//! SUCH A SHIP DOES NOT SLEEP. The register of the ships that sleep leaves one out whose visit would write nothing, and by X4's
//! cheap visit that is so for most of these. But the two banks change places in every pass, and what a full update alone writes
//! has to change places with them (`onward::stays`): of a ship that was left out the wrong bank said it from then on, its next
//! full update went on from the wrong one, and it flew otherwise. MEASURED in near19-meet and near19-shot, the lines `+` of 16
//! far ships each: 9 and 4 were otherwise in just these numbers when all were level, alike to the last bit before; five of them
//! had the two exchanged, three without any update between. That they had slept is READING. `sown_wy_still`: ships that were to
//! stay as they are, one a step, `sown_wy_stayed`: those that did. The two alike: no such ship was left out.
//! Which sectors they are is written down right before a pass is released, on the frame thread: what changes while it runs
//! counts for the next one.
//! `X4MP_SECTOR_PAUSED`, the same on all PCs: 0 lets the pass go on there, for a comparison. 2 stops it only from the reading
//! of such a turn until the last part of it is done: from there on the ships are the same on every PC, and nobody sees
//! them stand on the map longer than a turn takes. Which of the two is needed the games have to say.
//! The register of the ships that sleep (`v3_register`) goes by a ship's own turn all the same and visits it then: a sleeper
//! may not sleep past the end of its first way point.
//!
//! Not quite still: X4 drops a way point whose time is over in any step, on every PC in the same one.
//! Not covered: a ship on another flight model than the far ships', which X4 works out in full in any step (`sown_wy_full`);
//! one without a way that is given one meanwhile, which X4 begins at once; one X4 looks at in every step (a player is near,
//! and such a sector has no owner for long; `sown_wy_near`); the Linux game's own pass.
//!
//! `X4MP_SECTOR_FAR_TURNS` (2 or 3, the same on all PCs; else off): a far ship in a sector that ANOTHER PC decides for has its
//! turn in one of so many of its steps of twelve, and goes the way of a ship that stands in the others: two seconds at
//! most. Every PC worked out every far ship of the world all the same (MEASURED: 9,930 ships in the pass with sharing,
//! 9,919 without), though the owner's turn writes over it. By the head's second paragraph it loses no way by that; it is
//! up to 12 * (N - 1) steps behind.
//! The owner flies its own ships as ever. None rests while this PC shows a menu over the whole screen (the map), none in the
//! sector of what its player has selected, and none whose way point ends before its next turn or that asks for another
//! space: X4 acts on those in the turn. None of a formation: its ships may lie in two sectors, and one of a sector that
//! every PC works out goes by where its leader is (`sown_wy_wings`). Which PC shows a map is its own, and so is what it keeps of such a sector between
//! two of the owner's turns; nothing all PCs must have alike reads that (READING of four of us; the games have to say it).
//! None rests where a player is, whoever it is, or is about to be (`has_player`): by the rule `near` such a sector has an
//! owner. `sown_wy_players` counts these sectors, one a step.
//! In the step a sector is nobody's again it is not `Elsewhere` any more: the ships have every turn from that step on; and
//! from the one it is handed over in, when it flies till it opens (`flies`).
//! OPEN: a ship this PC's autopilot flies to without having it selected.
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::data::{component, linear_flight_control_model, navigation_agent, sector};
use x4::{Address, Row, gate, image, lockstep, net};

use super::plan::NAMED_MAX;
use super::{Decides, PLAN, decides, everybodys, flies, leave, local, missed, onward, spent, travel, turns};
use crate::determinism::attention::view_points;
use crate::determinism::navigation::path_parallel::fast_cheap::AGENT_FLAG_F7A;
use crate::determinism::navigation::path_stamp;
use crate::perf::ab::{self, Change};
use crate::players::input::pilot_stock_view;
use crate::presentation::ui::ui_frames;

/// The switch: see the head.
const SWITCH: &CStr = c"X4MP_SECTOR_PAUSED";
/// One of so many turns of a ship another PC decides for: see the head.
const FAR_TURNS: &CStr = c"X4MP_SECTOR_FAR_TURNS";
/// The steps from one turn of a far ship to its next.
const TURN: u64 = 12;
/// The game time that is surely over before twelve steps are, with room for a faster game (`v3_register`).
const SOON: f64 = 2.0;
/// X4's "no time".
const NO_TIME: f64 = -0.9999;
/// A way point's end.
const WAY_POINT_ENDS: usize = 0x80;
/// Parents from a ship up to its sector, at most.
const PARENTS: usize = 16;

/// The switch is not off,
static IS_ON: AtomicBool = AtomicBool::new(false);
/// and it is 2.
static FOR_TURNS: AtomicBool = AtomicBool::new(false);
/// Where those sectors are in memory, in rising order: for the pass that runs, or is released next.
static STAND: [AtomicUsize; NAMED_MAX] = [const { AtomicUsize::new(0) }; NAMED_MAX];
/// How many.
static COUNT: AtomicUsize = AtomicUsize::new(0);
/// Those of them whose far ships stay as they are, as `STAND`,
static HELD_IN: [AtomicUsize; NAMED_MAX] = [const { AtomicUsize::new(0) }; NAMED_MAX];
/// how many,
static HELD_COUNT: AtomicUsize = AtomicUsize::new(0);
/// and how many ships did, one a step: this PC's own number.
static HELD_FAR: AtomicU64 = AtomicU64::new(0);
/// `X4MP_SECTOR_FAR_TURNS`; 0: off.
static ONE_OF: AtomicU64 = AtomicU64::new(0);
/// Where the sectors another PC decides for are in memory, as `STAND`,
static AWAY: [AtomicUsize; NAMED_MAX] = [const { AtomicUsize::new(0) }; NAMED_MAX];
/// how many (0 while this PC shows a menu over the whole screen),
static AWAY_COUNT: AtomicUsize = AtomicUsize::new(0);
/// and which steps of twelve the pass is in.
static ROUND: AtomicU64 = AtomicU64::new(0);
/// Turns of ships there that were left out,
static RESTED: AtomicU64 = AtomicU64::new(0);
/// those they had though it was not theirs, for a way point ends or another space is asked for,
static DUE: AtomicU64 = AtomicU64::new(0);
/// or for they fly in a formation,
static WINGS: AtomicU64 = AtomicU64::new(0);
/// those they had,
static FLEW: AtomicU64 = AtomicU64::new(0);
/// steps in which such a menu was shown,
static SHOWN: AtomicU64 = AtomicU64::new(0);
/// and sectors another PC decides for in which every ship had its turns for a player's sake, one a step.
static PLAYERS: AtomicU64 = AtomicU64::new(0);
/// Turns of ships that were left out,
static KEPT: AtomicU64 = AtomicU64::new(0);
/// of these, ships X4 works out in full all the same,
static FULL: AtomicU64 = AtomicU64::new(0);
/// and ships X4 looks at in every step though their sector stands, one a step.
static NEAR: AtomicU64 = AtomicU64::new(0);
/// Ships that were to stay as they are, one a step,
static STILL: AtomicU64 = AtomicU64::new(0);
/// and those that did: see the head.
static STAYED: AtomicU64 = AtomicU64::new(0);
/// Those stay as they are (`flies::may_close`).
static HOLDS: AtomicBool = AtomicBool::new(false);

/// Another session begins.
pub(super) fn forget() {
    let mut text = [0u8; 2];
    let length = net::environment_variable(SWITCH, &mut text) as usize;
    let text = text.get(..length);
    IS_ON.store(text != Some(b"0"), Relaxed);
    FOR_TURNS.store(text == Some(b"2"), Relaxed);
    [&COUNT, &HELD_COUNT].into_iter().for_each(|own| own.store(0, Relaxed));
    [&HELD_FAR, &STILL, &STAYED].into_iter().for_each(|own| own.store(0, Relaxed));
    let mut turns = [0u8; 2];
    let length = net::environment_variable(FAR_TURNS, &mut turns) as usize;
    ONE_OF.store(one_of(turns.get(..length).unwrap_or_default()), Relaxed);
    AWAY_COUNT.store(0, Relaxed);
}

/// The switch's text: 2 or 3, everything else is off.
pub(super) const fn one_of(text: &[u8]) -> u64 {
    match text {
        &[digit @ b'2'..=b'3'] => (digit - b'0') as u64,
        _ => 0,
    }
}

/// The frame thread, right before a pass is released: no other thread works for it.
pub(crate) fn before_pass() {
    missed::pass_begins();
    spent::before_pass();
    everybodys::before_pass();
    HOLDS.store(flies::may_close(), Relaxed);
    let mut stand = [0; NAMED_MAX];
    let mut held = [0; NAMED_MAX];
    let [mut stands, mut helds] = [0; 2];
    if super::requested() && IS_ON.load(Relaxed) {
        for key in turns::all_shut(FOR_TURNS.load(Relaxed)).filter(|&key| !flies::has_ways(key)) {
            let Some(own) = leave::here(key).filter(|_| stands < NAMED_MAX) else { continue };
            stand[stands] = own.value();
            stands += 1;
            if flies::are_flown_on(key) {
                held[helds] = own.value();
                helds += 1;
            }
        }
    }
    // The release is behind this, and the pass begins behind the release.
    for (own, all, count) in
        [(&mut stand[..stands], &STAND, &COUNT), (&mut held[..helds], &HELD_IN, &HELD_COUNT)]
    {
        own.sort_unstable();
        all.iter().zip(&*own).for_each(|(to, &own)| to.store(own, Relaxed));
        count.store(own.len(), Relaxed);
    }
    if ONE_OF.load(Relaxed) != 0 {
        away(ab::on(Change::SectorFar));
    }
}

/// The same for the sectors another PC decides for; none while the part is off (`X4MP_AB_OF=sector_far`).
fn away(is_on: bool) {
    let mut all = [0; NAMED_MAX];
    let mut count = 0;
    let shown = ui_frames::fullscreen_menu_open();
    SHOWN.fetch_add(u64::from(shown), Relaxed);
    if super::requested() && !shown && is_on {
        let seen = selected();
        let keys = (0..PLAN.count()).filter_map(|place| PLAN.named(place)).map(|(key, _)| key);
        // One that flies while it is handed over keeps its owner, and does the same on every PC: every ship has its turns.
        let elsewhere =
            |&key: &u64| decides(key) == Decides::Elsewhere && !flies::is_so(key) && !has_player(key);
        let away = keys.filter(elsewhere).filter_map(leave::here);
        for (to, own) in all.iter_mut().zip(away.filter(|&own| Some(own) != seen)) {
            *to = own.value();
            count += 1;
        }
    }
    all[..count].sort_unstable();
    AWAY.iter().zip(&all[..count]).for_each(|(to, &own)| to.store(own, Relaxed));
    ROUND.store(gate::tick() / TURN, Relaxed);
    AWAY_COUNT.store(count, Relaxed); // as `COUNT`
}

/// A player is in the sector `key`, which another PC decides for, or is about to be. The same on every PC.
fn has_player(key: u64) -> bool {
    let has = turns::is_played(key) || PLAN.place_of(key).is_some_and(travel::is_awaited);
    PLAYERS.fetch_add(has.into(), Relaxed);
    has
}

/// The sector of what this PC's player has selected.
fn selected() -> Option<Address> {
    let target = pilot_stock_view::soft_target(view_points::local_slot_now());
    leave::here(target).and_then(|own| local::sector_of(own.value()))
}

/// A way point that ends at `ends` is over, or may be, before a ship that rests at `now` has its next turn, `one_of` turns
/// on at most.
pub(super) fn ends_before(ends: f64, now: f64, one_of: u64) -> bool {
    ends > NO_TIME && ends < now + SOON * (one_of + 1) as f64
}

/// The ship of `agent` has to have its turn: its first way point ends soon, or it asks for another space.
fn is_due(agent: Address, now: f64, one_of: u64) -> bool {
    let first = agent.offset(navigation_agent::PATH_FIRST);
    let (first, end) = (first.load_plain::<Address>(), first.offset(8).load_plain::<Address>());
    agent.offset(AGENT_FLAG_F7A).load_plain::<u8>() != 0
        || first != end && ends_before(first.offset(WAY_POINT_ENDS).load_plain::<f64>(), now, one_of)
}

/// A ship with `key` rests in its turn of `round`, when it has one of `one_of`: which one is spread over the ships, in
/// another way than their steps of twelve are.
pub(super) fn is_rest(key: u64, round: u64, one_of: u64) -> bool {
    !((lockstep::mix(key) / TURN).wrapping_add(round)).is_multiple_of(one_of)
}

/// What a task says of a ship that has no update in a pass, and is not left out either: it is where it was behind it.
pub(crate) const HELD: u8 = 2;

/// A pass at a ship that is `HELD`: any of its threads.
pub(crate) fn stays(agent: Address) {
    STAYED.fetch_add(1, Relaxed);
    onward::stays(agent);
}

/// A ship that `waits` for its turn, and of which a task says `cheap`, may be left out of the pass when its visit would write
/// nothing: not one that is `HELD` (see the head).
#[inline(always)]
pub(crate) const fn may_sleep(waits: bool, cheap: u8) -> bool {
    waits && cheap != HELD
}

/// One pass, on its own thread.
pub(crate) struct Paused {
    /// How many sectors stand,
    count: usize,
    /// and in how many of them the far ships stay as they are.
    held_in: usize,
    /// X4's functions of a sector: what tells one.
    sectors: usize,
    /// The same of the far ships' flight model.
    models: usize,
    /// See the counters.
    kept: u64,
    /// The same.
    held: u64,
    /// The same.
    still: u64,
    /// The same.
    full: u64,
    /// The same.
    near: u64,
    /// How many sectors another PC decides for,
    away: usize,
    /// one of so many turns there,
    one_of: u64,
    /// which this is,
    round: u64,
    /// and the game time of the last step.
    now: f64,
    /// See `HOLDS`.
    holds: bool,
    /// See the counters.
    rested: u64,
    /// The same.
    flew: u64,
    /// The same.
    due: u64,
    /// The same.
    wings: u64,
}

impl Paused {
    /// Of the pass that begins.
    pub(crate) fn begin() -> Self {
        let count = COUNT.load(Relaxed);
        let away = AWAY_COUNT.load(Relaxed);
        let at = |rva: u32| if image::mapped(rva) { image::address(rva).value() } else { 0 };
        let (sectors, models) = match count + away {
            0 => (0, 0),
            _ => (at(sector::global::VTABLE.rva), at(linear_flight_control_model::global::VTABLE.rva)),
        };
        // No sector would be known by it.
        let (count, away) = if sectors == 0 { (0, 0) } else { (count, away) };
        let (one_of, round) = (ONE_OF.load(Relaxed).max(1), ROUND.load(Relaxed));
        let now = path_stamp::STATE.step.now.get();
        Self {
            count,
            held_in: if count == 0 { 0 } else { HELD_COUNT.load(Relaxed) },
            sectors,
            models,
            kept: 0,
            held: 0,
            still: 0,
            full: 0,
            near: 0,
            away,
            one_of,
            round,
            now,
            holds: HOLDS.load(Relaxed),
            rested: 0,
            flew: 0,
            due: 0,
            wings: 0,
        }
    }

    /// The far ship of `agent`, whose turns go by `key`, has its turn in this step, and rests in it: another PC decides for
    /// its sector. Not one of another flight model than the far ships': X4 would work it out in full all the same; nor one
    /// of a formation (`in_wing`).
    #[inline]
    pub(crate) fn rests(&mut self, agent: usize, key: u64, in_wing: bool) -> bool {
        if self.away == 0 || key == 0 {
            return false;
        }
        let at = Address::new(agent);
        if !self.is_among(&AWAY[..self.away], at) || !self.is_far_model(at) {
            return false;
        }
        if !is_rest(key, self.round, self.one_of) {
            self.flew += 1;
            return false;
        }
        if in_wing {
            self.wings += 1;
            return false;
        }
        let is_due = is_due(at, self.now, self.one_of);
        self.due += u64::from(is_due);
        self.rested += u64::from(!is_due);
        !is_due
    }

    /// The ship of `agent` flies by the far ships' model.
    fn is_far_model(&self, agent: Address) -> bool {
        let model = agent.offset(navigation_agent::FLIGHT_MODEL).load_plain::<Address>();
        !model.is_null() && model.load_plain::<usize>() == self.models
    }

    /// The far ship of `agent` stays as it is, whether it has its turn or not (`HELD`): it is behind, and is flown on through the
    /// steps it missed.
    #[inline]
    pub(crate) fn holds(&mut self, agent: usize) -> bool {
        let holds = self.held_in != 0 && self.is_among(&HELD_IN[..self.held_in], Address::new(agent));
        self.held += u64::from(holds);
        self.still += u64::from(holds);
        holds
    }

    /// The ship of `agent` has its turn in this step, and has it not, for its sector stands.
    #[inline]
    pub(crate) fn keeps(&mut self, agent: usize) -> bool {
        let keeps = self.count != 0 && self.is_in_one(Address::new(agent));
        if keeps {
            let model = Address::new(agent).offset(navigation_agent::FLIGHT_MODEL).load_plain::<Address>();
            self.kept += 1;
            self.full += u64::from(!model.is_null() && model.load_plain::<usize>() != self.models);
        }
        keeps
    }

    /// The ship of `agent` is looked at in every step: how, as a task says it (0: in full). `HELD` where its sector
    /// stands and may have flown before: it would fly on there without its sector, and on this PC alone.
    #[inline]
    pub(crate) fn near(&mut self, agent: usize) -> u8 {
        let stands = self.count != 0 && self.is_in_one(Address::new(agent));
        self.near += u64::from(stands);
        let holds = stands && self.holds;
        self.still += u64::from(holds);
        if holds { HELD } else { 0 }
    }

    /// The sector the ship of `agent` lies in stands.
    fn is_in_one(&self, agent: Address) -> bool {
        self.is_among(&STAND[..self.count], agent)
    }

    /// The sector the ship of `agent` lies in is among `all`, which rise.
    fn is_among(&self, all: &[AtomicUsize], agent: Address) -> bool {
        let ship = agent.offset(navigation_agent::COMPONENT).load_plain::<Address>();
        let own = sector_of(ship, self.sectors);
        own != 0 && has(all, own)
    }

    /// The counts.
    pub(crate) fn done(&self) {
        KEPT.fetch_add(self.kept, Relaxed);
        HELD_FAR.fetch_add(self.held, Relaxed);
        STILL.fetch_add(self.still, Relaxed);
        FULL.fetch_add(self.full, Relaxed);
        NEAR.fetch_add(self.near, Relaxed);
        RESTED.fetch_add(self.rested, Relaxed);
        FLEW.fetch_add(self.flew, Relaxed);
        DUE.fetch_add(self.due, Relaxed);
        WINGS.fetch_add(self.wings, Relaxed);
    }
}

/// The sector the live object at `own` lies in, the first above it with the functions `sectors`; 0: none.
pub(super) fn sector_of(own: Address, sectors: usize) -> usize {
    let mut at = own;
    for _ in 0..PARENTS {
        if at.is_null() {
            return 0;
        }
        if at.load_plain::<usize>() == sectors {
            return at.value();
        }
        at = at.offset(component::PARENT.offset).load_plain::<Address>();
    }
    0
}

/// `own` is among `all`, which rise.
pub(super) fn has(all: &[AtomicUsize], own: usize) -> bool {
    all.binary_search_by(|one| one.load(Relaxed).cmp(&own)).is_ok()
}

/// Far ships that stayed as they were, one a step.
pub(super) fn held_far() -> u64 {
    HELD_FAR.load(Relaxed)
}

/// The part of the `PERF_LAST` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.uint("sown_wy_stand", COUNT.load(Relaxed) as u32);
    row.u64("sown_wy_kept", KEPT.load(Relaxed));
    row.u64("sown_wy_full", FULL.load(Relaxed));
    row.u64("sown_wy_near", NEAR.load(Relaxed));
    row.u64("sown_wy_still", STILL.load(Relaxed));
    row.u64("sown_wy_stayed", STAYED.load(Relaxed));
    let one_of = ONE_OF.load(Relaxed);
    if one_of != 0 {
        row.u64("sown_wy_one_of", one_of);
        row.uint("sown_wy_away", AWAY_COUNT.load(Relaxed) as u32);
        row.u64("sown_wy_rested", RESTED.load(Relaxed));
        row.u64("sown_wy_flew", FLEW.load(Relaxed));
        row.u64("sown_wy_due", DUE.load(Relaxed));
        row.u64("sown_wy_wings", WINGS.load(Relaxed));
        row.u64("sown_wy_shown", SHOWN.load(Relaxed));
        row.u64("sown_wy_players", PLAYERS.load(Relaxed));
    }
}
