//! Deterministic ordered commit barrier for SimStore parallel worker shards.
//! Collects per-shard `CmdBuf` outputs, sorts canonically by `(source_rid, local_seq)` via iterative heap sort,
//! and applies spawns, hits, shield/hull damage, kills, and bullet compaction on the step thread.

use super::bank::{BulletInit, FLAG_ALIVE, FLAG_DIRTY, NO_SLOT, WorldState};

/// Payload of one deferred simulation side effect emitted by a parallel worker shard.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum SimCmdKind {
    /// Empty placeholder for unused fixed-array command slots.
    None,
    /// Weapon fired a new projectile into the world.
    FireBullet {
        /// Runtime ID of the firing ship/entity.
        shooter_rid: u64,
        /// Sector ID where the projectile spawns.
        sector_id: u32,
        /// World-space launch coordinates.
        pos: [f64; 3],
        /// World-space projectile velocity.
        vel: [f32; 3],
        /// Damage carried on impact.
        damage: f32,
        /// Lifetime in seconds before expiry.
        ttl: f32,
    },
    /// Active projectile collided with an alive target entity.
    BulletHit {
        /// Dense slot index of the striking projectile.
        bullet_idx: u32,
        /// Deterministic ID of the striking projectile.
        bullet_rid: u64,
        /// Runtime ID of the firing entity.
        shooter_rid: u64,
        /// Dense entity bank index of the struck target.
        target_idx: u32,
        /// Runtime ID of the struck target.
        target_rid: u64,
        /// Impact damage to apply.
        damage: f32,
        /// Normalized segment fraction `t` in `[0.0, 1.0]`.
        hit_t: f32,
    },
    /// Entity hull reached zero and was destroyed.
    KillEntity {
        /// Dense entity bank index of the destroyed entity.
        target_idx: u32,
        /// Runtime ID of the destroyed entity.
        target_rid: u64,
        /// Runtime ID of the entity credited with the kill.
        killer_rid: u64,
    },
}

/// One canonical command tagged by `(source_rid, local_seq)` for shard-independent sorting.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct SimCmd {
    /// Primary sort key: runtime ID of the emitting weapon, bullet, or entity.
    pub(crate) source_rid: u64,
    /// Secondary sort key: per-source monotonic sequence ordinal within the step.
    pub(crate) local_seq: u32,
    /// Deferred side-effect payload.
    pub(crate) kind: SimCmdKind,
}

impl SimCmd {
    /// Empty placeholder command for static/array initialization.
    pub(crate) const EMPTY: Self = Self { source_rid: 0, local_seq: 0, kind: SimCmdKind::None };
}

/// Fixed-capacity per-shard command buffer (zero allocation, overflow counted instead of panicking).
#[derive(Clone, Copy)]
pub(crate) struct CmdBuf<const CAP: usize> {
    /// Buffered commands emitted by one shard.
    entries: [SimCmd; CAP],
    /// Number of valid commands stored in `entries[..len]`.
    len: usize,
    /// Number of commands dropped because `CAP` was reached.
    dropped: u32,
}

impl<const CAP: usize> CmdBuf<CAP> {
    /// Create an empty fixed-capacity command buffer.
    pub(crate) const fn new() -> Self {
        Self { entries: [SimCmd::EMPTY; CAP], len: 0, dropped: 0 }
    }

    /// Clear all buffered commands and reset the drop counter.
    pub(crate) fn clear(&mut self) {
        self.len = 0;
        self.dropped = 0;
    }

    /// Append `cmd` to the buffer; returns `false` and increments `dropped` if full.
    #[inline]
    pub(crate) fn push(&mut self, cmd: SimCmd) -> bool {
        if self.len >= CAP {
            self.dropped = self.dropped.saturating_add(1);
            return false;
        }
        self.entries[self.len] = cmd;
        self.len += 1;
        true
    }

    /// Borrow the active command slice.
    #[inline]
    pub(crate) fn as_slice(&self) -> &[SimCmd] {
        &self.entries[..self.len]
    }

