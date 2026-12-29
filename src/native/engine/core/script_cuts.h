/* X4MP_SCRIPT_CUTS in C (the switch: rust/engine/perf/script_cuts; the parts: rust/x4/src/script_cuts.rs). */
#ifndef X4MP_CORE_SCRIPT_CUTS_H
#define X4MP_CORE_SCRIPT_CUTS_H
/* Without a test's actor a script is handed to X4 at once. */
#define SCRIPT_CUT_RUN 1u
/* Whose script it is, found in one walk up the parents (its module is Rust). */
#define SCRIPT_CUT_OWNERS 2u
/* No look at a test's guns when none is there. */
#define SCRIPT_CUT_GUNS 32u
#ifdef X4_RUST_BRIDGE
/* 1 the part runs the new way (counted), 0 the way before. */
int x4_script_cut(uint32_t part);
/* A test: these parts asked both ways from here on (0 none); the answers compared so far, those not alike. */
void x4_test_script_cuts(uint32_t compared, uint64_t (*so_far)[2]);
#else
#define x4_script_cut(part) 0
#endif
#endif
