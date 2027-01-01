//! WHAT X4 MAKES THE PICTURES OF ITS SMALL TRAFFIC OF IS THE SAME ON EVERY PC WHEN A SECTOR OPENS.
//! X4 keeps groups for each zone's traffic: whose it is, of which jobs, how many, from when and until when. When a zone is switched
//! on it goes through them in their order and throws dice for each picture: which way, how far along. A picture near a player
//! becomes a real ship. So the ships are the same on every PC only where the groups are, and their order.
//! MEASURED (kit 0511: near11-shapes 3,781, hl11-near 4,929, docks11-both 2,101): PCs that had begun a sector's traffic anew together
//! (`craft`) switched one zone on in the same step, with the same lanes, and had other pictures on them: 958 and 947 in
//! hl11-near. Some steps later one PC had ships the other did not have, and the worlds parted.
//! READING of X4: it treats a zone's groups in one way where its traffic is on and in another where it is off, and while a
//! sector has an owner it is on at the owner's PC alone:
//! - Something large came into the zone or left it: where it is on, the old traffic runs out and a new one begins, from that
//!   moment on; where it is off the old one stays and has always run.
//! - The jobs' groups are renewed: where it is on the old ones stay until their last ship is through, elsewhere they are gone
//!   at once.
//! - The groups that belong to a station's parts stand in the order of the parts' runtime IDs, and what was made in an owner's
//!   sector has other ones on each PC.
//! That this parted those three games is INFERENCE: the log did not show the groups. It does now.
//! So in the last of the steps in which the traffic of a sector that opens is off (`craft::last_off`) every PC does the same for
//! each of its zones (`makes_alike`): what runs out is over, X4 renews the zone's groups as it does when something large came
//! (`traffic::renews`), what is over goes, the traffic and all groups of jobs have always run, and the groups are put into one
//! order, by names that are the same on every PC.
//! WHETHER X4 COMES TO A ZONE OR NOT. Until kit 0514 a zone was only marked, for X4 to renew it, and put into order where X4 looked
//! after its traffic in two certain steps. MEASURED (kit 0513, near13-meet, both PCs): of 155 zones in sectors that opened 91 were
//! done; in the openings of 2,660, 2,720, 3,560 and 4,340 X4 looked after no zone's traffic at all in those steps. READING: it
//! does so only where a zone is awake. The 64 others kept what each PC had, and whoever came to a station there first would have
//! found other groups on each PC. Now the sector's zones are gone through here.
//! WHAT IS OVER GOES FIRST (`traffic::tidies`). Where the traffic is off X4 does not take a renewed group away: it says that the
//! old one is over and puts the new one beside it. The old one goes in X4's next pass, which comes once in four steps, and only
//! where a player is near. READING: one that is still there when the traffic goes on gets its pictures once more. MEASURED
//! (kit 0513, near13-meet and test-asks-0513): where the sector opened in 1,849 and in 2,065 no pass lay between, and every
//! group of jobs stood there twice, 347 of 714; where it opened in 3,043 one did, and none was left. And the zone with the most,
//! 206 before, had more than there was room for then, 256, so it got no order at all. Now every PC has X4 do that step for each
//! of these zones right before the order is made.
//! A STATION'S POLICE (`sends`) is a group X4 does not renew: it is made once, of the drones the station sends out then
//! (0x83e340), and with each one that is lost it has one less, as the station has. Where one was lost while the sector had an
//! owner, only its PC knew. The owner tells how many each station has out (`stores`), so every PC takes that number. MEASURED
//! in a save of the start of a game: the two are the same for all 515 stations with police, 1,250 drones. And in near13-meet,
//! 1,857, they were 0 on one PC and 13 on the other, for a reason `craft` tells of.
//! ITS POLICE GO ON (row 500). Where the traffic of a zone is on when something large comes, X4 gives all its groups an end, makes a
//! new traffic, and takes the police over into it, they alone, with the end they just got (0x82d680, 0x8bb3c0, 0x8a7300; READING).
//! From then on the group is over there, and its station sends nobody any more. Where the traffic is off it has no end. While a
//! sector has an owner it is on only where a player looks on, so that is so on one PC. MEASURED (vm2-day0595t-1, a new world, both
//! logs): e3e opened in 43,722 with player 1 in it. On his PC alone one traffic had run out and one had begun (`_ended`, `_began`
//! 1 and 0), and one group more was over (`_late` 1 and 0), with names and number of all groups alike and their states not. In
//! 43,733 his PC made two small ships there and the other one four, each with shared numbers, and the worlds parted. INFERENCE:
//! that this group was the police; the log did not show the groups. So in that step such a group has no end, on any PC.
//! One of a station that is gone ends in that step instead, on every PC: nobody would ever take it back (share-audit).
//! `sown_qu_police` (`PERF_NEXT`), each PC's own: groups of police that had one until then, above 0 this was needed.
//! `X4MP_POLICE_GO_ON=0`: they keep it and are counted all the same, for a counter-proof. Not covered: a group X4 has taken away
//! already, for its end had come and its last ship was through: then `_groups` and `_names` are unlike.
//! `sown_qu_sent`: kinds of police drones there, the same on every PC. `_sent_put`: those with another number until then, each
//! PC's own. `_sent_none`: those of a station that is not here, left as they are; must be 0.
//! WHAT IS SEEN: nothing more than before. All pictures of the sector go and come back anew there anyway, and as many as X4 makes
//! of the same groups, no longer some of them twice.
//! `sown_qu_due`, `_settled` (zones: the same number), `_groups`, `_names`, `_states` (all groups, by what they are and
//! by how far they are) are the same on every PC, or the row SECTOR_OWNER_TRAFFIC of that step names the zone and the group.
//! `_others`, `_others_sum`: the same of the traffic made for something, a trade or a build, that is not over, and in `PERF_NEXT`
//! `_other_last`, the last four of these: `step:zone:whose:how many, and the low half of the hash of what`.
//! Each PC's own: `_ended` traffic that was running out, `_began` traffic and groups of jobs that had begun later than always,
//! `_moved` groups that stood elsewhere; `_was` is made of the groups as they were: where it is not the same on every PC, this was
//! needed.
//! `sown_qu_gone`: groups that were over and went, each PC's own number. `_most`: how many the fullest traffic has then, the same on
//! every PC. `_still_on`: zones whose traffic was on in that step, so they were left as they are; must be 0. `_us`: the longest a
//! sector took, in microseconds.
//! `sown_qu_none`: zones without a traffic of their own, left as they are. `_late` must be 0: groups that were over and are still
//! there. `_full` must be 0: more groups than there is room for, so they keep their order. `_unnamed` too: groups with a place that has
//! no name on every PC; two of them that are alike in all else keep each PC's own order, and `_names` does not show it.
//! Not covered: a group with an end, such as the drones that build something. X4 counts what is through on the PC where the
//! traffic is on, and goes by the time elsewhere. All PCs have such a group (`traffic`), but not the same rest of it; the row says so.
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use x4::data::{component, r#macro, mass_traffic, std_string, zone};
use x4::sync::X4Lock;
use x4::{Address, Cell, Row, gate, image, lockstep, net, os, registry};

use super::ahead::now;
use super::events::count;
use super::lasts::Lasts;
use super::pieces::us_since;
use super::trade::holds;
use super::wrote;
use super::{PLAN, asks, craft, leave, share, stores, traffic, values};

/// In a zone: something large came or left, so X4 renews its traffic in its next step (0x834950).
const CHANGED: usize = 0x520;
/// In a traffic: when it began, a game time; below 0: it has always run (0x8a6a80).
const BEGAN: usize = 0xd8;
/// In it: the groups that wait and those that are in use. Where it is switched on X4 takes them in this order (0x8aacb0).
const LISTS: [usize; 2] = [0xa8, 0xc0];
/// The locks of the two lists, in the order in which X4 takes both (0x8a50f0).
const LOCKS: [usize; 2] = [0x80, 0x58];

/// In a group: its quotas, how many of what,
const QUOTAS: usize = 0x10;
/// when it begins and when it ends; below 0: always and never,
const TIMES: usize = 0x30;
/// whether it goes when that time has come, and whether it is gone for good then,
const PASSES: usize = 0x50;
/// and the runtime IDs of where it flies from, where to, and whose it is. 0: anywhere, nobody's.
const PLACES: [usize; 3] = [0x60, 0x68, 0x78];

/// In a quota: how many, and how many of them are through;
const MANY: usize = 0x18;
/// of what: the hash of a job's name, or a macro,
const WHAT: usize = 0x30;
/// and behind that hash the name itself (0x89d3a0).
const NAME: usize = 0x38;

/// X4 takes away what was over before the time it is told, not what is over since this very step: so many seconds later will do.
const JUST_BEHIND: f64 = 0.001;
/// Groups of one traffic at most: before the order is made those that are over stand beside the new ones,
pub(super) const MOST: usize = 768;
/// quotas of one group,
const QUOTAS_MOST: usize = 64;
/// letters of a name,
const LETTERS: usize = 96;
/// and groups of one zone in the row.
const SHOWN: usize = 40;

/// Zones of a sector that opened,
static DUE: AtomicU64 = AtomicU64::new(0);
/// and those whose groups were renewed and put into one order: both the same on every PC, and the same number.
static SETTLED: AtomicU64 = AtomicU64::new(0);
/// The groups there,
static GROUPS: AtomicU64 = AtomicU64::new(0);
/// made of what they are,
static NAMES: AtomicU64 = AtomicU64::new(0);
/// and of how far they are: the same on every PC.
static STATES: AtomicU64 = AtomicU64::new(0);
/// Groups of the traffic there that was made for something,
static OTHERS: AtomicU64 = AtomicU64::new(0);
/// and made of them.
static OTHERS_SUM: AtomicU64 = AtomicU64::new(0);
/// Made of the groups as they were before.
static WAS: AtomicU64 = AtomicU64::new(0);
/// Traffic that was running out and is over now,
static ENDED: AtomicU64 = AtomicU64::new(0);
/// traffic, and groups of jobs in it, that had not always run,
static LATER: AtomicU64 = AtomicU64::new(0);
/// and groups that stood elsewhere: each PC's own.
static MOVED: AtomicU64 = AtomicU64::new(0);
/// Zones without a traffic of their own.
static NONE: AtomicU64 = AtomicU64::new(0);
/// What was over and is still there,
static LATE: AtomicU64 = AtomicU64::new(0);
/// and traffic with too many groups. Must be none.
static FULL: AtomicU64 = AtomicU64::new(0);
/// Groups with a place that has no name. Must be none.
static UNNAMED: AtomicU64 = AtomicU64::new(0);
/// Groups that were over and were taken away: each PC's own number.
static GONE: AtomicU64 = AtomicU64::new(0);
/// How many the fullest traffic has then: the same on every PC.
static LARGEST: AtomicU64 = AtomicU64::new(0);
/// Zones whose traffic was on when they were to go. Must be none.
static STILL_ON: AtomicU64 = AtomicU64::new(0);
/// The longest a sector took, in microseconds.
static LONGEST_US: AtomicU64 = AtomicU64::new(0);
/// Kinds of drones a station there has sent out as police,
static SENT: AtomicU64 = AtomicU64::new(0);
/// of these such with another number than the station says,
static SENT_PUT: AtomicU64 = AtomicU64::new(0);
/// and such whose station is not here. Must be none.
static SENT_NONE: AtomicU64 = AtomicU64::new(0);

/// All of them.
static ALL: [(&str, &AtomicU64); 14] = [
    ("sown_qu_due", &DUE),
    ("sown_qu_settled", &SETTLED),
    ("sown_qu_groups", &GROUPS),
    ("sown_qu_others", &OTHERS),
    ("sown_qu_ended", &ENDED),
    ("sown_qu_began", &LATER),
    ("sown_qu_moved", &MOVED),
    ("sown_qu_none", &NONE),
    ("sown_qu_late", &LATE),
    ("sown_qu_full", &FULL),
    ("sown_qu_unnamed", &UNNAMED),
    ("sown_qu_sent", &SENT),
    ("sown_qu_sent_put", &SENT_PUT),
    ("sown_qu_sent_none", &SENT_NONE),
];
/// See `ALL`: these stand in the `PERF_HANDS` row, the other one is nearly full.
static MORE: [(&str, &AtomicU64); 4] = [
    ("sown_qu_gone", &GONE),
    ("sown_qu_most", &LARGEST),
    ("sown_qu_still_on", &STILL_ON),
    ("sown_qu_us", &LONGEST_US),
];
/// See `ALL`.
static SUMS: [(&str, &AtomicU64); 4] = [
    ("sown_qu_names", &NAMES),
    ("sown_qu_states", &STATES),
    ("sown_qu_others_sum", &OTHERS_SUM),
    ("sown_qu_was", &WAS),
];

/// `0`: a station's police keep the end X4 gave them.
const SWITCH: &CStr = c"X4MP_POLICE_GO_ON";
/// See `SWITCH`.
static GO_ON: AtomicBool = AtomicBool::new(true);
/// See `sown_qu_police`.
static POLICE: AtomicU64 = AtomicU64::new(0);

/// See `sown_qu_other_last`.
static OTHER_LAST: Lasts<4, 4> = Lasts::new();

/// The part of the `PERF_NEXT` row.
pub(super) fn next_fields(row: &mut Row<'_>) {
    row.u64("sown_qu_police", POLICE.load(Relaxed));
    OTHER_LAST.field(row, "sown_qu_other_last");
}

/// Another session begins.
pub(super) fn forget() {
    POLICE.store(0, Relaxed);
    OTHER_LAST.clear();
    let mut text = [0_u8; 2];
    let length = net::environment_variable(SWITCH, &mut text) as usize;
    GO_ON.store(text.get(..length) != Some(b"0"), Relaxed);
    ALL.iter().chain(&MORE).chain(&SUMS).for_each(|(_, own)| own.store(0, Relaxed));
}

/// One group.
#[derive(Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(super) struct Group {
    /// What it is: its quotas, from where to where, whose. The same on every PC.
    pub(super) name: u64,
    /// How far it is: how many are through, when it begins and ends.
    pub(super) state: u64,
    /// The place it had: two that are the same in all else keep their order.
    pub(super) was: usize,
    /// How many are through,
    pub(super) used: u64,
    /// of how many.
    pub(super) many: u64,
    /// Where it is.
    pub(super) at: usize,
    /// It was over and goes for good: X4 has only to take it away.
    pub(super) is_over: bool,
    /// One of its places has no name on every PC.
    pub(super) is_unnamed: bool,
}