    /// Number of buffered commands.
    #[inline]
    pub(crate) const fn len(&self) -> usize {
        self.len
    }

    /// Return `true` when no commands are buffered.
    #[inline]
    pub(crate) const fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Number of overflow commands dropped since the last `clear`.
    #[inline]
    pub(crate) const fn dropped(&self) -> u32 {
        self.dropped
    }
}

/// Summary counters produced by one commit barrier pass.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct CommitStats {
    /// Total commands collected and processed.
    pub(crate) commands: usize,
    /// New bullets spawned into the bullet pool.
    pub(crate) bullets_spawned: u32,
    /// Bullet hits applied to alive targets.
    pub(crate) hits_applied: u32,
    /// Entities killed during this commit pass.
    pub(crate) kills: u32,
    /// Commands dropped due to buffer or pool capacity limits.
    pub(crate) dropped: u32,
    /// Inactive bullets removed during compaction.
    pub(crate) bullets_compacted: u32,
}

/// Deterministic tie-break rank for command kinds when `(source_rid, local_seq)` are equal.
#[inline]
const fn kind_rank(kind: &SimCmdKind) -> u8 {
    match kind {
        SimCmdKind::None => 0,
        SimCmdKind::FireBullet { .. } => 1,
        SimCmdKind::BulletHit { .. } => 2,
        SimCmdKind::KillEntity { .. } => 3,
    }
}

/// Strict total ordering on `SimCmd` by `(source_rid, local_seq, kind_rank)`.
#[inline]
pub(crate) const fn cmd_less(a: &SimCmd, b: &SimCmd) -> bool {
    if a.source_rid != b.source_rid {
        return a.source_rid < b.source_rid;
    }
    if a.local_seq != b.local_seq {
        return a.local_seq < b.local_seq;
    }
    kind_rank(&a.kind) < kind_rank(&b.kind)
}

/// Restore max-heap order on `cmds[..end]` starting at `root` without recursion.
#[inline]
fn sift_down(cmds: &mut [SimCmd], mut root: usize, end: usize) {
    loop {
        let left = root * 2 + 1;
        if left >= end {
            break;
        }
        let mut largest = root;
        if cmd_less(&cmds[largest], &cmds[left]) {
            largest = left;
        }
        let right = left + 1;
        if right < end && cmd_less(&cmds[largest], &cmds[right]) {
            largest = right;
        }
        if largest == root {
            break;
        }
        cmds.swap(root, largest);
        root = largest;
    }
}

/// Sort `cmds` in-place in canonical `(source_rid, local_seq)` order using iterative heap sort.
pub(crate) fn sort_commands(cmds: &mut [SimCmd]) {
    let len = cmds.len();
    if len < 2 {
        return;
    }
    for start in (0..len / 2).rev() {
        sift_down(cmds, start, len);
    }
    for end in (1..len).rev() {
        cmds.swap(0, end);
        sift_down(cmds, 0, end);
    }
}

/// Copy all commands from `shards` into `scratch`, sort canonically, and return `(count, dropped)`.
pub(crate) fn collect_and_sort<const CAP: usize>(
    shards: &[CmdBuf<CAP>],
    scratch: &mut [SimCmd],
) -> (usize, u32) {
    let mut total = 0usize;
    let mut dropped = 0u32;
    for buf in shards {
        dropped = dropped.saturating_add(buf.dropped());
        for &cmd in buf.as_slice() {
            if total < scratch.len() {
                scratch[total] = cmd;
                total += 1;
            } else {
                dropped = dropped.saturating_add(1);
            }
        }
    }
    sort_commands(&mut scratch[..total]);
    (total, dropped)
}

/// Apply `damage` to an alive entity (shield absorbs before hull); returns `true` if this hit killed it.
#[inline]
pub(crate) fn apply_damage(hull: &mut f32, shield: &mut f32, flags: &mut u32, damage: f32) -> bool {
    if (*flags & FLAG_ALIVE) == 0 || damage <= 0.0 {
        return false;
    }
    let mut rem = damage;
    if *shield > 0.0 {
        if *shield >= rem {
            *shield -= rem;
            rem = 0.0;
        } else {
            rem -= *shield;
            *shield = 0.0;
        }
    }
    if rem > 0.0 {
        *hull -= rem;
    }
    *flags |= FLAG_DIRTY;
    if *hull <= 0.0 {
        *hull = 0.0;
        *shield = 0.0;
        *flags &= !FLAG_ALIVE;
        return true;
    }
    false
}

