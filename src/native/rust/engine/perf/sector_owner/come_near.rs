//! THAT A PLAYER HAS COME NEAR A MISSION'S OFFER IS HEARD ON ALL PCs IN ONE STEP. Once a second the gate lets X4 look which
//! offers each player has come near (players/missions/offer_discovery). X4 goes by how far the player is from each, puts those
//! that are new to them into the player's own memory for a minute, and says so (event_player_discovered_mission_offer). Every
//! PC did that for every player. But in a sector with an owner a player is somewhere else on each PC, by some steps of flight or
//! altogether, so one PC found an offer a second earlier, or found one the other never came near; and behind that each PC's
//! memory was another one, also where the sector was everybody's again, and there each PC's scripts heard its own X4 at once.
//! MEASURED (s1-0550h-07-battle3-asks, kit 0550h): in 2,563 eleven scripts heard it on PC 1 and none on PC 2 and PC 3;
//! loop3-0549f-b, before its parting: in 1,033 on PC 1 alone, in 1,183 on PC 2 alone, in 2,023, 2,143 and 2,323 on all with
//! three different sums.
//! WHAT HANGS ON IT (READING, X4's md/genericmissions): an offer whose time is over stays as long as the player is near, within
//! 750 metres, and within 10 kilometres once it was discovered. So it ended in another step on one PC, or not at all there, and with
//! it all its scripts do.
//!
//! So the PC a player plays on says for all what they have come near: it alone knows where they really are. That goes as news,
//! and in its step every PC lets X4 put the offer into that player's memory and tell the scripts. The other PCs look for nothing
//! themselves. On the player's own PC X4 goes on renewing the time of what it remembers, as long as the player stays near;
//! elsewhere nothing is renewed, so an offer is forgotten there no later than on that PC, and one that is told anew is new
//! everywhere. Where a player's PC is not there, the one in the lowest slot looks for them.
//!
//! The same on every PC: `sown_cn_new`, offers all PCs heard of so; `_known`, told though they were remembered (a word that took more
//! than a second); `_gone`, whose script had ended or whose player was not there; `_sum`, a number of which, when and which of the
//! three. Each PC's own: `_told`, offers it told of. Goal 0: `_unsent`, no room among the records, the next look tells of them;
//! `_nameless`, an offer the others have no name for.
//! Not covered: the menus ask X4 for the list of offers without changing it, as before: this PC's own player sees an offer in the
//! list as soon as they are near, some steps before the scripts hear of it.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::{Row, gate, lockstep};

use super::events::{self, count};
use super::values::Reader;
use super::{Decides, news, travel};
use crate::determinism::attention::view_points;
use crate::players::missions::offer_discovery::discovery_pass;

/// The first word of such news, where that for a script has its `news::Ear`.
pub(super) const CODE: u32 = 25;
/// Offers one look tells of, at most; the next one, a second later, tells of the rest.
pub(crate) const MOST: usize = 16;
/// The random word's domain of `SUM`, "X4LCOMEN".
const DOMAIN: u64 = 0x5834_4c43_4f4d_454e;

/// See `sown_cn_new`,
static NEW: AtomicU64 = AtomicU64::new(0);
/// `sown_cn_known`,
static KNOWN: AtomicU64 = AtomicU64::new(0);
/// `sown_cn_gone`,
static GONE: AtomicU64 = AtomicU64::new(0);
/// `sown_cn_sum`,
static SUM: AtomicU64 = AtomicU64::new(0);
/// `sown_cn_told`,
static TOLD: AtomicU64 = AtomicU64::new(0);
/// `sown_cn_unsent`
static UNSENT: AtomicU64 = AtomicU64::new(0);
/// and `sown_cn_nameless`.
static NAMELESS: AtomicU64 = AtomicU64::new(0);
/// News of this kind that were heard.
static HEARD: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    let all = [&NEW, &KNOWN, &GONE, &SUM, &TOLD, &UNSENT, &NAMELESS, &HEARD];
    all.into_iter().for_each(|own| own.store(0, Relaxed));
}

/// The offers one look has found, by the runtime IDs of their scripts.
pub(crate) struct Found {
    /// The offers,
    ids: [u64; MOST],
    /// and how many.
    count: usize,
}

