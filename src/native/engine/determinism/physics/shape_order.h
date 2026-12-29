/* Shape order: compound children stay in build order on every client, whatever the asset loader's timing.
 * A part whose collision file is not cached is built as a stand-in, and its real child is appended when the
 * loader finishes. So the child index, and with it the contact sort keys, depended on each process's loader.
 * 'sync' loads a missing file before the part is built and keeps a replaced child at its stand-in's index.
 * Every replaced body gets the mass of its final shape. Stop 135 (SORDER_STOP_REASON).
 * On in every session: native_gate_shape_order = 'sync', native_gate_shape_keep = true.
 * History: docs/native/history/shape_order.md */

#ifndef X4MP_RUST_SHAPE_ORDER /* the C module; Rust: src/native/rust/engine */
/* Entry points (callers in core/gate.c unless named; X4's calls come through the stubs).
 *   sorder_arm(mode)                  Lua gate.shape_order(mode), frame thread, before the first frame
 *   sorder_keep(on)                   Lua gate.shape_keep(on), before or after arming
 *   sorder_remove, sorder_add         X4: the apply's removal of a stand-in and its append of the real child
 *   sorder_notify                     X4: the apply's NotifyShapeChanged, here with new mass properties
 *   sorder_prepass                    X4: Scene::Step's pre-pass ('wait' and 'sync')
 *   sorder_shape_request, _mesh_      X4: the shape builder's two file lookups ('sync')
 *   sorder_check(), sorder_owned()    every gate tick on its turn, else stop 135
 *   sorder_restore()                  at the stop
 *   sorder_status, sorder_row_text    Lua gate.shape_order_status, gate.shape_order_row
 *   sorder_hang_base, _hang_text      diagnostics/watches/step_watch.h, its watch thread during a hang
 *   sorder_entry, sorder_native_loader   also presentation/render/anim_load.h and character_play.h
 * The Lua methods are in determinism/physics/shape_order/shape_order_lua.h. */

/* Switches (session defaults: tools/dev/native_gate_defaults.lua).
 *   native_gate_shape_order        'sync' (default) | 'wait' | 'place' (also true)
 *   native_gate_shape_keep         default on with 'sync': every file the builder asked for stays cached
 *   native_gate_shape_keep_slot    test only: keep on one slot alone (the mixed proof)
 * 'place' moves a replaced child back to its index; 'wait' also applies every waiting request in the step;
 * 'sync' also loads a missing file synchronously before the part is built. */

/* Parts, in include order (each needs only the ones above it):
 *   determinism/physics/shape_order/place.h      the in-place move of a replaced child
 *   determinism/physics/shape_order/wait.h       the repeated pre-pass; the first step's pose sync
 *   determinism/physics/shape_order/cache.h      the file cache lookup, keep, the frames that load
 *   determinism/physics/shape_order/hang.h       the step watch's look at the asset loader (diagnostic)
 *   determinism/physics/shape_order/sync_load.h  the builder's lookups with the engine's synchronous load
 *   determinism/physics/shape_order/sites.h      the six patched calls: entries, stubs, pins, arm, check
 *   determinism/physics/shape_order/rows.h       SHAPE_ORDER_ROW and the status row */

/* ---- X4 sites and pins ---- */

#include "determinism/physics/shape_order/types.h"
static const unsigned char sorder_collect_bytes[14] = {0x48, 0x8b, 0x43, 0x28, 0x8b, 0x48, 0x08,
                                                       0x48, 0x8b, 0x7b, 0x10, 0x83, 0xf9, 0x01};
static const unsigned char sorder_file_node_bytes[4] = {0x48, 0x8b, 0x7f, 0x28};
static const unsigned char sorder_file_ref_bytes[10] = {0xb8, 0x01, 0x00, 0x00, 0x00,
                                                        0xf0, 0x0f, 0xc1, 0x47, 0x08};
static const sorder_call sorder_calls[SORDER_CALLS] = {
        {0xc8044u, SORDER_REMOVE},        {0xc8290u, SORDER_ADD},          {0xba65du, SORDER_PREPASS},
        {0xc0dcau, SORDER_SHAPE_REQUEST}, {0xc0dc3u, SORDER_MESH_REQUEST}, {0xc7efeu, SORDER_NOTIFY}};
static const struct {
    unsigned rva, size;
    const char *sha;
} sorder_pins[] = {
        {0xc7f30u, 0x3ceu,
         "b09b333ed0b3334cc80952263028bcf289468dd49a2d3939b8483643448cd36d"},   /* the apply */
        {0xc7e30u, 0xf1u,
         "b0edab2f0a887d2c18b19abeeebabf79f16d102ccc8e8178d97f3e2dd247ba61"},    /* its caller */
        {0x140cb10u, 0x34eu,
         "7c56f905c1d78e60d31686d852fdf33bfe739d9b75556ec3785ab18925b2b2c6"}, /* AddShape (append) */
        {0x140ce60u, 0xb3u,
         "2b84cc564f6897e9f817c14598d16de87d2d8cbe5d2faa61caf10e2fa140cb37"},  /* RemoveShape */
        {0x140c5c0u, 0x4au,
         "958ea9112821ff3db9f24aa43db949341f2e2591d7f18d93312d9994b8bcd2d8"},  /* CalculateSubShapeBounds */
        {0x14061e0u, 0x274u,
         "10a072513db8d1e35618df6e84d2c9fa875a6325355748788f61c8b0defe22b5"}}; /* NotifyShapeChanged */
