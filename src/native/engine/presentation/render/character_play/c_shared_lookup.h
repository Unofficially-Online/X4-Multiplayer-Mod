/* Character play, part: the instance lookup (slot 15), the keep-alive between steps and the
 * settings. */

/* ---- The instance lookup (slot 15) ---- */

/* 'sync' only. A body's first animation waits for the lookup's instance, and X4's lookup answers none until
 * its loader has finished the character. When it answers none in an admitted frame on the simulation thread
 * and the key's asset is absent, the asset is loaded synchronously and the lookup asked again. A key that did
 * not load is not tried again in the same tick. */
static int cplay_lookup_installed;
static volatile LONG64 cplay_lookup_absent, cplay_lookup_loaded;
/* Answers of none whose file X4's own loader finished before we looked: asked again. Each client's own count. */
static uint64_t cplay_lookup_late;
/* Client-local lookups pass: what the render asks for is this client's presentation, so the lookup answers
 * none until X4's own load is in. native_gate_character_view_loads = true restores the loads, an A/B switch.
 * */
static int cplay_view_pass = 1;
static uint64_t cplay_view_passed;
static unsigned (*cplay_view_scope_override)(void); /* tests only */
static uint64_t cplay_lookup_missed_key, cplay_lookup_missed_tick = UINT64_MAX;
