/* Step watch: says why a client stopped reporting, from a thread of its own (on in every session).
 * The gate's own log rows come from the Lua UI, which runs on the hung threads, so a hang leaves no trace
 * there. When X4 holds the main thread past the threshold, STEP_HANG lines go into the crash note.
 * Turn on: native_gate_step_watch = 2000 ms in every session (needs native_gate_crash_note); false: off.
 * Limits: reads only. It suspends a thread only for GetThreadContext, and never while another thread halts them all to
 * write X4's code (such a look says "halting"). At most 64 hangs a process are written.
 * History: docs/native/history/step_watch.md */

#ifndef X4MP_RUST_STEP_WATCH /* the C module; Rust: src/native/rust/engine */
/* How it works.
 * The main thread marks where it is: in X4's frame, in X4's main loop, in the gate's own code, or waiting for
 * the relay, which never counts. Each mark starts a stretch. The watch thread polls every 250 ms; a stretch
 * of the threshold or longer is a hang, with STEP_HANG lines at 1, 2, 4, 8, 16 and 32 times the threshold and
 * a STEP_HANG_END line. Each sample also writes every thread's CPU and the busiest threads' stacks. At 1 s one
 * STEP_HANG_STAND row names every thread the step may wait for with its state, awake or asleep. From 3 s
 * into a stretch the watch tells the relay the client is alive though busy (NGBUSY). A wait of 2 s or longer for
 * the relay's next step is no hang; it gets one STEP_HANG_RELAY row when it is over. */

/* Entry points (callers named).
 * The gate.* methods are in diagnostics/watches/step_watch/step_watch_lua.h.
 *   swatch_arm(threshold_ms)   lua_step_watch: the probe at load, again after a UI reload
 *   swatch_mark(where, load)   core/gate.c gate_original_once and gate_tick: who has the main thread now
 *   swatch_wait(), swatch_waited()   core/gate.c, core/net/lookahead.h, presentation/render/render_frames.h:
 *                              around a blocking wait for the relay, which is never a hang
 *   swatch_main()              the watch's own thread: one swatch_poll every 250 ms
 *   swatch_status(out, size)   lua_step_watch_status */

/* Switches and status (session defaults: tools/dev/native_gate_defaults.lua).
 *   native_gate_step_watch   on in every session: 2000, the threshold in ms (500..600000); false: off
 *   The busy notice to the relay (NGBUSY, session/leave.h) is part of this watch: no switch of its own.
 *   Stop reason: none.
 *   Status: swatch_status (gate.step_watch_status). The crash note's STEP_HANG, STEP_HANG_THREADS,
 *   STEP_HANG_THREAD, STEP_HANG_STAND, STEP_HANG_WAITED, STEP_HANG_RELAY, STEP_HANG_END and TEARDOWN_SAMPLE
 *   lines are parsed by tools and tests. */

/* Parts, in include order (each needs only the ones above it; "kept" = stays C with the module in Rust, see
 * diagnostics/watches/step_watch/c_kept.h):
 *   diagnostics/watches/step_watch/types.h     the constants and types tests and the kept parts use
 *   diagnostics/watches/step_watch/marks.h     where the main thread is: the marks and the relay's wait
 *   (the state shared by the parts, in this file)
 *   diagnostics/watches/step_watch/windows.h   kept: arming (Windows functions resolved, the thread started)
 *   diagnostics/watches/step_watch/stacks.h    kept: the module table, a frame's name, a thread's stack
 *   diagnostics/watches/step_watch/figures.h   kept: the process's memory, I/O and CPU, the wall clock
 *   diagnostics/watches/step_watch/threads.h   kept: every thread: CPU times, names, the loaders, a stand's row
 *   diagnostics/watches/step_watch/relay_wait.h   kept: how long this PC waited for the relay's next step
 *   diagnostics/watches/step_watch/lines.h     the crash note's lines: hangs, every thread, teardown
 *   diagnostics/watches/step_watch/poll.h      the poll and the busy notice, the thread, its stop, status */

#include "diagnostics/watches/step_watch/types.h"
#include "diagnostics/watches/step_watch/marks.h"

/* ---- Shared by the parts ---- */

/* The two watched threads: 0 main, 1 the UI thread (X4's MoveWorker). */
static swatch_thread swatch_threads[2];
/* Arming (the probe's Lua thread). */
static unsigned swatch_threshold_ms;
static int swatch_armed;
static const char *swatch_stage = "off";
static HANDLE swatch_handle, swatch_stop_event;
/* The status's counts: the watch thread writes (interlocked), the UI thread reads. */
static volatile LONG64 swatch_hangs, swatch_logged, swatch_lines, swatch_longest_ms, swatch_samples,
        swatch_failed, swatch_faults, swatch_polls;
/* The watch thread's own state. */
static int swatch_was_active, swatch_have_base, swatch_open;
static int64_t swatch_open_since;
static uint64_t swatch_open_tick, swatch_open_ms;
static unsigned swatch_open_samples, swatch_open_next;
static swatch_figures swatch_base;
static char swatch_line[4096];
/* The last look at every thread (the stretch's base, then each sample) and this one: the watch thread. */
static swatch_ttable swatch_tlast, swatch_tnow;
static int swatch_tlast_set;
static int64_t swatch_tbase_since; /* the stretch whose base swatch_tlast is */
/* X4's asset loader threads and its file thread (found at each gate start). */
static DWORD swatch_loader_ids[SWATCH_LOADERS];
static unsigned swatch_loader_count;
static volatile LONG64 swatch_thread_lines, swatch_thread_takes;
/* The shape order's view of the asset loader (determinism/physics/shape_order.h, included later). */
static void sorder_hang_base(void);
static int sorder_hang_text(char *out, size_t capacity);
/* The relay's busy notice (session/leave.h, included later). */
static int leave_busy_tell(uint64_t tick, uint64_t ms);
static int64_t swatch_busy_at; /* the performance counter of the last busy notice */
static volatile LONG64 swatch_busy_sent;
/* The watch's thread (poll.h), started by the arming (windows.h). */
static DWORD WINAPI swatch_main(LPVOID unused);
#include "diagnostics/watches/step_watch/windows.h"
#include "diagnostics/watches/step_watch/stacks.h"
#include "diagnostics/watches/step_watch/figures.h"
#include "diagnostics/watches/step_watch/threads.h"
#include "diagnostics/watches/step_watch/relay_wait.h"
#include "diagnostics/watches/step_watch/lines.h"
#include "diagnostics/watches/step_watch/poll.h"
#else
#include "diagnostics/watches/step_watch/rust.h"
#endif