static const struct {
    unsigned rva, size;
    const char *sha;
} sorder_wait_pins[] = {
        {0xbdc80u, 0x8ceu,
         "c4133b41f4e9cb76c1da194ed74afb47da251a8cde0ea4050ebbbb262c641f42"},  /* the pre-pass */
        {0xbdac0u, 0xd5u,
         "d6bd613ed0f3cc4f7ea2681c1cb36a82b70a6927253b7fc6deb3cf06259ffdc4"},   /* ready list +0x740 */
        {0xbdba0u, 0xd5u,
         "21dc99edeed3e587ca0771485a93c9f5bacf1fb5d2743cafd82cb8f5c2edbc85"},   /* ready list +0x1750 */
        {0xba640u, 0x28u,
         "d21fe222fce5a3c59cd5ecab8a6d1a828dc6ec75c4cc94d429dce72cb89a4381"}, /* Scene::Step's pre-pass call */
        {0xbb031u, 0x23u,
         "93a1306fd130506d7cdf9ccdad4251fa0f0941a1cab5e068fc5915cee82b7a5a"}}; /* the write-back's flag +0x4b: read, call, clear */
static const struct {
    unsigned rva, size;
    const char *sha;
} sorder_sync_pins[] = {
        {0xb1d40u, 0x311u,
         "e8a4d750c189f2f79e28f8ace27e45b2c8f3ecf49fd4e78350dd89a46f32e87c"}, /* shape file lookup/request */
        {0xb2060u, 0x319u,
         "057b39a5bdccb2e0957d9e7de4dfe56e4c8fe8e208cdf5eed2cf29fac76f6f11"}, /* mesh file lookup/request */
        {0x14bab90u, 0x246u,
         "252b92d6ae56a121c5f2ff3c64296a212541a4b8e647bbbd41450e557a4e4e7d"}, /* GetAssetIntern */
        {0xc0d8bu, 0x44u,
         "ece608be0bdba263b8e67ad9ea1be38f3a005f28c5dad6126e900a0ac1e27b2f"}, /* the builder's two calls */
        {0x14bb1d0u, 0x158u,
         "3d8ea0dfd151fa903d557af2356a2483deb04dd2d075de83f51c067733d201c4"}, /* the load queue */
        {0x14dc750u, 0x1d0u,
         "c955b702b116e56312397c65147b13ed9420c56507e809875b0ff523a643b479"}}; /* XLib::AssetLoadThread's loop */

/* ---- Records and state, shared by the parts ---- */

static int sorder_installed, sorder_restored, sorder_mode;
static unsigned sorder_done;
static unsigned char *sorder_stubs;
static sorder_current sorder_cur;
static sorder_row sorder_ring[SORDER_RING];
static volatile LONG64 sorder_rows, sorder_failures;
static uint64_t sorder_removals, sorder_moves, sorder_appends, sorder_native, sorder_tick = UINT64_MAX,
                                                                              sorder_frame_moves;
static uint64_t sorder_waits, sorder_wait_passes, sorder_wait_us, sorder_wait_max_us, sorder_last_pending;
static uint64_t sorder_given_up, sorder_given_up_file, sorder_late, sorder_late_file,
        sorder_behind_file; /* late_file while the loader is not through with it: no step waits meanwhile */
static uint64_t sorder_requests, sorder_cached_hits, sorder_loads, sorder_load_us, sorder_load_max_us,
        sorder_passed, sorder_alt_keys, sorder_mass_forced;
static uint64_t sorder_resident, sorder_invalid, sorder_unloaded, sorder_boot_moves, sorder_boot_forced,
        sorder_boot_loads, sorder_boot_native;
static void *sorder_scenes_seen[SORDER_SCENES];
static unsigned sorder_scenes_count;
static uint64_t sorder_scene_syncs, sorder_sync_tick;
/* Keep and the distinct-file counters: the set of files the builder asked for, each with its flags.
 * MoveWorker only. */
static int sorder_keep_on;
static uint64_t sorder_seen[SORDER_SEEN];
static uint8_t sorder_seen_flags[SORDER_SEEN]; /* 1 asked for, 2 held */
static uint64_t sorder_files, sorder_first_loads, sorder_repeat_loads, sorder_held, sorder_held_full;
static uint64_t sorder_direct;
static int sorder_sync_tick_set;
static const char *sorder_stage = "idle";

/* ---- Shared helpers ---- */

static int sorder_fail(const char *why) {
    sorder_stage = why;
    InterlockedIncrement64(&sorder_failures);
    return 0;
}
/* In-place moves and mass requests: every frame after arming, MoveWorker only (at a late join's admission
 * the main thread, runtime_ids/c_shared.h). */
static int sorder_ready(void) {
    return sorder_installed && stats.active && step_makes_here() &&
           !InterlockedCompareExchange64(&sorder_failures, 0, 0);
}
/* Waiting and synchronous loads: admitted frames only. */
static int sorder_live(void) {
    return sorder_ready() && boot_phase == 3;
}

#include "determinism/physics/shape_order/place.h"
#include "determinism/physics/shape_order/cache.h"
#include "determinism/physics/shape_order/hang.h"
#include "determinism/physics/shape_order/wait.h"
#include "determinism/physics/shape_order/sync_load.h"
#include "determinism/physics/shape_order/sites.h"
#include "determinism/physics/shape_order/rows.h"
#else
#include "determinism/physics/shape_order/rust.h"
#endif
