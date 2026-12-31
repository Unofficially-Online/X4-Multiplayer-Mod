//! gate.boot and gate.load_requested. The probe's option mask (tools/dev/native_gate_probe.lua) has one
//! bit per module; a bit is refused (10) without the bits it needs (NEEDS: every bit of `all` and, when
//! `any` is not 0, at least one bit of `any`; any failing rule gives the same 10, so the rules are a plain
//! table). A UI reload repeating the owned session's arguments gets 0; an unused gate starts (start_gate
//! with the boot) and then installs each set option's module in C's fixed order (INSTALLS), the first
//! refusal stopping the gate with its code. The session's state and every module's install stay C's
//! (imports); boot_options is C's variable.
use x4::c::c_int;
use x4::lua::Lua;
use x4::{CText, float, image, os};

use super::c_api;
use super::gates_start::{enable_path_experiment, start_gate};
use super::pins_check::hash_ok;
use super::stops_finish;
use super::types::{REGISTRY_MD_BIT, REQUEST_OPTION, SOLVER_OPTION};

/// The module bits below the reserved ones (bits 0..49).
const MODULE_BITS: u64 = (1 << 50) - 1;
/// The reserved bits a mask may carry beside the module bits.
const RESERVED_BITS: u64 = SOLVER_OPTION | REGISTRY_MD_BIT | REQUEST_OPTION;
/// The largest whole number a double holds exactly (2^53 - 1).
const OPTIONS_MAX: f64 = 9_007_199_254_740_991.0;
/// A refused option mask or argument.
const REFUSED: u32 = 10;
/// The parameter pin (checked before the parameters are enabled): RVA, length, SHA-256, its stop.
const PARAMS_PIN: (u32, u32, &core::ffi::CStr) =
    (0xea_1e80, 0xb9f, c"2db0c3a56629a30189d8112ee5e9dec726ddabec4805380cdb7e8a6ec4c2deff");
/// The token's hex length.
const TOKEN_HEX: u32 = 32;
/// The digest's hex length.
const DIGEST_HEX: u32 = 64;

/// Bit `n`.
const fn bit(n: u32) -> u64 {
    1 << n
}

/// One needs rule: `when` set needs every bit of `all` and (unless 0) one bit of `any`.
struct Need {
    /// The option bit the rule is about.
    when: u64,
    /// Every one of these bits is needed.
    all: u64,
    /// One of these bits is needed (0: no such need).
    any: u64,
}

/// The needs, in C's order.
const NEEDS: [Need; 17] = [
    Need { when: REQUEST_OPTION, all: SOLVER_OPTION, any: 896 },
    Need { when: SOLVER_OPTION, all: bit(46) | 1, any: 28 },
    Need { when: bit(49), all: bit(48), any: 0 },
    Need { when: bit(47), all: bit(48), any: 0 },
    Need { when: bit(48), all: bit(46) | bit(41), any: 0 },
    Need { when: REGISTRY_MD_BIT, all: bit(46) | 1 | bit(41), any: 96 },
    Need { when: bit(45), all: bit(44), any: 0 },
    Need { when: bit(44), all: bit(22) | bit(21), any: 0 },
    Need { when: bit(42), all: bit(41), any: 0 },
    Need { when: bit(39), all: bit(38), any: 0 },
    Need { when: bit(38), all: bit(37), any: 0 },
    Need { when: bit(37), all: bit(36) | 1, any: 0 },
    Need { when: bit(36), all: 0, any: 96 },
    Need { when: bit(35), all: bit(33) | 512 | 1, any: 0 },
    Need { when: bit(34), all: bit(33) | 512, any: 0 },
    Need { when: bit(31), all: 16, any: 0 },
    Need { when: bit(32), all: 8, any: 0 },
];

/// One install: when any bit of `when` is set, `install(options)`; refused, the gate stops with `stop`.
struct Install {
    /// The option bits that ask for this install (any of them).
    when: u64,
    /// The install, given the whole mask (its flags); false when refused.
    install: fn(u64) -> bool,
    /// The gate's stop code when the install is refused.
    stop: u32,
}

/// Whether `options` has any bit of `mask` (C's `(boot_options & mask) != 0`).
fn has(options: u64, mask: u64) -> bool {
    options & mask != 0
}

/// An install's flag argument: 1 when `options` has any bit of `mask`, else 0.
fn on(options: u64, mask: u64) -> c_int {
    c_int::from(has(options, mask))
}

/// The installs, in C's fixed order.
const INSTALLS: [Install; 19] = [
    Install { when: bit(46), install: |_| c_api::world_identity_install_c() != 0, stop: 71 },
    Install { when: 3, install: |o| enable_path_experiment((o & 3) as u32), stop: 21 },
    Install {
        when: 28,
        install: |o| c_api::flight_install_c(on(o, 8), on(o, 16), on(o, bit(31)), on(o, bit(32))) != 0,
        stop: 28,
    },
    Install { when: 96, install: |o| c_api::ai_install_c(on(o, 64)) != 0, stop: 29 },
    Install { when: bit(41), install: |o| c_api::interrupt_install_c(on(o, bit(42))) != 0, stop: 67 },
    Install { when: bit(36), install: |_| c_api::radar_install_c() != 0, stop: 59 },
    Install {
        when: bit(37),
        install: |o| c_api::gravidar_install_c(on(o, bit(38)), on(o, bit(39))) != 0,
        stop: 61,
    },
    Install { when: 896, install: |o| c_api::agent_install_c(on(o, 256), on(o, 512)) != 0, stop: 31 },
    Install {
        when: bit(33),
        install: |o| c_api::spline_install_c(on(o, bit(34)), on(o, bit(35))) != 0,
        stop: 57,
    },
    Install { when: 3072, install: |o| c_api::ship_install_c(on(o, 2048)) != 0, stop: 33 },
    Install { when: 24576, install: |o| c_api::weapon_install_c(on(o, 16384)) != 0, stop: 37 },
    Install { when: 4096, install: |_| params_enable(), stop: 35 },
    Install { when: 32768, install: |_| c_api::params_install_c() != 0, stop: 39 },
    Install {
        when: 458_752,
        install: |o| c_api::nav_install_c(on(o, 131_072), on(o, 262_144)) != 0,
        stop: 41,
    },
    Install { when: 524_288, install: |_| c_api::velocity_install_c() != 0, stop: 43 },
    Install { when: 7_340_032, install: shape_install, stop: 45 },
    Install { when: 25_165_824, install: |o| c_api::bullet_install_c(on(o, bit(24))) != 0, stop: 47 },
    Install { when: 100_663_296, install: |o| c_api::death_install_c(on(o, bit(26))) != 0, stop: 49 },
    Install {
        when: 1_879_048_192,
        install: |o| c_api::attention_install_c(on(o, bit(29)), on(o, bit(30))) != 0,
        stop: 53,
    },
];

