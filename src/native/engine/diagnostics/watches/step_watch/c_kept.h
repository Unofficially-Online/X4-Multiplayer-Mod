/* Step watch, kept C part: what stays C while the core has no GetProcAddress, no other thread's context
 * (OpenThread, GetThreadContext, a stack walk from it), no process figures (memory, I/O and CPU times, the
 * wall clock) and no NtQuery calls (CORE-REQUESTS.md "diagnostics/watches/step_watch"). With the module in
 * Rust the generated rust.h includes this file: the parts below, in the C body's include order, see the Rust
 * state under its C names (swatch_threads, the counts, the looks, the loaders) and start the Rust thread
 * swatch_main by its C name. */

#include "diagnostics/watches/step_watch/windows.h"
#include "diagnostics/watches/step_watch/stacks.h"
#include "diagnostics/watches/step_watch/figures.h"
#include "diagnostics/watches/step_watch/threads.h"
#include "diagnostics/watches/step_watch/relay_wait.h"
