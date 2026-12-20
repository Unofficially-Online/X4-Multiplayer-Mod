/* Pilot present, part: the census probe (a test switch, off unless set): which code reads or writes the bytes the
 * scope swaps while client k's render call (VBI slot 10) runs in the scope on the frame thread. Step one of the
 * picture window for clients 2+: the window may draw on a helper only from a twin of exactly these bytes.
 * Switch: environment X4MP_PRES_CENSUS = 1 | 2 | 3 (the field set below) or 4 (the three in turn, PCEN_TURN calls
 * each), read at the first scoped render call.
 * The frame thread's four debug registers watch the set's four 8-byte fields (read or write) from just before
 * X4's render call to just after it; they are loaded and cleared by a raised code, as join_watch/refwatch.h does.
 * A hit is a trap: the instruction after the access is kept by module (x = X4's image, g = the gate) and offset,
 * with the field, and counted. At most PCEN_CALL_CAP hits a call (then the registers go off until the next).
 * Row: pres_status's tail (after every other key, never failing the row): census=set/calls/hits/capped/other/
 * strays/dropped/unarmed and census_sites= the sites by count, module offset:set.field:count, as many as fit. */

#ifndef X4MP_RUST_PILOT_PRESENT
#define PCEN_SET 0xE0504345u /* the raised code that loads or clears the registers on this thread */
#define PCEN_CALL_CAP 4096u
#define PCEN_SITES 512u
#define PCEN_SHOWN 48u
#define PCEN_TURN 1800u /* mode 4: render calls a set (about 30 s at 60 frames a second) */
typedef struct {
    uint64_t key; /* offset << 8 | module << 4 | (set - 1) << 2 | field; 0 empty */
    uint32_t count;
} pcen_site;
static int pcen_mode = -1; /* -1 not read, 0 off, 1..3 the field set, 4 the three in turn */
static unsigned pcen_set; /* the armed call's set, 1..3 */
static volatile LONG pcen_on;
static DWORD pcen_thread;
static uintptr_t pcen_addr[4];
static uintptr_t pcen_image[2][2]; /* [x4, gate][base, end] */
static void *pcen_veh_handle;
static uint32_t pcen_call_hits;
static pcen_site pcen_sites[PCEN_SITES];
static volatile LONG64 pcen_calls, pcen_hits, pcen_capped, pcen_other, pcen_strays, pcen_dropped,
        pcen_unarmed;

