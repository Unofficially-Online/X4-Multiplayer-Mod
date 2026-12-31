/* X4MP_V3_PROBE's parts that are C (the switch: rust/engine/perf/v3_probe; the parts: rust/x4/src/v3_probe.rs). */
#ifndef X4MP_CORE_V3_PROBE_H
#define X4MP_CORE_V3_PROBE_H
/* A hit's counter written by a guarded store, not by a system call. */
#define V3_PROBE_HITS 1u
/* The motion digest reads a docking bay's key and platform at the first ship it finds in it. */
#define V3_PROBE_BAYS 8u
/* The motion digest's spaces are walked by two lanes and the frame thread at once. */
#define V3_PROBE_PIECES 16u
/* The bulk lane's datagrams leave from a thread beside the step. */
#define V3_PROBE_SENDS 32u
#ifdef X4_RUST_BRIDGE
/* 2 the part runs the new way, 1 both ways, 0 the old one. */
int x4_v3_probe(uint32_t part);
/* same: 1 or 0 both ways compared, -1 the new way alone. */
void x4_v3_probe_count(uint32_t part, int same);
#else
#define x4_v3_probe(part) 0
#define x4_v3_probe_count(part, same) ((void)(same))
#endif
#endif
