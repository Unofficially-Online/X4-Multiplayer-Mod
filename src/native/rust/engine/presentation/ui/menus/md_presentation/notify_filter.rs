//! Presentation-only isolation for lower-left ticker notifications (`show_notification`, row 5).
//! Classifies unowned MD frames into personal, company, or global audiences and routes fleet/scoped calls
//! to their owning client without touching simulation state or script control flow.
use x4::{Address, Cell};

use super::types::{FRAME_KIND_MD, PLAYER_SLOTS};

/// Maximum pending separate-company money transfers tracked for deferred `PlayerMoneyUpdatedEvent` routing.
const MONEY_TRANSFER_LIMIT: usize = 16;
/// Maximum ticks a recorded money transfer stays valid before expiring.
const MONEY_TRANSFER_TICKS: u64 = 16;

/// One recorded separate-company balance change waiting for its deferred `U::PlayerMoneyUpdatedEvent`.
#[derive(Clone, Copy)]
struct MoneyTransfer {
    /// Owning player slot (`2..=PLAYER_SLOTS`).
    slot: u32,
    /// Running old balance in cents (advances through intermediate events when one scope posts several).
    cur_cents: i64,
    /// Final balance in cents when the faction scope closed.
    target_cents: i64,
    /// Simulation tick when the balance change was recorded.
    tick: u64,
}

/// Bounded frame-thread table mapping deferred `PlayerMoneyUpdatedEvent` `(old, new)` cents back to the acting slot.
pub struct MoneyTransfers {
    /// Active prefix length in `entries`.
    count: Cell<u32>,
    /// Recorded separate-company transfers in insertion order.
    entries: Cell<[MoneyTransfer; MONEY_TRANSFER_LIMIT]>,
}

impl MoneyTransfers {
    /// Empty table (no transfers cross sessions).
    pub const fn new() -> Self {
        Self {
            count: Cell::new(0),
            entries: Cell::new(
                [MoneyTransfer { slot: 0, cur_cents: 0, target_cents: 0, tick: 0 }; MONEY_TRANSFER_LIMIT],
            ),
        }
    }

    /// Drop every pending record (called on session arm and restore).
    pub fn clear(&self) {
        self.count.set(0);
    }

    /// Remove record `index`, preserving insertion order of the rest.
    fn remove(&self, index: usize) {
        let end = self.count.get() - 1;
        self.count.set(end);
        for i in index..end as usize {
            self.entries.set_at(i, self.entries.at(i + 1));
        }
    }

    /// Drop records older than `MONEY_TRANSFER_TICKS` at `tick`.
    fn prune(&self, tick: u64) {
        let mut i = 0;
        while i < self.count.get() as usize {
            if tick.wrapping_sub(self.entries.at(i).tick) > MONEY_TRANSFER_TICKS {
                self.remove(i);
            } else {
                i += 1;
            }
        }
    }

    /// Record a separate-company balance change (`old_cents -> new_cents`) performed for `slot` at `tick`.
    pub fn note(&self, slot: u32, old_cents: i64, new_cents: i64, tick: u64) {
        if !(2..=PLAYER_SLOTS).contains(&slot) || old_cents == new_cents {
            return;
        }
        self.prune(tick);
        if self.count.get() as usize == MONEY_TRANSFER_LIMIT {
            self.remove(0);
        }
        let i = self.count.get() as usize;
        self.entries.set_at(i, MoneyTransfer { slot, cur_cents: old_cents, target_cents: new_cents, tick });
        self.count.set((i + 1) as u32);
    }

