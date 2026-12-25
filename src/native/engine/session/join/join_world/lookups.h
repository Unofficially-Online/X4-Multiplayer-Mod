#ifndef X4MP_RUST_JOIN_WORLD
/* Join world part: the NPC, bay, listener and region constants and the listener key the captures share.
 * Included by session/join/join_world.h only. */

/* ---- NPCs, listeners, regions ---- */

/* An NPC's vtable and its animation slot (NPCA). */
#define JOIN_NPC_VT 0x2b38a48u
#define JOIN_NPC_SLOT 0x5a0u
/* A docking bay's vtable (BAYF). */
#define JOIN_BAYS_VT 0x2ad9ca0u
/* The listener keys of LSTN and SRCS: an event source keeps a vector of {type, vector of listeners} entries
 * sorted by type, which DeliverEvent walks in order; a listener is kind.owner.script (1 AIScriptContext,
 * 2 AICallStackContext, 3 a component, 4 a story script's cue by its runtime ID, 0 vtable RVA). */
#define JOIN_LSTN_AI_VT 0x2c6a270u /* AI::AIScriptContext */
#define JOIN_LSTN_STACK_VT 0x2c690b8u /* AI::AICallStackContext */
#define JOIN_LSTN_CUE_VT 0x2c75170u /* MD::Cue */
#define JOIN_LSTN_CUE 4u
/* the C twin's only */
static join_engine join_lstn_engine(void); /* session/join/join.h: join_engine_get */
/* in Rust: session/join/join_world/listener_key.rs */
static unsigned join_lstn_key(const join_engine *e, unsigned char *l, uint64_t *owner, uint64_t *script) {
    uintptr_t vt = 0;
    uint64_t runtime = 0;
    *owner = *script = 0;
    if (!l || !join_read(l, &vt, 8)) {
        return 0;
    }
    unsigned char *ctx = NULL;
    unsigned kind = 0;
    if (vt == (uintptr_t)X4P(JOIN_LSTN_AI_VT)) {
        ctx = l;
        kind = 1;
    } else if (vt == (uintptr_t)X4P(JOIN_LSTN_STACK_VT)) {
        if (!join_read(l + 0xc8, &ctx, 8)) {
            ctx = NULL;
        }
        kind = 2;
    }
    if (kind) {
        join_ctx_rec k;
        unsigned f = 0;
        if (ctx && join_ctx_key(e, (uintptr_t)ctx, &k, &f)) {
            *owner = k.owner;
            *script = k.script;
        }
        return kind;
    }
    if (vt == (uintptr_t)X4P(JOIN_LSTN_CUE_VT)) { /* the joiner's cues have the session's IDs (CUEI) */
        if (!join_read(l + 8, owner, 8)) {
            *owner = 0;
        }
        return JOIN_LSTN_CUE;
    }
    if (join_read(l + 8, &runtime, 8) && runtime && join_object(runtime) == l) {
        unsigned klass;
        *owner = join_key(runtime, &klass);
        return 3;
    }
    *owner = vt >= (uintptr_t)image && X4R(vt) < JOIN_FLIGHT_IMAGE ? (uint64_t)(X4R(vt)) : 0u;
    return 0;
}
/* A region's vtable (FOBJ). */
#define JOIN_RGN_VTABLE 0x2b2ad60u
#endif
