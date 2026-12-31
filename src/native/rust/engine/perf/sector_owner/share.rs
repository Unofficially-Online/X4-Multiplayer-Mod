//! The owners by a rule in place of a list (`X4MP_SECTOR_OWNER=all`): every sector has one. A cluster is given away
//! whole, for its sectors see each other. A player's cluster is that player's; one with two players in it is nobody's,
//! and every PC works it out. The rest goes round, always to the one whose sectors hold the fewest objects, who takes the
//! free cluster nearest to its own: so each PC works out about as much, and few ships fly from one PC's part to another's.
//! It is made once, in the first steps, while the world is the same everywhere; the pulse (`records`) says whether every
//! PC came to the same.
use x4::data::{component, thread_state};
use x4::{Address, lockstep, registry, tls};

use super::local;
use super::plan::NAMED_MAX;
use crate::determinism::creation::world_identity;

/// One sector.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Place {
    /// The save's key.
    pub(super) key: u64,
    /// The cluster's key.
    pub(super) cluster: u64,
    /// Where the cluster is.
    pub(super) at: [f32; 3],
    /// The save's objects in the sector.
    pub(super) objects: u64,
}

/// A cluster.
#[derive(Clone, Copy)]
struct Cluster {
    /// Its key.
    key: u64,
    /// Where it is.
    at: [f32; 3],
    /// Objects in its sectors.
    objects: u64,
    /// The slot that has it, `NOBODY` or `FREE`.
    owner: u32,
}

/// No PC decides for it alone.
const NOBODY: u32 = 0;
/// Not given away yet.
const FREE: u32 = u32::MAX;

/// Share the sectors `places` out among the `players`, each a slot and the key of the sector that player is in; `each`
/// hears of every sector that has an owner, in the order of their keys. None, and nothing said: a player is in none of
/// them, or there are too many.
pub(super) fn share(
    places: &mut [Place],
    players: &[(u32, u64)],
    mut each: impl FnMut(u64, u32),
) -> Option<()> {
    places.sort_unstable_by_key(|place| place.key);
    let mut all = [Cluster { key: 0, at: [0.0; 3], objects: 0, owner: FREE }; NAMED_MAX];
    let mut count = 0;
    for place in places.iter() {
        let known = all[..count].iter().position(|cluster| cluster.key == place.cluster);
        let at = known.unwrap_or(count);
        let cluster = all.get_mut(at)?;
        if known.is_none() {
            (cluster.key, cluster.at) = (place.cluster, place.at);
            count += 1;
        }
        cluster.objects += place.objects;
    }
    let all = &mut all[..count];
    let home = |all: &[Cluster], sector: u64| {
        let place = places.iter().find(|place| place.key == sector)?;
        all.iter().position(|cluster| cluster.key == place.cluster)
    };
    for &(slot, sector) in players {
        let at = home(all, sector)?;
        all[at].owner = if all[at].owner == FREE { slot } else { NOBODY };
    }
    while let Some(slot) = next(all, players) {
        let homes = |cluster: &Cluster| {
            cluster.owner == slot
                || cluster.owner == NOBODY
                    && players.iter().any(|&(own, sector)| {
                        own == slot && home(all, sector).is_some_and(|at| all[at].key == cluster.key)
                    })
        };
        let way = |free: &Cluster| {
            all.iter()
                .filter(|cluster| homes(cluster))
                .map(|own| distance(own.at, free.at))
                .fold(f64::INFINITY, f64::min)
        };
        let nearest = (0..all.len())
            .filter(|&at| all[at].owner == FREE)
            .map(|at| (way(&all[at]), at))
            .min_by(|(a, i), (b, j)| a.total_cmp(b).then(all[*i].key.cmp(&all[*j].key)))?
            .1;
        all[nearest].owner = slot;
    }
    for place in places.iter() {
        let owner =
            all.iter().find(|cluster| cluster.key == place.cluster).map_or(NOBODY, |cluster| cluster.owner);
        if owner != NOBODY {
            each(place.key, owner);
        }
    }
    Some(())
}

/// The player whose turn it is: the one with the fewest objects, of two the lower slot; None: nothing is free.
fn next(all: &[Cluster], players: &[(u32, u64)]) -> Option<u32> {
    let has = |slot: u32| {
        all.iter().filter(|cluster| cluster.owner == slot).map(|cluster| cluster.objects).sum::<u64>()
    };
    all.iter().any(|cluster| cluster.owner == FREE).then_some(())?;
    players.iter().map(|&(slot, _)| slot).min_by_key(|&slot| (has(slot), slot))
}

/// The square of the way from `a` to `b`.
pub(super) fn distance(a: [f32; 3], b: [f32; 3]) -> f64 {
    let square = |way: f64| way * way;
    a.iter().zip(b).map(|(&a, b)| square(f64::from(a) - f64::from(b))).sum()
}

/// How many of `runtimes` are the save's: those are the same on every PC, what a PC made for its own picture is not.
pub(super) fn objects(runtimes: &[u64]) -> u64 {
    runtimes.iter().filter(|&&runtime| world_identity::saved_key(runtime) != 0).count() as u64
}

/// The live sector at `sector` with its count of `objects`; None: it has no key from the save, as the few X4 makes at
/// every load, and can have no owner.
pub(super) fn place(sector: Address, objects: u64) -> Option<Place> {
    let key = Some(local::sector_key(sector.value())).filter(|&key| key != 0)?;
    let up = |object: Address| {
        object.offset(component::PARENT.offset).read::<Address>().filter(|parent| !parent.is_null())
    };
    let cluster = up(sector)?;
    let galaxy = up(cluster)?;
    let name = cluster.offset(component::RUNTIME_ID.offset).read::<u64>().map(world_identity::portable_key);
    let name = name.filter(|&name| name != 0)?;
    let at = place_in(cluster, galaxy)?;
    Some(Place { key, cluster: name, at, objects })
}

/// Where the object at `object` is in `space`, X4's own answer. None: it says nothing that is a place.
pub(super) fn place_in(object: Address, space: Address) -> Option<[f32; 3]> {
    let block = tls::x4_block();
    if block.is_null() {
        return None;
    }
    let now = block.offset(thread_state::GAME_TIME).load_plain::<f64>();
    // What it is relative to first, the turned rows behind it.
    let mut pose = [0.0; 16];
    (pose[4], pose[9], pose[14]) = (1.0, 1.0, 1.0);
    let transform = component::function::TRANSFORM_RELATIVE_TO.as_c_fn::<TransformFn>();
    transform(object, pose.as_mut_ptr(), now, space, 0);
    let [x, y, z, ..] = pose;
    [x, y, z].iter().all(|part| part.is_finite()).then_some([x, y, z])
}

/// Where the object with runtime ID `runtime` lies in what it is in, as one number. None: it lies in nothing.
pub(super) fn place_of(runtime: u64) -> Option<u64> {
    let own = registry::find(runtime).map(Address::of)?;
    let space = own.offset(component::PARENT.offset).load_plain::<Address>();
    let at = Some(space).filter(|space| !space.is_null()).and_then(|space| place_in(own, space))?;
    Some(at.iter().fold(0, |all, part| lockstep::mix(all ^ u64::from(part.to_bits()))))
}

/// X4's `Component::GetTransformRelativeTo`: the object, where its pose goes, the game time, what it is relative to, 0.
pub(super) type TransformFn = extern "C" fn(Address, *mut f32, f64, Address, u8);