    /// Match a delivering `U::PlayerMoneyUpdatedEvent(old_cents, new_cents)` at `tick` to its owning slot, or 0.
    pub fn take(&self, old_cents: i64, new_cents: i64, tick: u64) -> u32 {
        if old_cents == new_cents || self.count.get() == 0 {
            return 0;
        }
        self.prune(tick);
        let count = self.count.get() as usize;
        // Prefer an exact single-event match `(cur, target) == (old, new)`.
        for i in 0..count {
            let entry = self.entries.at(i);
            if entry.cur_cents == old_cents && entry.target_cents == new_cents {
                self.remove(i);
                return entry.slot;
            }
        }
        // Fall back to a chained step when one faction scope emitted multiple money changes.
        for i in 0..count {
            let mut entry = self.entries.at(i);
            if entry.cur_cents == old_cents && entry.cur_cents != entry.target_cents {
                entry.cur_cents = new_cents;
                if entry.cur_cents == entry.target_cents {
                    self.remove(i);
                } else {
                    self.entries.set_at(i, entry);
                }
                return entry.slot;
            }
        }
        0
    }
}

/// Frame-thread presentation-only table of recent separate-company money changes.
static MONEY_TRANSFERS: MoneyTransfers = MoneyTransfers::new();

/// Record a separate-company balance change performed while `g_PlayerFaction` was swapped for `slot`.
pub(crate) fn note_money_transfer(slot: u32, old_cents: i64, new_cents: i64, tick: u64) {
    MONEY_TRANSFERS.note(slot, old_cents, new_cents, tick);
}

/// Consume and return the owning slot (`2..=PLAYER_SLOTS`) for a delivering `PlayerMoneyUpdatedEvent`, or 0.
pub(crate) fn take_money_transfer(old_cents: i64, new_cents: i64, tick: u64) -> u32 {
    MONEY_TRANSFERS.take(old_cents, new_cents, tick)
}

/// Clear any pending money-transfer ownership notes across session boundaries.
pub(crate) fn reset_money_transfers() {
    MONEY_TRANSFERS.clear();
}

/// True when the current MD frame is `Notifications.Init.PlayerMoneyTransfer` (or `Notifications.PlayerMoneyTransfer`).
pub fn is_player_money_transfer(frame_kind: u32, frame_name: &[u8]) -> bool {
    if frame_kind != FRAME_KIND_MD {
        return false;
    }
    frame_name
        .strip_prefix(b"Notifications.")
        .is_some_and(|rest| notification_cue(rest) == b"PlayerMoneyTransfer")
}

/// Who should see an unowned MD notification when no cue owner (`show_slot`) is set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Audience {
    /// Belongs solely to the acting player's client (even in coop).
    Personal,
    /// Belongs to the acting player's company (isolated in own-companies mode, shared in coop).
    Company,
    /// Truly galaxy-wide or debug notification shown on every client.
    Global,
    /// Unclassified frame (e.g. shared story or AI without an owner): follow scope, else pass.
    Unclassified,
}

/// Client-local inputs for deciding whether an unowned `show_notification` displays here.
#[derive(Clone, Copy)]
pub struct NotificationContext<'a> {
    /// This client's own slot (`1..=PLAYER_SLOTS`), or 0 when unassigned.
    pub own: u32,
    /// Fleet-ship presentation slot (`mpp_present_slot`: ordered or own-company AI), 0 none.
    pub present: u32,
    /// Active player execution scope (`pstk_scope_slot`, `2..=PLAYER_SLOTS`), 0 outside guest scopes.
    pub scope: u32,
    /// Current script frame kind (`SCRIPT_RNG_MD` = 2, `SCRIPT_RNG_AI` = 1, 0 none).
    pub frame_kind: u32,
    /// Current script frame path (`<script>.<root>.<...>.<cue>`), empty when unavailable.
    pub frame_name: &'a [u8],
    /// Whether `own` shares a company faction with slot 1 (true in coop or when unreadable).
    pub same_company_slot1: bool,
    /// Whether `own` shares a company faction with `scope` (true in coop or when unreadable).
    pub same_company_scope: bool,
}

