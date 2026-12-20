#include "diagnostics/mem_count/session.h"
/* World identity, part: X4's import function, the table's and the caches' sizes and records, the key classes
 * (determinism/creation/world_identity.h). Both builds include it: the C module and the Rust shell. */

/* ---- X4's import function and the saved table ---- */

#define WORLD_IDENTITY_ENTRY 0x79f720u
/* at most half full: 2.1 million saved objects; a large save imports about half a million */
#define WORLD_IDENTITY_CAPACITY 4194304u
#define WORLD_IDENTITY_PROBES 256u
typedef unsigned char (*world_identity_fn)(void *, void *);
typedef struct {
    uint64_t runtime, saved;
} world_identity_entry;

/* ---- Per-thread caches ---- */

#define WORLD_ID_CACHE_SLABS 32u
/* power of two (1 MB a slab: about one ID in eight of a 10,000-agent pass shares a line) */
#define WORLD_ID_CACHE_ENTRIES 65536u
typedef struct {
    uint64_t runtime, saved;
} world_id_cache_entry;
typedef struct {
    world_id_cache_entry *entries;
    LONG64 epoch, count;
    const void *table;
    uint64_t hits, misses;
} world_id_cache_slab;

/* ---- Portable keys ---- */

/* The key's class, the first part of every ordering consumer's order: SAVED by saved ID, then CREATED by
 * created ID (determinism/creation/world_created.h), then NONE by the consumer's own local fallback. An
 * object is NONE during its creation frame on every client and CREATED from the next gate boundary on. */
enum {
    WORLD_KEY_SAVED = 0,
    WORLD_KEY_CREATED = 1,
    WORLD_KEY_NONE = 2
};
