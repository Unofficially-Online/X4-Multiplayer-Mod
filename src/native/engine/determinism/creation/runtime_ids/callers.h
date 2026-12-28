/* Runtime IDs, part: the caller table (RUNTIME_IDS_CALLER). */

/* ---- Caller table (RUNTIME_IDS_CALLER) ---- */

/* A caller row's key: (phase, thread class, route, X4 return addresses[, cue]); its low 32 bits are the
 * key= of RUNTIME_IDS_CALLER and of RUNTIME_IDS_ROW. */
static uint64_t rid_caller_hash(const uint32_t *frames, unsigned phase, unsigned thread, unsigned route,
                                const char *cue) {
    uint64_t hash = lockstep_mix(((uint64_t)phase << 16) | ((uint64_t)route << 8) | thread);
    for (unsigned i = 0; i < RID_FRAMES; i++) {
        hash = lockstep_mix(hash ^ frames[i]);
    }
    for (unsigned i = 0; cue && cue[i] && i < RID_CUE; i++) {
        hash = lockstep_mix(hash ^ (uint64_t)(unsigned char)cue[i] ^ ((uint64_t)(i + 1) << 40));
    }
    return hash;
}
static void rid_caller_store(rid_caller_t *c, uint64_t hash, const uint32_t *frames, unsigned phase,
                             unsigned thread, unsigned route, const char *cue) {
    c->hash = hash;
    c->phase = (unsigned char)phase;
    c->thread = (unsigned char)thread;
    c->route = (unsigned char)route;
    memcpy(c->frames, frames, sizeof(c->frames));
    c->count = 1;
    c->cue[0] = 0;
    if (cue) {
        strncpy(c->cue, cue, RID_CUE - 1);
        c->cue[RID_CUE - 1] = 0;
    }
}
/* One table entry per (phase, thread class, route, X4 return addresses[, cue]); returns the caller hash. */
static uint64_t rid_caller_add_cue_hash(const uint32_t *frames, unsigned phase, unsigned thread,
                                        unsigned route, const char *cue) {
    const uint64_t hash = rid_caller_hash(frames, phase, thread, route, cue);
    AcquireSRWLockExclusive(&rid_callers_lock);
    unsigned at = (unsigned)hash & (RID_CALLERS - 1u);
    for (unsigned probe = 0; probe < RID_CALLERS; probe++, at = (at + 1u) & (RID_CALLERS - 1u)) {
        rid_caller_t *c = &rid_callers[at];
        if (!c->count) {
            if (rid_caller_count >= RID_CALLERS / 2u) {
                break;
            }
            rid_caller_store(c, hash, frames, phase, thread, route, cue);
            ++rid_caller_count;
            ReleaseSRWLockExclusive(&rid_callers_lock);
            return hash;
        }
        if (c->hash == hash) {
            ++c->count;
            ReleaseSRWLockExclusive(&rid_callers_lock);
            return hash;
        }
    }
    rid_caller_t *late = &rid_callers_late[(unsigned)(hash >> 32) & (RID_CALLERS_LATE - 1u)];
    if (late->count && late->hash == hash) {
        ++late->count;
    } else if (!late->count || late->route != RID_ROUTE_SHARED || route == RID_ROUTE_SHARED) {
        /* Only a shared stack can displace another shared stack. */
        if (late->count) {
            ++rid_caller_late_replaced;
        } else {
            ++rid_caller_late_count;
        }
        rid_caller_store(late, hash, frames, phase, thread, route, cue);
    }
    ReleaseSRWLockExclusive(&rid_callers_lock);
    InterlockedIncrement64(&rid_caller_overflow);
    return hash;
}
static void rid_caller_add_cue(const uint32_t *frames, unsigned phase, unsigned thread, unsigned route,
                               const char *cue) {
    (void)rid_caller_add_cue_hash(frames, phase, thread, route, cue);
}
__attribute__((unused)) static void rid_caller_add(const uint32_t *frames, unsigned phase, unsigned thread,
                                                   unsigned route) {
    rid_caller_add_cue(frames, phase, thread, route, NULL);
}
/* The name of a static MD cue (an std::string at +0xc8), read without trusting it: letters, digits, _ . $
 * only; a name of RID_CUE bytes or more keeps its first RID_CUE-1 (a prefix still tells the cue; never lost
 * as unnamed). */