/// Company-scoped cues inside `md/notifications.xml` (isolated per company in factions mode, shared in coop).
const COMPANY_NOTIFICATION_CUES: &[&[u8]] = &[
    b"PlayerMoneyTransfer",
    b"BaseRelationChanged",
    b"TempRelationDropped",
    b"PlayerDiscountCommission",
    b"BlueprintUnlocked",
    b"PlayerOwnedKilled",
    b"PlayerOwnedAttacked",
    b"PlayerAlert",
    b"VentureMissionCompleted",
];

/// Extract the cue segment inside `Notifications.` after an optional `Init.` root.
fn notification_cue(rest: &[u8]) -> &[u8] {
    let tail = rest.strip_prefix(b"Init.").unwrap_or(rest);
    match tail.iter().position(|&b| b == b'.') {
        Some(dot) => &tail[..dot],
        None => tail,
    }
}

/// Check whether `haystack` contains the byte slice `needle`.
fn contains_bytes(haystack: &[u8], needle: &[u8]) -> bool {
    !needle.is_empty() && haystack.windows(needle.len()).any(|w| w == needle)
}

/// Classify an unowned MD frame path into its lower-left notification audience.
pub fn classify_md_frame(frame_kind: u32, frame_name: &[u8]) -> Audience {
    if frame_kind != FRAME_KIND_MD || frame_name.is_empty() {
        return Audience::Unclassified;
    }
    if let Some(rest) = frame_name.strip_prefix(b"Notifications.") {
        let cue = notification_cue(rest);
        if cue.is_empty() || cue == b"Debug" {
            return Audience::Global;
        }
        if COMPANY_NOTIFICATION_CUES.contains(&cue) {
            return Audience::Company;
        }
        return Audience::Personal;
    }
    if frame_name.starts_with(b"PlayerReputation.")
        || frame_name.starts_with(b"Diplomacy.")
        || frame_name.starts_with(b"MC_Management.")
        || frame_name.starts_with(b"Terraforming.")
    {
        return Audience::Company;
    }
    if frame_name.starts_with(b"Signal_Leaks.")
        || frame_name.starts_with(b"PlacedObjects.")
        || frame_name.starts_with(b"Modes.")
        || frame_name.starts_with(b"Tutorial_")
    {
        return Audience::Personal;
    }
    if let Some(rest) = frame_name.strip_prefix(b"GenericMissions.") {
        if contains_bytes(rest, b"GenericNewsLogbookEntry") {
            return Audience::Global;
        }
        return Audience::Personal;
    }
    Audience::Unclassified
}

/// True when slots `a` and `b` share a company faction (or when either slot/faction is unavailable).
pub fn same_company(a: u32, b: u32, faction_a: Address, faction_b: Address) -> bool {
    if a == b || a == 0 || b == 0 || faction_a.is_null() || faction_b.is_null() {
        return true;
    }
    faction_a == faction_b
}

/// Whether what the cue `cue_name` shows, run for nobody in particular, is about one player or company, and this client's
/// company is another one (`is_own`: the same). In one shared company this never hides anything.
pub fn is_another_companys(frame_kind: u32, cue_name: &[u8], is_own: bool) -> bool {
    !is_own && matches!(classify_md_frame(frame_kind, cue_name), Audience::Personal | Audience::Company)
}