impl Found {
    /// None.
    pub(crate) const fn new() -> Self {
        Self { ids: [0; MOST], count: 0 }
    }

    /// One more; when there is no room the next look finds it again.
    pub(crate) fn add(&mut self, id: u64) {
        if let Some(to) = self.ids.get_mut(self.count) {
            *to = id;
            self.count += 1;
        }
    }

    /// All of them, in the order in which they were found.
    pub(crate) fn ids(&self) -> &[u64] {
        &self.ids[..self.count]
    }
}

/// Who looks now which offers the player in slot `k` has come near: every PC for itself, or one for all.
pub(crate) fn teller(k: u32) -> Decides {
    if !super::is_shared() {
        return Decides::Everyone;
    }
    whose(k, travel::there(), view_points::local_slot_now())
}

/// See `teller`: on the PC in slot `own`, with somebody in the slots `there` (bit slot - 1).
pub(super) fn whose(k: u32, there: u32, own: u32) -> Decides {
    if there.count_ones() < 2 {
        return Decides::Everyone;
    }
    let is_there = k.checked_sub(1).and_then(|at| there.checked_shr(at)).is_some_and(|left| left & 1 == 1);
    let teller = if is_there { k } else { there.trailing_zeros() + 1 };
    if teller == own { Decides::Here } else { Decides::Elsewhere }
}

/// This PC found that the offers `ids` are new to the player in slot `k`: tell all, this PC too.
pub(crate) fn tell(k: u32, ids: &[u64]) {
    if ids.is_empty() {
        return;
    }
    let names = || ids.iter().filter_map(|&id| events::name_of(id));
    let named = names().count();
    NAMELESS.fetch_add((ids.len() - named) as u64, Relaxed);
    if named == 0 {
        return;
    }
    let is_sent = news::send(|out| {
        [CODE, k, named as u32].into_iter().for_each(|word| out.word(word));
        for (key, how) in names() {
            out.long(key);
            out.word(how);
        }
    });
    let to = if is_sent { &TOLD } else { &UNSENT };
    to.fetch_add(named as u64, Relaxed);
}

/// Every PC in the record's step: a player has come near offers. None: the news are not whole.
pub(super) fn go(mut from: Reader<'_>) -> Option<&'static AtomicU64> {
    let (k, many) = (from.word()?, from.word()?);
    for _ in 0..many {
        let (key, how) = (from.long()?, from.word()?);
        let id = events::called(key, how);
        let is_new = events::mission_script(id).and_then(|_| discovery_pass::find_out(k, id));
        let (counter, what) = match is_new {
            Some(true) => (&NEW, 1),
            Some(false) => (&KNOWN, 2),
            None => (&GONE, 3),
        };
        count(counter);
        SUM.store(lockstep::seed(SUM.load(Relaxed) ^ DOMAIN, gate::tick(), key, k.into(), what, 0), Relaxed);
    }
    Some(&HEARD)
}

/// The part of the `PERF_YOUNG` row.
pub(super) fn young_fields(row: &mut Row<'_>) {
    row.u64("sown_cn_new", NEW.load(Relaxed)).u64("sown_cn_known", KNOWN.load(Relaxed));
    row.u64("sown_cn_gone", GONE.load(Relaxed)).hex64("sown_cn_sum", SUM.load(Relaxed));
    row.u64("sown_cn_told", TOLD.load(Relaxed)).u64("sown_cn_unsent", UNSENT.load(Relaxed));
    row.u64("sown_cn_nameless", NAMELESS.load(Relaxed));
}

/// What C's twin of the pass calls (players/missions/offer_discovery.h).
mod to_c {
    use super::Decides;

    x4::c_api_function! { [] x4sown offer_teller(k: u32) -> u32 = match super::teller(k) {
        Decides::Everyone => 0,
        Decides::Here => 1,
        Decides::Elsewhere => 2,
    } }
    x4::c_api_function! { [] x4sown offer_tell(k: u32, ids: *const u64, n: u32) =
    super::tell(k, x4::c::slice(ids, n as usize)) }
}
