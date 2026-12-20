//! Presentation-only isolation for lower-left ticker notifications (`show_notification`, row 5).
//! Classifies unowned MD frames into personal, company, or global audiences and routes fleet/scoped calls
//! to their owning client without touching simulation state or script control flow.
use x4::Address;

use super::types::{FRAME_KIND_MD, PLAYER_SLOTS};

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
}
