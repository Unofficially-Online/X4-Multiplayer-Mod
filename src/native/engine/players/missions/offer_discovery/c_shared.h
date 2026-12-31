/* Offer discovery, part: its state and the tests' stand-ins (C in both builds: the tests read and write them
 * by name; the Rust part reaches them through its imports), in the C build's order of definition, and
 * view_points' compare-and-swap it restores with. */

/* The hook: written at install and restore; the pass writes ofd_why "lost". */
static unsigned char *ofd_page;
static unsigned char ofd_patched[5];
static unsigned char ofd_map_patched[OFD_MAP_PATCH];
static int ofd_installed;
static const char *ofd_why = "off";
/* The pass: frame thread. */
static int ofd_depth; /* > 0: the pass runs X4's own routine (on ofd_thread) */
static DWORD ofd_thread;
/* Counters of the status row: interlocked, any thread. */
static volatile LONG64 ofd_asked, ofd_own, ofd_passes, ofd_listed_count, ofd_refused;
/* Tests' stand-ins: in place of the trampoline and X4's two predicates. */
static ofd_fn ofd_original_test, ofd_ancestor_test, ofd_seen_test;
static ofd_add_fn ofd_add_test;
/* In place of perf/sector_owner/come_near: who tells of a new offer (0 every PC, 1 this one, 2 another; -1: ask
 * it), and who hears of those this PC tells of. */
static int ofd_teller_test = -1;
static void (*ofd_tell_test)(unsigned k, const uint64_t *ids, unsigned n);
static int ofd_frame_test = -1; /* >= 0: pslot_frame_thread()'s answer */
static int (*ofd_scope_test)(unsigned k, int enter); /* in place of pslot_enter / pslot_leave */
/* Whose offer this is, answered by a test in place of mission_owners' rule. */
static unsigned (*ofd_owner_test)(uint64_t id);
static int view_cas_bytes(unsigned rva, const unsigned char *expected, const unsigned char *value,
                          unsigned n); /* determinism/attention/view_points/view_points.h */