static DWORD64 pcen_dr7(void) {
    DWORD64 dr7 = 0;
    for (unsigned i = 0; i < 4u; i++) {
        if (pcen_addr[i]) { /* local enable; RW 11 read or write; LEN 10 8 bytes */
            dr7 |= (1ull << (2u * i)) | (3ull << (16u + 4u * i)) | (2ull << (18u + 4u * i));
        }
    }
    return dr7;
}
static void pcen_count(uintptr_t rip, unsigned field) {
    unsigned module = 0;
    uintptr_t offset = 0;
    for (unsigned m = 0; m < 2u; m++) {
        if (rip >= pcen_image[m][0] && rip < pcen_image[m][1]) {
            module = m + 1u;
            offset = rip - pcen_image[m][0];
            break;
        }
    }
    if (!module) {
        InterlockedIncrement64(&pcen_other);
        return;
    }
    const uint64_t key =
            (uint64_t)offset << 8 | (uint64_t)module << 4 | (uint64_t)(pcen_set - 1u) << 2 | field;
    for (unsigned probe = 0, at = (unsigned)((key * 0x9E3779B97F4A7C15ull) >> 55) % PCEN_SITES;
         probe < PCEN_SITES; probe++, at = (at + 1u) % PCEN_SITES) {
        if (pcen_sites[at].key == key) {
            pcen_sites[at].count++;
            return;
        }
        if (!pcen_sites[at].key) {
            pcen_sites[at].key = key;
            pcen_sites[at].count = 1;
            return;
        }
    }
    InterlockedIncrement64(&pcen_dropped);
}
static LONG CALLBACK pcen_veh(EXCEPTION_POINTERS *e) {
    CONTEXT *c = e->ContextRecord;
    const DWORD code = e->ExceptionRecord->ExceptionCode;
    if (GetCurrentThreadId() != pcen_thread) {
        return EXCEPTION_CONTINUE_SEARCH;
    }
    if (code == PCEN_SET) {
        const int on = pcen_on != 0;
        c->ContextFlags |= CONTEXT_DEBUG_REGISTERS; /* else the raised exception's continue drops them */
        c->Dr0 = on ? pcen_addr[0] : 0;
        c->Dr1 = on ? pcen_addr[1] : 0;
        c->Dr2 = on ? pcen_addr[2] : 0;
        c->Dr3 = on ? pcen_addr[3] : 0;
        c->Dr6 = 0;
        c->Dr7 = on ? pcen_dr7() : 0;
        return EXCEPTION_CONTINUE_EXECUTION;
    }
    if (code != EXCEPTION_SINGLE_STEP || !pcen_on) {
        return EXCEPTION_CONTINUE_SEARCH;
    }
    const DWORD64 hit = c->Dr6 & 0xfu;
    unsigned mine = 0;
    for (unsigned i = 0; i < 4u; i++) {
        if ((hit >> i) & 1u && pcen_addr[i]) {
            mine = 1;
            InterlockedIncrement64(&pcen_hits);
            pcen_count((uintptr_t)c->Rip, i);
        }
    }
    if (!mine) {
        if (c->Dr7 == pcen_dr7() && c->Dr7) {
            InterlockedIncrement64(&pcen_strays);
            c->Dr6 = 0;
            return EXCEPTION_CONTINUE_EXECUTION;
        }
        return EXCEPTION_CONTINUE_SEARCH;
    }
    c->Dr6 = 0;
    if (++pcen_call_hits >= PCEN_CALL_CAP) { /* this call's remaining accesses go uncounted */
        InterlockedIncrement64(&pcen_capped);
        c->ContextFlags |= CONTEXT_DEBUG_REGISTERS;
        c->Dr7 = 0;
    }
    return EXCEPTION_CONTINUE_EXECUTION;
}
static void pcen_module(unsigned m, HMODULE h) {
    const unsigned char *base = (const unsigned char *)h;
    if (!base) {
        return;
    }
    const IMAGE_DOS_HEADER *dos = (const IMAGE_DOS_HEADER *)base;
    const IMAGE_NT_HEADERS *nt = (const IMAGE_NT_HEADERS *)(base + dos->e_lfanew);
    pcen_image[m][0] = (uintptr_t)base;
    pcen_image[m][1] = (uintptr_t)base + nt->OptionalHeader.SizeOfImage;
}
/* The field set's addresses: X4's player object (slot 1's) and the image's swapped regions. */
static int pcen_fields(void) {
    static const struct {
        unsigned char image;
        uint32_t offset;
    } sets[3][4] = {
            {{0, PRES_PARENT}, {0, PRES_VECTOR}, {0, PRES_POSITION}, {1, 0x6b661e8u}},
            {{0, PRES_TARGET}, {0, 0x6aa8u}, {1, 0x2f4b750u}, {1, 0x31be630u}},
            {{1, 0x38f0728u}, {1, 0x2f4b7d0u}, {1, 0x2f4b828u}, {0, 0x6c00u}},
    };
    unsigned char *p1 = pslot_p1;
    if (!p1 || !pnat_base) {
        return 0;
    }
    for (unsigned i = 0; i < 4u; i++) {
        const uintptr_t a = sets[pcen_set - 1u][i].image
                                    ? (uintptr_t)X4B(pnat_base, sets[pcen_set - 1u][i].offset)
                                    : (uintptr_t)(p1 + sets[pcen_set - 1u][i].offset);
        pcen_addr[i] = a & ~(uintptr_t)7u; /* an 8-byte watch starts 8-aligned */
    }
    return 1;
}
/* Just before X4's render call, in the scope, on the frame thread. */
static void pcen_arm(void) {
    if (pcen_mode < 0) {
        char value[8];
        pcen_mode = GetEnvironmentVariableA("X4MP_PRES_CENSUS", value, sizeof(value)) == 1 &&
                                    value[0] >= '1' && value[0] <= '4'
                            ? value[0] - '0'
                            : 0;
        if (pcen_mode) {
            HMODULE gate = NULL;
            pcen_module(0, GetModuleHandleW(NULL));
            if (GetModuleHandleExW(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS |
                                           GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
                                   (LPCWSTR)(const void *)&pcen_mode, &gate)) {
                pcen_module(1, gate);
            }
            pcen_veh_handle = AddVectoredExceptionHandler(1, pcen_veh);
        }
    }
    if (pcen_mode) {
        pcen_set = pcen_mode < 4 ? (unsigned)pcen_mode : 1u + (unsigned)(pcen_calls / PCEN_TURN) % 3u;
    }
    if (!pcen_mode || !pcen_veh_handle || !pcen_fields()) {
        if (pcen_mode) {
            InterlockedIncrement64(&pcen_unarmed);
        }
        return;
    }
    pcen_thread = GetCurrentThreadId();
    pcen_call_hits = 0;
    InterlockedIncrement64(&pcen_calls);
    InterlockedExchange(&pcen_on, 1);
    RaiseException(PCEN_SET, 0, 0, NULL);
}
/* Just after X4's render call (or its fault): the registers cleared. */
static void pcen_disarm(void) {
    if (!pcen_on || GetCurrentThreadId() != pcen_thread) {
        return;
    }
    InterlockedExchange(&pcen_on, 0);
    RaiseException(PCEN_SET, 0, 0, NULL);
}
/* pres_status's tail: off = nothing; else the counters and the sites by count, cut at a whole site. Never fails. */
static int pcen_text(char *out, size_t capacity) {
    if (pcen_mode <= 0 || capacity < 2u) {
        return 0;
    }
    int n = snprintf(out, capacity, " census=%d/%lld/%lld/%lld/%lld/%lld/%lld/%lld census_sites=", pcen_mode,
                     (long long)pcen_calls, (long long)pcen_hits, (long long)pcen_capped,
                     (long long)pcen_other, (long long)pcen_strays, (long long)pcen_dropped,
                     (long long)pcen_unarmed);
    if (n <= 0 || (size_t)n >= capacity) {
        out[0] = 0;
        return 0;
    }
    unsigned char shown[PCEN_SITES] = {0};
    for (unsigned k = 0; k < PCEN_SHOWN; k++) {
        unsigned best = PCEN_SITES;
        for (unsigned i = 0; i < PCEN_SITES; i++) {
            if (pcen_sites[i].key && !shown[i] &&
                (best == PCEN_SITES || pcen_sites[i].count > pcen_sites[best].count)) {
                best = i;
            }
        }
        if (best == PCEN_SITES) {
            break;
        }
        shown[best] = 1;
        const uint64_t key = pcen_sites[best].key;
        const int more =
                snprintf(out + n, capacity - (size_t)n, "%s%c%llx:%u.%u:%u", k ? "," : "",
                         (key >> 4 & 0xfu) == 1u ? 'x' : 'g', (unsigned long long)(key >> 8),
                         (unsigned)(key >> 2 & 3u) + 1u, (unsigned)(key & 3u), pcen_sites[best].count);
        if (more <= 0 || (size_t)(n + more) >= capacity) {
            out[n] = 0;
            break;
        }
        n += more;
    }
    return n;
}
#else
#define pcen_arm() ((void)0)
#define pcen_disarm() ((void)0)
#endif
