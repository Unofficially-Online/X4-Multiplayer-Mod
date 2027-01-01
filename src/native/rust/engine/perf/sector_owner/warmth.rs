//! WHEN THE GUNS OF A SECTOR THAT HAS OPENED MAY SHOOT NEXT, for the log of a test. Nothing is done about it.
//! MEASURED (yard535-0595w8-1, two players): a yard's sector opened in 8,270, and a small fighter there began to shoot in 8,328 on both
//! PCs. Its second gun began in 8,329 on one and in 8,383 on the other, its third in 8,362 and 8,436. Each shot takes a number of the
//! list all PCs share, so the game parted. Places, touches, the random word, the target and how hard that is to hit were alike, and
//! so was all that the step check reads of each ship (`opened`).
//! What a gun waits for, in X4's order (READING, 0x816d20, 0x81dfd0, 0x816a90): its target, its last shot, its magazine, its
//! heat, and what it charges. The heat goes with the last turn of a sector (own_snap/heats_of.h) and is in no number that is
//! compared, and a sector with a player in it shoots on behind that turn (`flies`). That a gun parted by its heat is INFERENCE;
//! this says it or says that it is not so.
//! In each look of `opened` every gun of the sector has up to four parts in the lines `x`, each with 16 bits. By its key: how hot
//! it is, since when that counts and until when it is too hot; not there: it is cold. A 1 far before the key: its last shot, its
//! magazine, whether it shoots and which barrel is the next; not there: it never shot. A 2 there: how well it has its target, since
//! when, and how long it has charged; not there: nothing aims it. A 3 there: the level it is on and that of what it hangs on, as
//! they are, for from 9 on X4 asks the simulation where a gun is, and below that the copies of some step before. Times are the
//! session's, the same on every PC.
//! `sown_gq_guns`: guns looked at, `sown_gq_warm`: of them, those that were warm, and `sown_gq_sum`, one number of all four parts of
//! all: the same on every PC with a full log. `sown_gq_unread`, sectors X4 keeps otherwise, must be 0.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::weapon;
use x4::{Address, Cell, Row, lockstep, registry};

use super::events::count;
use super::level::{Aim, Gun, Heat};
use super::{asks, hangs, leave, level, near_parts::level_of, pieces, travel};

/// The lines' letter, and how many there are.
const LETTER: u8 = b'x';
/// See `LETTER`.
const GROUPS: u64 = 64;
/// Where a name has which part it is of: above all bits a runtime ID needs, but for the first.
const PART_AT: u32 = 60;
/// In a gun: which of its barrels is the next.
const NEXT_BARREL: usize = 0x2f0;
/// What the numbers are made of, "X4LWARMT".
const DOMAIN: u64 = 0x5834_4c57_4152_4d54;

/// See the head.
static GUNS: AtomicU64 = AtomicU64::new(0);
static WARM: AtomicU64 = AtomicU64::new(0);
static SUM: AtomicU64 = AtomicU64::new(0);
static UNREAD: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    [&GUNS, &WARM, &SUM, &UNREAD].into_iter().for_each(|own| own.store(0, Relaxed));
}

/// The part of the `PERF_NEXT` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_gq_guns", GUNS.load(Relaxed)).u64("sown_gq_warm", WARM.load(Relaxed));
    row.hex64("sown_gq_sum", SUM.load(Relaxed)).u64("sown_gq_unread", UNREAD.load(Relaxed));
}

/// The four parts of a gun, 0: it has none of that. `shot`: the bits of the time of its last shot, and what it has loaded; `levels`: its
/// own and that of what it hangs on.
pub(super) fn parts(gun: &Gun, shot: [u64; 2], levels: [u32; 2]) -> [u64; 4] {
    let number = |words: [u64; 4]| lockstep::seed(DOMAIN, words[0], words[1], words[2], words[3], 0) | 1;
    let is_time = |bits: u64| f64::from_bits(bits) >= 0.0;
    let heat = gun.heat.filter(|&Heat(value, _, until)| value != 0 || is_time(until));
    [
        heat.map_or(0, |Heat(value, since, until)| number([value.cast_unsigned().into(), since, until, 0])),
        if is_time(shot[0]) { number([shot[0], shot[1], 0, 1]) } else { 0 },
        gun.aim.map_or(0, |Aim(aimed, since, charging, is_charged)| {
            number([u64::from(aimed), since, charging, u64::from(is_charged) << 8 | 2])
        }),
        // As they are, where `told` takes its 16 bits.
        u64::from(levels[0] & 0xff) << 24 | u64::from(levels[1] & 0xff) << 16,
    ]
}

/// What the lines have of the gun with this `key`: a name and a number for each part that is there.
pub(super) fn told(key: u64, parts: [u64; 4]) -> impl Iterator<Item = (u64, u64)> {
    let named = parts.into_iter().zip(0_u64..).filter(|&(part, _)| part != 0);
    named.map(move |(part, which)| (key ^ which << PART_AT, part >> 16))
}

/// `sum` with one gun more, whichever comes first.
pub(super) fn with(sum: u64, key: u64, parts: [u64; 4]) -> u64 {
    sum.wrapping_add(lockstep::seed(DOMAIN, key, parts[0], parts[1], parts[2], parts[3]))
}

/// Every PC with a full log, in the same step: the guns in the live sector at `place`, whose key is `sector`, so many steps behind its
/// opening.
pub(super) fn look(place: Address, sector: u64, since: u64) {
    let Some(many) = pieces::under(place, &travel::MET) else { return count(&UNREAD) };
    let (mut sum, mut guns) = (0, 0);
    for runtime in travel::MET[..many].iter().map(Cell::get) {
        let gun = registry::find(runtime).map(Address::of).filter(|&own| level::is_gun(own));
        let Some((gun, key)) = gun.zip(leave::key_by_all(runtime)) else { continue };
        let flags = [weapon::IS_FIRING, weapon::proposed::FIRES_MARK.offset]
            .map(|at| u64::from(gun.offset(at).load_plain::<u8>()));
        let barrel = gun.offset(NEXT_BARREL).load_plain::<u64>() & 0xff;
        let loaded = u64::from(gun.offset(weapon::MAGAZINE).load_plain::<u32>());
        let shot = [
            gun.offset(weapon::LAST_SHOT_TIME).load_plain(),
            loaded | flags[0] << 32 | flags[1] << 40 | barrel << 48,
        ];
        let levels = [gun, hangs::parent_of(gun)].map(level_of);
        let own = parts(&Gun::of(key, gun), shot, levels);
        guns += 1;
        WARM.fetch_add((own[0] != 0).into(), Relaxed);
        sum = with(sum, key, own);
        if asks::wanted() && own != [0; 4] {
            asks::of_things(LETTER, GROUPS + lockstep::mix(key) % GROUPS, |write| {
                told(key, own).for_each(|(name, number)| write(name, number));
            });
        }
    }
    GUNS.fetch_add(guns, Relaxed);
    SUM.store(lockstep::seed(SUM.load(Relaxed) ^ DOMAIN, sector, since, sum, guns, 0), Relaxed);
}