/// Resolve a target dense index in `write_bank`, validating `target_rid` or falling back to `rid_map`.
#[inline]
fn resolve_target<const E: usize, const W: usize, const B: usize>(
    world: &WorldState<E, W, B>,
    write_idx: usize,
    target_idx: u32,
    target_rid: u64,
) -> Option<usize> {
    let bank = &world.banks[write_idx];
    let idx = target_idx as usize;
    if target_idx != NO_SLOT && idx < bank.count && bank.rid[idx] == target_rid {
        return Some(idx);
    }
    let mapped = world.rid_map.get(target_rid)? as usize;
    (mapped < bank.count && bank.rid[mapped] == target_rid).then_some(mapped)
}

/// Collect, sort, and deterministically commit all shard commands onto `world`'s write bank and bullet pool.
pub(crate) fn commit_shards<const E: usize, const W: usize, const B: usize, const CAP: usize>(
    world: &mut WorldState<E, W, B>,
    shards: &[CmdBuf<CAP>],
    scratch: &mut [SimCmd],
    mut kills_out: Option<&mut CmdBuf<CAP>>,
) -> CommitStats {
    let (total, mut dropped) = collect_and_sort(shards, scratch);
    let write_i = world.write_idx();
    let mut stats = CommitStats { commands: total, ..CommitStats::default() };

    for &cmd in &scratch[..total] {
        match cmd.kind {
            SimCmdKind::None => {}
            SimCmdKind::FireBullet { shooter_rid, sector_id, pos, vel, damage, ttl } => {
                let bullet_rid = world.next_bullet_rid;
                world.next_bullet_rid = world.next_bullet_rid.wrapping_add(1).max(1);
                let pushed = world.bullets.push(BulletInit {
                    bullet_rid,
                    shooter_rid,
                    sector_id,
                    pos,
                    vel,
                    damage,
                    ttl,
                });
                if pushed.is_some() {
                    stats.bullets_spawned += 1;
                    world.total_shots += 1;
                } else {
                    dropped = dropped.saturating_add(1);
                }
            }
            SimCmdKind::BulletHit { shooter_rid, target_idx, target_rid, damage, .. } => {
                let Some(idx) = resolve_target(world, write_i, target_idx, target_rid) else {
                    continue;
                };
                let bank = &mut world.banks[write_i];
                if !bank.is_alive(idx) {
                    continue;
                }
                stats.hits_applied += 1;
                world.total_hits += 1;
                let killed =
                    apply_damage(&mut bank.hull[idx], &mut bank.shield[idx], &mut bank.flags[idx], damage);
                if killed {
                    stats.kills += 1;
                    world.total_kills += 1;
                    if let Some(out) = kills_out.as_deref_mut() {
                        let _ = out.push(SimCmd {
                            source_rid: target_rid,
                            local_seq: 0,
                            kind: SimCmdKind::KillEntity {
                                target_idx: idx as u32,
                                target_rid,
                                killer_rid: shooter_rid,
                            },
                        });
                    }
                }
            }
            SimCmdKind::KillEntity { target_idx, target_rid, .. } => {
                let Some(idx) = resolve_target(world, write_i, target_idx, target_rid) else {
                    continue;
                };
                let bank = &mut world.banks[write_i];
                if bank.is_alive(idx) {
                    bank.hull[idx] = 0.0;
                    bank.shield[idx] = 0.0;
                    bank.flags[idx] = (bank.flags[idx] & !FLAG_ALIVE) | FLAG_DIRTY;
                    stats.kills += 1;
                    world.total_kills += 1;
                }
            }
        }
    }

    stats.bullets_compacted = world.bullets.compact() as u32;
    stats.dropped = dropped;
    stats
}