static void rid_name_at(const unsigned char *string, char *out, size_t capacity) {
    unsigned char text[24];
    uint64_t size = 0, cap = 0;
    const unsigned char *at = NULL;
    out[0] = 0;
    if (!string || capacity < 2 || !read_local(string, text, 16) || !read_local(string + 0x10, &size, 8) ||
        !read_local(string + 0x18, &cap, 8) || !size || size >= RID_CUE_SANE || size > cap) {
        return;
    }
    if (size >= capacity) {
        size = capacity - 1u;
    }
    if (cap > 15) {
        if (!read_local(string, &at, 8) || !at || !read_local(at, out, (size_t)size)) {
            out[0] = 0;
            return;
        }
    } else {
        memcpy(out, text, (size_t)size);
    }
    out[size] = 0;
    for (uint64_t i = 0; i < size; i++) {
        char c = out[i];
        if (!((c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z') || (c >= '0' && c <= '9') || c == '_' ||
              c == '.' || c == '$')) {
            out[0] = 0;
            return;
        }
    }
}
static void rid_cue_of_static(const unsigned char *cue, char out[RID_CUE]) {
    rid_name_at(cue ? cue + RID_CUE_NAME : NULL, out, RID_CUE);
}
/* An AI script's name as "ai.<name>" (the same rules; the prefix tells it from an MD cue's). */
__attribute__((unused)) static void rid_ai_of_script(const unsigned char *script, char out[RID_CUE]) {
    out[0] = 0;
    if (!script) {
        return;
    }
    rid_name_at(script + RID_AI_NAME, out + 3, RID_CUE - 3u);
    if (out[3]) {
        memcpy(out, "ai.", 3);
    } else {
        out[0] = 0;
    }
}
#ifndef RID_OWN_PLATFORM
/* Pins of the cue path: Cue_CreateInstance keeps the static cue in rdi up to the constructor's call. */
static int rid_cue_pins_checked;
static int rid_cue_pins(void) {
    if (!rid_cue_pins_checked) {
        rid_cue_pins_checked = hash_ok(X4P(0x1111a40), 0x6a,
                                       "f7f334b8b83a479853ba30780c92e3534051bed88d1711fa66d3786f59e90bc6") &&
                                               X4P(0xcaab13)[0] == 0xe8
                                       ? 1
                                       : -1;
    }
    return rid_cue_pins_checked == 1;
}
/* ...and of the AI path: AIScriptContext's constructor keeps the AI script (its second argument) in rsi up to
 * the call. */
static int rid_ai_pins_checked;
static int rid_ai_pins(void) {
    if (!rid_ai_pins_checked) {
        rid_ai_pins_checked = hash_ok(X4P(X4_RVA_AI_SCRIPT_CONTEXT_CONSTRUCT), 0x6a,
                                      "d5af58d3afae5dab7a78dd9a9b978b83fb8ee8816ecc793d0c531bcfc59440c4") &&
                                              X4P(0xcaab13)[0] == 0xe8
                                      ? 1
                                      : -1;
    }
    return rid_ai_pins_checked == 1;
}
/* Cue_CreateInstance's frame: its rdi. */
static void rid_cue_name(char out[RID_CUE]) {
    CONTEXT c;
    out[0] = 0;
    if (rid_cue_pins() && rid_frame_at((DWORD64)(uintptr_t)(X4P(RID_CUE_CREATE)), &c)) {
        rid_cue_of_static((const unsigned char *)(uintptr_t)c.Rdi, out);
    }
}
/* AIScriptContext's constructor's frame: its rsi. */
static void rid_ai_name(char out[RID_CUE]) {
    CONTEXT c;
    out[0] = 0;
    if (rid_ai_pins() && rid_frame_at((DWORD64)(uintptr_t)(X4P(RID_AI_CREATE)), &c)) {
        rid_ai_of_script((const unsigned char *)(uintptr_t)c.Rsi, out);
    }
}
#endif
#ifndef RID_OWN_PLATFORM
/* The X4 return addresses of an allocation, innermost first (AssignNewID's caller is its return address);
 * before sealing, walk the stack for effects, junctions, potential display instances, action containers and
 * attention parts. */
static unsigned rid_frames_of(void *caller, uint32_t *frames) {
    const uintptr_t low = (uintptr_t)image, high = low + x4_rva(0x6fa9000u); /* the build's own end */
    unsigned n = 0;
    const int in_image = (uintptr_t)caller >= low && (uintptr_t)caller < high;
    const uint32_t rva = in_image ? (uint32_t)X4R(caller) : 0;
    if (rid_sealed || rid_load_effect_depth ||
        (in_image && (rva == RID_LOAD_STACK_RVA || rva == RID_JUNCTION_RVA || rva == RID_ACTION_ID_RVA ||
                      rva == RID_ATTENTION_PART_RVA))) {
        void *stack[RID_STACK];
        const USHORT got = unwind_capture(0, RID_STACK, stack, NULL);
        for (USHORT i = 0; i < got; i++) {
            if ((uintptr_t)stack[i] >= low && (uintptr_t)stack[i] < high) {
                frames[n++] = (uint32_t)(X4R(stack[i])); /* 9.00 RVAs */
            }
        }
        if (!n && !rid_sealed && !rid_load_effect_depth) {
            frames[n++] = (uint32_t)X4R(caller);
        }
    } else if (in_image) {
        frames[n++] = (uint32_t)(X4R(caller));
    }
    return n;
}
#endif
