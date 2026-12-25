/* Pilot stock, part: the focus rule and the local keys (they move to Rust). */

/* ---- The focus rule ---- */

#include "core/front_window.h"

/* Two X4 on one PC: a pad reaches both, the cursor is one. A control that engages is recorded only when it is
 * this X4's (a release always, so nothing stays held); scripted input does not come through here. What X4 hands
 * over counts as in X4 alone, unless another X4 is in front (pstk_takes). The cursor is not handed over, it is
 * read behind another window too, so it asks for the focus itself (pstk_focused).
 * Tests: 1 focused, -1 not, 0 the real window. */
static int pstk_focus_forced;
/* What counted although Windows does not name our window: keys, ranges (sticks). */
static volatile LONG64 pstk_front_other, pstk_front_ranges;
static int pstk_focused(void) {
    if (pstk_focus_forced) {
        return pstk_focus_forced > 0;
    }
    return front_window() == FRONT_OURS;
}
/* A control of this kind that engages, just handed over by X4, counts. */
static int pstk_takes(unsigned kind) {
    if (pstk_focus_forced) {
        return pstk_focus_forced > 0;
    }
    const enum front_owner owner = front_window();
    if (owner != FRONT_OURS && owner != FRONT_OTHER_X4) {
        InterlockedIncrement64(kind == PSTK_RANGE ? &pstk_front_ranges : &pstk_front_other);
    }
    return owner != FRONT_OTHER_X4;
}
/* X4's primary and secondary fire states and ranges. */
static int pstk_is_fire(unsigned kind, int id) {
    if (kind == PSTK_STATE) {
        return id == 0x18 || id == 0x19 || id == 0x30 || id == 0x31;
    }
    return kind == PSTK_RANGE && id >= 0x11 && id <= 0x14;
}
/* Whether a value engages its control (an action, a state on, a range off zero); a release always runs. */
static int pstk_engages(unsigned kind, uint32_t value) {
    if (kind == PSTK_ACTION) {
        return 1;
    }
    if (kind == PSTK_RANGE) {
        float f;
        memcpy(&f, &value, 4);
        return f != 0.0f;
    }
    return value != 0;
}

/* ---- Local keys ---- */

/* What this client's own input ran locally (presentation ids: camera, menus, map, targets), for the status:
 * local_keys= the last PSTK_LOCAL_KEYS action and state ids as tick:a|s:id ('*' scripted), local_ranges= the
 * range count, local_pressed= the scripted ones. */
static pstk_local_key pstk_local_keys[PSTK_LOCAL_KEYS];
static uint64_t pstk_local_key_count;
static volatile LONG64 pstk_local_ranges, pstk_local_pressed;
static void pstk_local_note(unsigned kind, int id, int scripted) {
    if (kind == PSTK_RANGE) {
        InterlockedIncrement64(&pstk_local_ranges);
        return;
    }
    pstk_local_key *k = &pstk_local_keys[pstk_local_key_count++ % PSTK_LOCAL_KEYS];
    k->tick = stats.issued;
    k->id = (uint16_t)id;
    k->kind = (unsigned char)kind;
    k->scripted = (unsigned char)(scripted != 0);
}
/* The local keys oldest first, "-" without any; stops before an entry that does not fit. */
static void pstk_local_keys_text(char *out, size_t capacity) {
    size_t k = 0;
    const uint64_t first =
            pstk_local_key_count > PSTK_LOCAL_KEYS ? pstk_local_key_count - PSTK_LOCAL_KEYS : 0;
    if (capacity < 2) {
        if (capacity) {
            out[0] = 0;
        }
        return;
    }
    out[0] = '-';
    out[1] = 0;
    for (uint64_t i = first; i < pstk_local_key_count; i++) {
        const pstk_local_key *e = &pstk_local_keys[i % PSTK_LOCAL_KEYS];
        char item[48];
        int n = snprintf(item, sizeof(item), "%s%llu:%c:%x%s", k ? "," : "", (unsigned long long)e->tick,
                         e->kind == PSTK_ACTION ? 'a' : 's', e->id, e->scripted ? "*" : "");
        if (n <= 0 || k + (size_t)n + 1 > capacity) {
            break;
        }
        memcpy(out + k, item, (size_t)n + 1);
        k += (size_t)n;
    }
}
