//! The live and stop rows share the same counters and the last observed radar camera.
use x4::Row;

use super::c_api;
use super::types::{CHAIN_SHOWN, FULL, HUNG, OBSERVE, ROTATE, YAW};

/// Room for the comma-separated hexadecimal ancestor chain and its terminator.
pub const CHAIN_BYTES: usize = CHAIN_SHOWN as usize * 10 + 2;

/// The mode name keeps the simulated-only variant distinct after arming.
fn mode() -> &'static str {
    match c_api::mode() {
        ROTATE => {
            if c_api::lag_on() != 0 {
                "rotate"
            } else {
                "rotate_sim"
            }
        }
        OBSERVE => "observe",
        _ => "off",
    }
}

/// Snapshot the chain before starting the row, using the original bounded hexadecimal formatting.
pub fn chain(out: &mut [u8; CHAIN_BYTES]) {
    let mut at = 0;
    let mut i = 0;
    out[0] = 0;
    while i < c_api::chain_n() && at + 10 < out.len() {
        at += c_api::format_chain(&mut out[at..], i);
        i += 1;
    }
    if at == 0 {
        out[0] = b'-';
        out[1] = 0;
    }
}

/// The prefix through model counts, residuals and the last, average and maximum turn in milliradians.
fn counters(row: &mut Row) {
    row.text("mode", mode());
    row.int("armed", c_api::armed());
    row.int("active", c_api::active());
    row.ctext("stage", c_api::stage());
    row.ctext("why", c_api::why());
    row.u64("calls", c_api::calls());
    row.u64("idle", c_api::idle());
    row.u64("found", c_api::found());
    row.u64("no_focus", c_api::no_focus());
    row.u64("table", c_api::table());
    row.u64("frame_miss", c_api::frame_miss());
    row.u64("level", c_api::level());
    row.key("model");
    row.append_u64(c_api::yaw());
    row.append_text("/");
    row.append_u64(c_api::full_model());
    row.append_text("/");
    row.append_u64(c_api::miss());
    row.key("residual");
    row.append_general(if c_api::residual_last() < 1e29 { c_api::residual_last() } else { -1.0 }, 3);
    row.append_text("/");
    row.append_general(c_api::residual_max(), 3);
    row.general("centre_err", c_api::centre_err_max(), 3);
    row.u64("identity", c_api::identity());
    row.u64("rehung", c_api::rehung());
    row.u64("written", c_api::written_count());
    row.u64("restores", c_api::restores());
    row.u64("eye", c_api::eye());
    row.u64("foreign", c_api::foreign());
    row.u64("cached", c_api::cached());
    row.u64("full", c_api::full());
    row.u64("nested", c_api::nested());
    row.key("d_mrad");
    row.append_fixed(c_api::d_last() * 1000.0, 3);
    row.append_text("/");
    row.append_fixed(c_api::mean() * 1000.0, 3);
    row.append_text("/");
    row.append_fixed(c_api::d_max() * 1000.0, 3);
    row.u64("d_n", c_api::turn_count());
    row.i64("failures", c_api::failures());
}

/// Append the last camera and the model diagnostics to the mode counters.
pub fn status(row: &mut Row, chain: x4::CText) {
    counters(row);
    row.int("restored", c_api::restored());
    row.key("camera");
    row.append_uint(c_api::index());
    row.append_text(":");
    row.append_hex_u64(c_api::camera().value() as u64);
    row.key("anchor");
    row.append_hex_u64(c_api::anchor().value() as u64);
    row.append_text(":");
    row.append_hex(c_api::anchor_vt());
    row.hex_u64("holomap", c_api::holomap().value() as u64);
    row.hex_u64("focus", c_api::focus());
    row.hex_u64("ship", c_api::ship().value() as u64);
    row.key("zone");
    row.append_hex_u64(c_api::zone().value() as u64);
    row.append_text("@");
    row.append_uint(c_api::zone_at());
    row.uint("count", c_api::count());
    row.ctext("chain", chain);
    row.key("ids");
    for i in 0..c_api::chain_n() {
        row.append_text(if i == 0 { "" } else { "," });
        row.append_hex_u64(c_api::chain_id(i));
    }
    row.append_text(if c_api::chain_n() == 0 { "-" } else { "" });
    let model = match c_api::model() {
        YAW => "yaw",
        FULL => "full",
        HUNG => "hung",
        _ => "none",
    };
    row.text("model_last", model);
    row.key("lag");
    row.append_u64(c_api::lag());
    row.append_text("/");
    row.append_general(c_api::lag_max(), 3);
    row.u64("refill", c_api::refill());
    row.key("other");
    row.append_u64(c_api::other());
    row.append_text("/");
    row.append_general(c_api::other_max(), 3);
    row.key("big");
    row.append_u64(c_api::big());
    row.append_text("/");
    row.append_general(c_api::big_max(), 3);
    row.key("hung");
    row.append_u64(c_api::hung());
    row.append_text("/");
    row.append_u64(c_api::hung_whole());
    row.u64("map_turned", c_api::map_turned());
}