/// Whether an unowned `show_notification` (where `show_slot() == 0`) should display on this client.
pub fn keep_notification(ctx: NotificationContext<'_>) -> bool {
    if ctx.own == 0 || ctx.own > PLAYER_SLOTS {
        return true;
    }
    if ctx.present != 0 {
        return ctx.present == ctx.own;
    }
    if (1..=PLAYER_SLOTS).contains(&ctx.scope) {
        return match classify_md_frame(ctx.frame_kind, ctx.frame_name) {
            Audience::Global => true,
            Audience::Company => ctx.same_company_scope,
            Audience::Personal | Audience::Unclassified => ctx.scope == ctx.own,
        };
    }
    match classify_md_frame(ctx.frame_kind, ctx.frame_name) {
        Audience::Personal => ctx.own == 1,
        Audience::Company => ctx.same_company_slot1,
        Audience::Global | Audience::Unclassified => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Build a base context for client `own` in coop or own-companies mode.
    fn ctx<'a>(own: u32, own_companies: bool, frame_name: &'a [u8]) -> NotificationContext<'a> {
        NotificationContext {
            own,
            present: 0,
            scope: 0,
            frame_kind: FRAME_KIND_MD,
            frame_name,
            same_company_slot1: own == 1 || !own_companies,
            same_company_scope: !own_companies,
        }
    }

    /// P1 personal ship/mode/pickup/scan/tutorial notifications appear ONLY on P1, even in coop.
    #[test]
    fn p1_personal_notifications_suppressed_on_p2_in_coop_and_factions() {
        let personal_cues: &[&[u8]] = &[
            b"Notifications.Init.TravelModeStarted",
            b"Notifications.Init.TravelModeCharging",
            b"Notifications.Init.ModeStarted",
            b"Notifications.Init.AutopilotTargetSet",
            b"Notifications.Init.OutOfAmmo",
            b"Notifications.Init.DropCollected",
            b"Notifications.Init.CollectDropFailed_NoCargoStorage",
            b"Notifications.Init.VolatileInventoryRemoved",
            b"Notifications.Init.PlayerOpensCrate",
            b"Notifications.Init.ChangedJurisdiction",
            b"Notifications.Init.IllegalCargoDropped.IllegalCargoDropped_Sp",
            b"Notifications.Init.SignalUnlockStarted",
            b"Notifications.Init.SignalUnlockFinished",
            b"Notifications.Init.SpaceSuitWeaponActivated",
            b"Notifications.Init.RecyclableNearFurnace",
            b"Notifications.Init.ProcessingRecyclable",
            b"Signal_Leaks.PlayerScannedLeak",
            b"PlacedObjects.Init.Dropped",
            b"Modes.ScanMode",
            b"Tutorial_Flight.Hint",
            b"GenericMissions.Signal_Leak_Unlocked_Finished",
        ];
        for &cue in personal_cues {
            assert_eq!(classify_md_frame(FRAME_KIND_MD, cue), Audience::Personal);
            for own_companies in [false, true] {
                assert!(keep_notification(ctx(1, own_companies, cue)), "P1 must see {cue:?}");
                assert!(!keep_notification(ctx(2, own_companies, cue)), "P2 must NOT see {cue:?}");
            }
        }
    }

    /// P2 scoped notifications (personal or unclassified in scope 2) appear ONLY on P2, suppressed on P1.
    #[test]
    fn p2_scoped_notifications_suppressed_on_p1() {
        for &cue in &[b"Signal_Leaks.PlayerScannedLeak".as_slice(), b"SomeMod.CustomAction".as_slice()] {
            let mut p1 = ctx(1, false, cue);
            p1.scope = 2;
            p1.same_company_scope = true;
            assert!(!keep_notification(p1));

            let mut p2 = ctx(2, false, cue);
            p2.scope = 2;
            p2.same_company_scope = true;
            assert!(keep_notification(p2));
        }
    }

    /// Company notifications (trades/money/rep/property) isolate P1 vs P2 in own-companies, share in coop.
    #[test]
    fn company_notifications_isolate_in_own_companies_and_share_in_coop() {
        let company_cues: &[&[u8]] = &[
            b"Notifications.Init.PlayerMoneyTransfer",
            b"Notifications.Init.BaseRelationChanged",
            b"Notifications.Init.TempRelationDropped",
            b"Notifications.Init.PlayerDiscountCommission",
            b"Notifications.Init.BlueprintUnlocked",
            b"Notifications.Init.PlayerOwnedKilled",
            b"Notifications.Init.PlayerOwnedAttacked",
            b"Notifications.Init.PlayerAlert",
            b"PlayerReputation.Base",
            b"Diplomacy.Action5_OngoingEffects",
            b"MC_Management.Thread_Manager_Cleanup",
            b"Terraforming.TerraformingProjectCompletedSucessfully",
        ];
        for &cue in company_cues {
            assert_eq!(classify_md_frame(FRAME_KIND_MD, cue), Audience::Company);
            // Own companies: P1's company alert shows on P1 only.
            assert!(keep_notification(ctx(1, true, cue)));
            assert!(!keep_notification(ctx(2, true, cue)));
            // Own companies: P2's company alert in scope 2 shows on P2 only.
            let mut p1_sees_p2 = ctx(1, true, cue);
            p1_sees_p2.scope = 2;
            p1_sees_p2.same_company_scope = false;
            assert!(!keep_notification(p1_sees_p2));
            let mut p2_sees_p2 = ctx(2, true, cue);
            p2_sees_p2.scope = 2;
            p2_sees_p2.same_company_scope = true;
            assert!(keep_notification(p2_sees_p2));
            // Coop (shared company): shows cleanly on both P1 and P2.
            assert!(keep_notification(ctx(1, false, cue)));
            assert!(keep_notification(ctx(2, false, cue)));
        }
    }

    /// Fleet ship AI notifications (ordered or own-company) follow `present` strictly.
    #[test]
    fn fleet_ship_present_slot_isolates_both_directions() {
        let p1_ship_on_p1 = NotificationContext {
            own: 1,
            present: 1,
            scope: 0,
            frame_kind: 1,
            frame_name: b"player.interaction.traderesult",
            same_company_slot1: true,
            same_company_scope: true,
        };
        let p1_ship_on_p2 = NotificationContext { own: 2, ..p1_ship_on_p1 };
        assert!(keep_notification(p1_ship_on_p1));
        assert!(!keep_notification(p1_ship_on_p2));

        let p2_ship_on_p1 = NotificationContext { own: 1, present: 2, ..p1_ship_on_p1 };
        let p2_ship_on_p2 = NotificationContext { own: 2, present: 2, ..p1_ship_on_p1 };
        assert!(!keep_notification(p2_ship_on_p1));
        assert!(keep_notification(p2_ship_on_p2));
    }

    /// Shared/global galaxy notifications display cleanly on every client in both coop and own-companies.
    #[test]
    fn global_and_shared_notifications_display_on_both_clients() {
        let shared_cues: &[&[u8]] = &[
            b"GenericMissions.GenericNewsLogbookEntry",
            b"Notifications.Init.Debug",
            b"Story_Paranid.SharedChapter",
            b"",
        ];
        for &cue in shared_cues {
            for own_companies in [false, true] {
                assert!(keep_notification(ctx(1, own_companies, cue)));
                assert!(keep_notification(ctx(2, own_companies, cue)));
            }
        }
    }

    /// Player 1's standing, money and own ship's notices are not another company's; in a shared company, and for news of
    /// the galaxy or a script nobody knows, nothing is hidden.
    #[test]
    fn a_companys_notices_stay_in_it() {
        for cue in [&b"Notifications.Init.BaseRelationChanged"[..], b"Notifications.Init.TravelModeStarted"] {
            assert!(is_another_companys(FRAME_KIND_MD, cue, false));
            assert!(!is_another_companys(FRAME_KIND_MD, cue, true));
        }
        for cue in [&b"GenericMissions.GenericNewsLogbookEntry"[..], b"Some_Mod.Start", b""] {
            assert!(!is_another_companys(FRAME_KIND_MD, cue, false));
        }
        assert!(!is_another_companys(1, b"Notifications.Init.BaseRelationChanged", false));
    }

    /// Company equality compares non-null pointers and defaults to shared when unavailable.
    #[test]
    fn same_company_comparison_handles_coop_factions_and_missing_factions() {
        let f1 = Address::new(0x1000);
        let f2 = Address::new(0x2000);
        assert!(same_company(1, 1, f1, f1));
        assert!(same_company(1, 2, f1, f1));
        assert!(!same_company(1, 2, f1, f2));
        assert!(same_company(1, 2, Address::NULL, f2));
        assert!(same_company(0, 2, f1, f2));
    }

    /// Deferred `PlayerMoneyUpdatedEvent` from P2's `TransferPlayerMoneyTo` resolves to slot 2 so P1 hides it
    /// on separate companies while P2 sees it, and P1's own spending still resolves to slot 1.
    #[test]
    fn deferred_p2_money_transfer_routes_to_p2_and_hides_from_p1_on_separate_companies() {
        let transfers = MoneyTransfers::new();
        assert!(is_player_money_transfer(FRAME_KIND_MD, b"Notifications.Init.PlayerMoneyTransfer"));
        assert!(is_player_money_transfer(FRAME_KIND_MD, b"Notifications.PlayerMoneyTransfer"));
        assert!(!is_player_money_transfer(FRAME_KIND_MD, b"Notifications.Init.BlueprintUnlocked"));
        assert!(!is_player_money_transfer(1, b"Notifications.Init.PlayerMoneyTransfer"));

        // P2 spends 31,328 Cr (3,132,800 cents) at tick 26343 inside ui_trade::scope_enter(2).
        transfers.note(2, 10_000_000, 6_867_200, 26_343);
        // Unrelated P1 spending at the same tick must not consume P2's record.
        assert_eq!(transfers.take(5_000_000, 4_900_000, 26_343), 0);
        // P2's deferred event drains at tick 26343 -> attributed to slot 2.
        let owner = transfers.take(10_000_000, 6_867_200, 26_343);
        assert_eq!(owner, 2);
        // Consumed once.
        assert_eq!(transfers.take(10_000_000, 6_867_200, 26_343), 0);

        let cue = b"Notifications.Init.PlayerMoneyTransfer";
        // Separate companies: P1 suppresses P2's transfer, P2 displays it.
        let mut on_p1 = ctx(1, true, cue);
        on_p1.scope = owner;
        on_p1.same_company_scope = false;
        assert!(!keep_notification(on_p1));

        let mut on_p2 = ctx(2, true, cue);
        on_p2.scope = owner;
        on_p2.same_company_scope = true;
        assert!(keep_notification(on_p2));

        // Coop (shared company): both P1 and P2 still display it.
        let mut coop_p1 = ctx(1, false, cue);
        coop_p1.scope = owner;
        coop_p1.same_company_scope = true;
        assert!(keep_notification(coop_p1));
    }

    /// Multiple sub-transfers inside one faction scope chain through `cur_cents -> target_cents` and expire cleanly.
    #[test]
    fn money_transfers_handle_chained_events_capacity_and_expiry() {
        let transfers = MoneyTransfers::new();
        // Slot 1 or no-op changes are ignored.
        transfers.note(1, 100, 50, 10);
        transfers.note(2, 100, 100, 10);
        assert_eq!(transfers.take(100, 50, 10), 0);

        // Chained events: 1000 -> 700 -> 400 inside a single scope for slot 3.
        transfers.note(3, 1_000, 400, 20);
        assert_eq!(transfers.take(1_000, 700, 20), 3);
        assert_eq!(transfers.take(700, 400, 21), 3);
        assert_eq!(transfers.take(700, 400, 21), 0);

        // Expiry past MONEY_TRANSFER_TICKS drops stale entries.
        transfers.note(2, 500, 250, 100);
        assert_eq!(transfers.take(500, 250, 100 + MONEY_TRANSFER_TICKS + 1), 0);

        // Capacity bound evicts oldest entries.
        for i in 0..=MONEY_TRANSFER_LIMIT as i64 {
            transfers.note(2, 10_000 + i, 9_000 + i, 200);
        }
        assert_eq!(transfers.take(10_000, 9_000, 200), 0);
        assert_eq!(transfers.take(10_001, 9_001, 200), 2);
    }
}