/// One number made of `all` and `more`.
fn with(all: u64, more: u64) -> u64 {
    lockstep::mix(all ^ more)
}

/// The hash of the text X4 has at `text`; None: there is none, or it is no text.
pub(super) fn hash_at(text: Address) -> Option<u64> {
    let length = text.offset(std_string::SIZE).read::<usize>().filter(|own| (1..=LETTERS).contains(own))?;
    let room = text.offset(std_string::CAPACITY).read::<usize>().filter(|&room| room >= length)?;
    let is_here = room <= std_string::proposed::INLINE_CAPACITY as usize;
    let first = if is_here { text } else { text.read::<Address>().filter(|own| !own.is_null())? };
    let mut letters = [0; LETTERS];
    first.read_into(&mut letters[..length]).then(|| values::hash(&letters[..length]))
}

/// What the quota at `quota` is of: a job or a macro. 0: neither.
fn thing_of(quota: Address) -> u64 {
    job_in(quota).or_else(|| macro_in(quota).map(|(_, name)| name)).unwrap_or(0)
}

/// The hash of the name of the job the quota at `quota` is of. None: it is of a macro.
fn job_in(quota: Address) -> Option<u64> {
    let word = quota.offset(WHAT).read::<u64>().filter(|&word| word != 0)?;
    (hash_at(quota.offset(NAME)) == Some(word)).then_some(word)
}

