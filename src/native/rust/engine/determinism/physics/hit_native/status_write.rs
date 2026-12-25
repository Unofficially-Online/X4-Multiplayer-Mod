//! The wire receipt uses snprintf widths. The diagnostic row also supports the gate's widest-value mode.
use x4::Row;

use super::super::hit_claims::RESULTS;
use super::c_api;
use super::claims_apply::Report;

/// Emit the header and only begin another outcome while the previous one fits.
pub fn receipt(row: &mut Row<'_>, tick: u64, report: &Report) -> i32 {
    row.format_u64(c"HITS_1:%llu", tick);
    row.format_u32(c":%u", report.count);
    row.format_u64(c":%016llx", report.receipt);
    for result in &report.outcomes[..report.count as usize] {
        if row.end() <= 0 {
            break;
        }
        row.format_u32(c",%u", result.slot);
        row.format_u64(c"/%016llx", result.projectile);
        row.format_u64(c"/%016llx/", result.target);
        row.append_ctext(c_api::result_name(result.result));
    }
    row.end()
}

/// Emit HIT_CLAIMS fields in the order consumed by the diagnostic and Lua readers.
pub fn status(row: &mut Row<'_>) -> i32 {
    let policies = ["none", "shooter", "victim", "first"];
    row.int("armed", c_api::ARMED.get());
    row.int("installed", c_api::INSTALLED.get());
    row.int("live", c_api::live_value());
    row.text("policy", policies.get(c_api::POLICY.get() as usize).unwrap_or(&"none"));
    row.u64("casts", c_api::CASTS.get());
    row.u64("foreign", c_api::FOREIGN.get());
    row.u64("keyed", c_api::KEYED_COUNT.get());
    row.u64("unkeyed", c_api::UNKEYED.get());
    row.u64("casts_early", c_api::CASTS_EARLY.get());
    row.u64("unkeyed_early", c_api::UNKEYED_EARLY.get());
    row.u64("full", c_api::FULL.get());
    row.u64("suppressed_in", c_api::SUPPRESSED_IN.get());
    row.u64("native_out", c_api::NATIVE_OUT.get());
    row.u64("eval_in", c_api::EVAL_IN.get());
    row.u64("eval_out", c_api::EVAL_OUT.get());
    row.u64("claims_in", c_api::CLAIMS_IN.get());
    row.u64("claims_out", c_api::CLAIMS_OUT.get());
    row.u64("dropped", c_api::DROPPED.get());
    row.u64("proposals", c_api::PROPOSALS.get());
    row.u64("admitted", c_api::ADMITTED.get());
    row.u64("admit_refused", c_api::ADMIT_REFUSED.get());
    row.u64("resolved", c_api::RESOLVED.get());
    row.u64("applied", c_api::APPLIED.get());
    row.u64("frames", c_api::FRAMES.get());
    row.u64("last", c_api::LAST_TICK.get());
    row.hex64("receipt", c_api::RECEIPT.get());
    row.u64("overflow", c_api::overflow());
    row.uint("queued", c_api::QUEUED.get());
    row.u64("expired", c_api::EXPIRED.get());
    for index in 0..RESULTS as u32 {
        if !row.fits() {
            break;
        }
        row.key_join_ctext(c_api::result_name(index), "");
        row.append_u64(c_api::result_count(index));
    }
    row.int("restored", c_api::RESTORED.get());
    row.ctext("stage", c_api::stage());
    row.i64("failures", c_api::failures());
    row.u64("apply_stock", c_api::APPLY_STOCK.get());
    row.uint("queued_max", c_api::QUEUED_MAX.get());
    row.end()
}
