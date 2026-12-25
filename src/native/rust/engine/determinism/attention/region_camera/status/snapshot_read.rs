//! The bounded subrows and counters rc_status prepares before it writes the caller's buffer.
use core::sync::atomic::Ordering::Relaxed;

use x4::data::effect_object::global;
use x4::{Row, image};

use super::super::c_api;
use super::super::state::STATE;
use super::super::types::{SITES, group};

/// The local buffers retain the C capacities, including room for each terminating NUL.
pub struct Snapshot {
    /// Armed group names in enum order, or a dash.
    pub groups: [u8; 288],
    /// Installed group names in enum order, or a dash.
    pub patched: [u8; 288],
    /// Counts for the sites whose camera depends on the object.
    pub picks: [u8; 240],
    /// The view scenes module's own row.
    pub scenes: [u8; 420],
    /// The field fill mode and totals.
    pub fill: [u8; 160],
    /// Traffic row counts by phase.
    pub traffic: [u8; 120],
    /// The traffic pass module's own row.
    pub pass: [u8; 512],
    /// Nine walk probes summed by thread class.
    pub walk: [u64; 3],
    /// Effect creation attempts read from the game.
    pub attempts: u32,
    /// Effect creations culled by camera distance.
    pub culls: u32,
}

/// The traffic snapshots are off until the corresponding group is armed.
fn traffic(out: &mut [u8]) {
    let mut row = Row::begin(out);
    if c_api::armed_groups() & (1 << group::TRAFFIC_ROWS) == 0 {
        row.append_text("off");
        return;
    }
    row.append_text("early:").append_u64(c_api::traffic_early());
    row.append_text(",late:").append_u64(c_api::traffic_late());
    row.append_text(",sim:").append_u64(c_api::traffic_sim());
    row.append_text(",outside:").append_u64(c_api::traffic_outside());
}

/// The armed field fill group's view mode and counters.
fn fill(out: &mut [u8]) {
    let mut row = Row::begin(out);
    if c_api::armed_groups() & (1 << group::FIELD_FILL) == 0 {
        row.append_text("off");
        return;
    }
    row.append_text(if STATE.fill_view.get() != 0 { "view" } else { "block" });
    row.append_text(",frames:").append_u64(STATE.fill_frames.load(Relaxed) as u64);
    row.append_text(",cells:").append_u64(STATE.fill_cells.load(Relaxed) as u64);
    row.append_text(",nodes:").append_u64(STATE.fill_nodes.load(Relaxed) as u64);
    row.append_text(",spawned:").append_u64(STATE.fill_spawned.load(Relaxed) as u64);
    row.append_text(",far_bad:").append_u64(STATE.fill_far_bad.load(Relaxed) as u64);
}

/// Only object-dependent sites contribute a pick count.
fn picks(out: &mut [u8]) {
    out[0] = b'-';
    let mut row = Row::begin(out);
    for i in 0..SITES as u32 {
        if c_api::site_object(i) != 0 {
            if !row.is_empty() {
                row.append_text("/");
            }
            row.append_u64(c_api::site_picks(i));
        }
    }
}

/// Separate adjacent names with a comma, replacing the initial dash on the first name.
fn group_name(row: &mut Row<'_>, index: u32) {
    if !row.is_empty() {
        row.append_text(",");
    }
    row.append_ctext(c_api::group_name(index));
}

/// Check armed then installed on each group, reading the respective masks afresh.
fn groups(armed: &mut [u8], installed: &mut [u8]) {
    armed[0] = b'-';
    installed[0] = b'-';
    let mut names = Row::begin(armed);
    let mut patched = Row::begin(installed);
    for g in 0..group::COUNT {
        if c_api::armed_groups() & (1 << g) != 0 {
            group_name(&mut names, g);
        }
        if c_api::installed_groups() & (1 << g) != 0 {
            group_name(&mut patched, g);
        }
    }
}

/// Keep any bytes written by a partial read, just as read_local does into C's zeroed counters.
fn counter(rva: u32) -> u32 {
    let mut bytes = [0; 4];
    image::address(rva).read_into(&mut bytes);
    u32::from_ne_bytes(bytes)
}

/// Prepare the traffic and scene text, then the probes, site picks, effect counters and names.
pub fn read() -> Snapshot {
    let mut result = Snapshot {
        groups: [0; 288],
        patched: [0; 288],
        picks: [0; 240],
        scenes: [0; 420],
        fill: [0; 160],
        traffic: [0; 120],
        pass: [0; 512],
        walk: [0; 3],
        attempts: 0,
        culls: 0,
    };
    c_api::traffic_pass(&mut result.pass);
    result.scenes[0] = b'0';
    if c_api::scenes_armed() != 0 {
        c_api::scenes(&mut result.scenes);
    }
    traffic(&mut result.traffic);
    fill(&mut result.fill);
    for site in 1..=9 {
        for (class, total) in result.walk.iter_mut().enumerate() {
            *total = total.wrapping_add(c_api::probe_calls(site, class as u32));
        }
    }
    picks(&mut result.picks);
    result.attempts = counter(global::CREATE_ATTEMPTS.rva);
    result.culls = counter(global::CREATE_CULLS.rva);
    groups(&mut result.groups, &mut result.patched);
    result
}