/// The macro the quota at `quota` is of, and the hash of its name. None: it is of a job.
fn macro_in(quota: Address) -> Option<(Address, u64)> {
    if job_in(quota).is_some() {
        return None;
    }
    let own = quota.offset(WHAT).read::<Address>().filter(|own| !own.is_null())?;
    let name = hash_at(own.offset(r#macro::NAME)).filter(|&name| stores::macro_of(name) == Some(own))?;
    Some((own, name))
}

/// In place of a name: there is none.
pub(super) const NO_NAME: u64 = 1;

/// The name on every PC of the thing with this runtime ID: a part of a station may have none, then it is where it stands.
fn key(runtime: u64) -> u64 {
    if runtime == 0 {
        return 0;
    }
    leave::key_by_all(runtime).or_else(|| share::place_of(runtime)).unwrap_or(NO_NAME)
}

/// The group at `at`, the `was`th; `key` names a thing by its runtime ID.
pub(super) fn group(at: Address, was: usize, key: impl Fn(u64) -> u64) -> Group {
    let mut own = Group { was, at: at.value(), ..Group::default() };
    for quota in traffic::list(at.offset(QUOTAS)).take(QUOTAS_MOST) {
        let [many, used] = quota.offset(MANY).read::<[u64; 2]>().unwrap_or([0; 2]);
        own.name = with(with(own.name, thing_of(quota)), many);
        own.state = with(own.state, used);
        own.many = own.many.saturating_add(many);
        own.used = own.used.saturating_add(used);
    }
    let its = |place: usize| key(at.offset(place).read::<u64>().unwrap_or(0));
    let places = PLACES.map(its);
    own.name = places.into_iter().fold(own.name, with);
    own.is_unnamed = places.contains(&NO_NAME);
    let times = at.offset(TIMES).read::<[f64; 2]>().unwrap_or([-1.0; 2]);
    let passes = at.offset(PASSES).read::<[u8; 2]>().unwrap_or([0; 2]);
    own.is_over = passes[1] != 0 && times[1] >= 0.0;
    let times = times.map(f64::to_bits).into_iter();
    own.state = times.chain([u16::from_le_bytes(passes).into()]).fold(own.state, with);
    own
}

/// The places of the groups in one list of the `traffic`: the first, and how many.
fn places(traffic: Address, list: usize) -> (Address, usize) {
    let [first, end] = traffic.offset(list).read::<[usize; 2]>().unwrap_or([0; 2]);
    (Address::new(first), end.saturating_sub(first) / size_of::<Address>())
}

/// All groups of the `traffic` as X4 would take them, into `room`, by `key`. None: there are more.
pub(super) fn groups(
    traffic: Address,
    room: &mut [Group; MOST],
    key: impl Fn(u64) -> u64,
) -> Option<&mut [Group]> {
    let mut used = 0;
    for (first, count) in LISTS.map(|list| places(traffic, list)) {
        for i in 0..count {
            let own = first.offset(i * size_of::<Address>()).read::<Address>()?;
            *room.get_mut(used)? = group(own, used, &key);
            used += 1;
        }
    }
    Some(&mut room[..used])
}

/// X4 has the groups of the `traffic` in the order of `all` from now on, which are all it has. How many stood elsewhere.
pub(super) fn put(traffic: Address, all: &[Group]) -> usize {
    let mut rest = all.iter();
    let mut moved = 0;
    for (first, count) in LISTS.map(|list| places(traffic, list)) {
        for (i, own) in rest.by_ref().take(count).enumerate() {
            let place = first.offset(i * size_of::<Address>());
            if place.load_plain::<usize>() != own.at {
                place.store_plain(own.at);
                moved += 1;
            }
        }
    }
    moved
}

/// `run` while no other thread of X4's is at the lists of the `traffic`.
fn alone<R>(traffic: Address, run: impl FnOnce() -> R) -> R {
    let [first, second] = LOCKS.map(|lock| X4Lock::at(traffic.offset(lock)));
    first.plain(|| second.plain(run))
}

/// Two numbers made of `all`: of what they are, and of how far they are.
fn sums(all: &[Group]) -> [u64; 2] {
    all.iter().fold([0; 2], |[names, states], own| [with(names, own.name), with(states, own.state)])
}

/// The live zone's name on every PC.
fn name_of(zone: Address) -> u64 {
    key(zone.offset(component::RUNTIME_ID.offset).load_plain::<u64>())
}

/// Into a test's log: `all` groups of the zone with the name `zone`, `when`.
fn note(when: &str, zone: u64, all: &[Group]) {
    if all.is_empty() || !asks::wanted() {
        return;
    }
    wrote::write(|row| {
        row.append_text("SECTOR_OWNER_TRAFFIC ").u64("tick", gate::tick()).hex_u64("zone", zone);
        row.uint(when, all.len() as u32).key("groups");
        for own in all.iter().take(SHOWN) {
            row.append_hex(own.name as u32).append_text(":").append_hex(own.state as u32 & 0xffff);
            row.append_text(":").append_u64(own.used).append_text("/").append_u64(own.many).append_text(",");
        }
        true
    });
}

/// Every PC, in the step a sector is everybody's again, with the `objects` in it.
pub(super) fn opens(objects: &[Cell<u64>]) {
    let all = objects.iter().filter_map(|own| registry::find(own.get()));
    for zone in all.filter(|own| own.is_class(zone::CLASS_ZONE as i32) == Some(true)).map(Address::of) {
        DUE.fetch_add(traffic::stations_in(zone).is_some().into(), Relaxed);
    }
}

/// Every PC, in every step before X4 comes to its zones: those of each sector whose traffic goes on in the next one.
pub(super) fn go() {
    for place in craft::last_off() {
        let sector = PLAN.named(place).and_then(|(key, _)| registry::find(leave::runtime_of(key)));
        let (Some(sector), Some(now)) = (sector, now()) else { continue };
        let begins = os::performance_counter();
        // X4 has this lock whenever it is at the traffic of a zone, and its pass has it, too.
        X4Lock::at(image::address(mass_traffic::global::LOCK.rva)).plain(|| {
            traffic::zones_under(Address::of(sector)).for_each(|zone| makes_alike(zone, now));
        });
        LONGEST_US.fetch_max(us_since(begins), Relaxed);
    }
}

/// See `go`: what the live `zone` has.
fn makes_alike(zone: Address, now: f64) {
    for own in traffic::all_in(zone).filter(|&own| traffic::runs_out(own, now)) {
        traffic::over(own, now);
        count(&ENDED);
    }
    let Some(own) = traffic::stations_in(zone) else {
        // X4 would make one, and that takes a number all PCs share.
        count(&NONE);
        return;
    };
    if traffic::is_on(own) {
        count(&STILL_ON); // X4 would make another one beside it
        return;
    }
    let mut room = [Group::default(); MOST];
    let place = &mut room;
    if let Some(all) = alone(own, move || groups(own, place, key)) {
        let name = name_of(zone);
        note("was", name, all);
        let [names, states] = sums(all);
        WAS.fetch_add(with(with(name, names), states), Relaxed);
    }
    let kind = |quota: Address| macro_in(quota).map(|(thing, _)| thing);
    let out = |station: u64, thing: Address| {
        let station = registry::find(station).filter(|_| holds::is_holder(station))?;
        stores::out_of(Address::of(station), thing)
    };
    alone(own, || sends(own, now, kind, out));
    let began = own.offset(BEGAN);
    if began.load_plain::<f64>() >= 0.0 {
        began.store_plain(-1.0_f64);
        count(&LATER);
    }
    // Where X4 was about to do the same, on some PCs, that is done with this.
    zone.offset(CHANGED).store_plain(0_u8);
    traffic::renews(zone);
    settles(zone, own, now);
}

/// Each station has as many drones of its own in the `traffic` there as it has `out`, asked by its runtime ID and their macro, and
/// goes on sending them; those of one that is not there (None) end `now`. Such a group is the only one of macros (`kind`) that is
/// somebody's and has no way of its own.
pub(super) fn sends(
    traffic: Address,
    now: f64,
    kind: impl Fn(Address) -> Option<Address>,
    out: impl Fn(u64, Address) -> Option<u32>,
) {
    for group in LISTS.into_iter().flat_map(|own| traffic::list(traffic.offset(own))) {
        let [from, to, whose] = PLACES.map(|place| group.offset(place).read::<u64>().unwrap_or(0));
        if whose == 0 || from != 0 || to != 0 {
            continue;
        }
        let (mut is_police, mut is_gone) = (false, false);
        for quota in traffic::list(group.offset(QUOTAS)).take(QUOTAS_MOST) {
            let Some(thing) = kind(quota) else { continue };
            is_police = true;
            count(&SENT);
            let Some(many) = out(whose, thing).map(u64::from) else {
                count(&SENT_NONE);
                is_gone = true;
                continue;
            };
            let own = quota.offset(MANY);
            if own.load_plain::<u64>() != many {
                own.store_plain(many);
                count(&SENT_PUT);
            }
        }
        if !is_police {
            continue;
        }
        let end = group.offset(TIMES + size_of::<f64>());
        if end.load_plain::<f64>() >= 0.0 {
            count(&POLICE);
        }
        if GO_ON.load(Relaxed) {
            end.store_plain(if is_gone { now } else { -1.0 });
        }
    }
}

/// The groups of jobs in the `traffic` have always run, as where X4 makes a zone's first ones; those it makes in place of others
/// begin when it does so. How many had not.
pub(super) fn always_run(traffic: Address) -> u64 {
    let is_jobs = |own: &Address| traffic::list(own.offset(QUOTAS)).any(|quota| job_in(quota).is_some());
    let all = LISTS.into_iter().flat_map(|own| traffic::list(traffic.offset(own)));
    let begins = all.filter(is_jobs).map(|own| own.offset(TIMES));
    let later = begins.filter(|own| own.load_plain::<f64>() >= 0.0);
    later.inspect(|own| own.store_plain(-1.0_f64)).count() as u64
}

/// How many groups the `traffic` has.
pub(super) fn count_in(traffic: Address) -> u64 {
    LISTS.iter().map(|&list| places(traffic, list).1 as u64).sum()
}

/// X4 has renewed the live `zone`, whose stations' traffic is `own`: what was over goes, and the rest is put into one order.
fn settles(zone: Address, own: Address, now: f64) {
    let name = name_of(zone);
    let before = count_in(own);
    traffic::tidies(own, now + JUST_BEHIND);
    let many = count_in(own);
    GONE.fetch_add(before.saturating_sub(many), Relaxed);
    LARGEST.fetch_max(many, Relaxed);
    let mut room = [Group::default(); MOST];
    let place = &mut room;
    let all = alone(own, move || {
        LATER.fetch_add(always_run(own), Relaxed);
        let all = groups(own, place, key)?;
        all.sort_unstable();
        MOVED.fetch_add(put(own, all) as u64, Relaxed);
        Some(all)
    });
    count(&SETTLED);
    match all {
        Some(all) => {
            note("is", name, all);
            let [names, states] = sums(all);
            // How many of them wait to be taken in.
            let states = with(states, places(own, LISTS[0]).1 as u64);
            UNNAMED.fetch_add(all.iter().filter(|own| own.is_unnamed).count() as u64, Relaxed);
            GROUPS.fetch_add(all.len() as u64, Relaxed);
            LATE.fetch_add(all.iter().filter(|own| own.is_over).count() as u64, Relaxed);
            NAMES.fetch_add(with(name, names), Relaxed);
            STATES.fetch_add(with(name, states), Relaxed);
        }
        None => count(&FULL),
    }
    // X4's next pass takes what is over away before it does anything else.
    for other in traffic::all_in(zone).filter(|&own| traffic::goes_on(own, now)) {
        let place = &mut room;
        let Some(all) = alone(other, move || groups(other, place, key)) else {
            count(&FULL);
            continue;
        };
        // X4 lists the traffic of a zone in the order each PC made it in.
        note("other", name, all);
        for own in all.iter() {
            let at = Address::new(own.at);
            let thing = traffic::list(at.offset(QUOTAS)).next().map_or(0, thing_of);
            let whose = key(at.offset(PLACES[2]).read::<u64>().unwrap_or(0));
            OTHER_LAST.add([gate::tick(), name, whose, (own.many << 32) | (thing & 0xffff_ffff)]);
        }
        let [names, states] = sums(all);
        OTHERS.fetch_add(all.len() as u64, Relaxed);
        OTHERS_SUM.fetch_add(with(with(name, names), states), Relaxed);
    }
}

/// The part of the `PERF_NEAR` row.
pub(super) fn fields(row: &mut Row<'_>) {
    for (name, value) in &ALL {
        row.u64(name, value.load(Relaxed));
    }
    for (name, value) in &SUMS {
        row.hex_u64(name, value.load(Relaxed));
    }
}

/// The part of the `PERF_HANDS` row.
pub(super) fn hands_fields(row: &mut Row<'_>) {
    for (name, value) in &MORE {
        row.u64(name, value.load(Relaxed));
    }
}