/// The shapes' install with its four flags (seed, initial, docking, full).
fn shape_install(o: u64) -> bool {
    c_api::shape_install_c(on(o, bit(21)), on(o, bit(22)), on(o, bit(44)), on(o, bit(45))) != 0
}

/// Whether the step applies to `options` and its install refuses.
fn refused_by(step: &Install, options: u64) -> bool {
    has(options, step.when) && !(step.install)(options)
}

/// The parameter pin checked, then the parameters enabled (C's params_enabled = 1).
fn params_enable() -> bool {
    let (rva, length, sha) = PARAMS_PIN;
    if !hash_ok(image::address(rva), length, CText::of(sha)) {
        return false;
    }
    c_api::params_enable_c();
    true
}

/// C's boot_option_mask_valid: a whole number 0..2^53-1 of module bits and the three reserved bits.
fn mask_valid(options: f64) -> bool {
    options.is_finite()
        && (0.0..=OPTIONS_MAX).contains(&options)
        && float::floor(options) == options
        && float::to_u64_c(options) & !(MODULE_BITS | RESERVED_BITS) == 0
}

/// Whether `options` holds every bit of the rule's `all` and (unless 0) a bit of its `any`.
fn needs_met(options: u64, need: &Need) -> bool {
    options & need.all == need.all && (need.any == 0 || has(options, need.any))
}

/// Whether a valid mask breaks a needs rule.
fn needs_missing(options: u64) -> bool {
    NEEDS.iter().any(|need| has(options, need.when) && !needs_met(options, need))
}

/// Whether the arguments repeat the owned session's (a UI reload of this process's boot).
fn reload_of_owned(slot: u32, port: u32, token: CText, digest: CText, options: u64) -> bool {
    c_api::boot_mode.get() != 0
        && c_api::used_c() != 0
        && c_api::stats_active_c() != 0
        && slot == c_api::stats_slot_c()
        && port == c_api::remote_port.get()
        && options == c_api::boot_options.get()
        && c_api::valid_hex_c(token, TOKEN_HEX) != 0
        && c_api::secret_is_c(token) != 0
        && c_api::valid_hex_c(digest, DIGEST_HEX) != 0
        && c_api::initial_digest_is_c(digest) != 0
}

/// gate.boot(slot, port, token, timeout, digest, options): 10 refused, 0 started (or a repeated reload), else
/// the stop of the start or of the first install refused.
pub fn boot(lua: &mut Lua) -> i32 {
    let slot = float::to_u32_c(lua.number(1));
    let port = float::to_u32_c(lua.number(2));
    let token = lua.text_c(3);
    let digest = lua.text_c(5);
    let number = lua.number(6);
    let mut result = REFUSED;
    if mask_valid(number) && !needs_missing(float::to_u64_c(number)) {
        let options = float::to_u64_c(number);
        if reload_of_owned(slot, port, token, digest, options) {
            result = 0;
        } else if c_api::used_c() == 0 {
            result = start_gate(slot, port, token, float::to_u32_c(lua.number(4)), digest, true);
            if result == 0 {
                c_api::boot_options.set(options);
                if let Some(refused) = INSTALLS.iter().find(|step| refused_by(step, options)) {
                    stops_finish::finish(refused.stop);
                    result = refused.stop;
                }
            }
        }
    }
    lua.push_number(f64::from(result));
    1
}

/// gate.load_requested: 1 when the boot's save load is asked for (phase 0 to 1) on the UI thread, else 0.
pub fn load_requested(lua: &mut Lua) -> i32 {
    let mut ok = c_api::boot_mode.get() != 0
        && c_api::stats_active_c() != 0
        && c_api::boot_phase.get() == 0
        && os::thread_id() == c_api::ui_thread.get();
    // C asks again before it moves the phase.
    ok = ok && c_api::stats_active_c() != 0 && c_api::boot_phase.get() == 0;
    if ok {
        c_api::boot_phase.set(1);
        // X4MP_LOAD_TRAFFIC_ONCE: the region camera's single traffic attempt starts at the load request.
        c_api::load_traffic_begin_c();
        c_api::load_nodes_c(); // no mining nodes in the loading frames (x4/physics/mining_nodes.h)
        c_api::uiguard_admit_wait_c(); // X4's Lua runs in the loading frames, and nothing captures its calls yet
        // Guarantee load_fast IAT hooks are armed before LoadGame even when path_parallel is off.
        let _ = x4::perf_hooks::init_from_host();
    }
    lua.push_number(f64::from(u8::from(ok)));
    1
}
