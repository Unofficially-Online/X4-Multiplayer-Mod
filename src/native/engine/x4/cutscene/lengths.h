/* The cutscene manager's length cache. Validate the cleanup boundaries, the map and the current
 * word before skipping the cache clear. Only the code addresses use the per-build translation. */
#define CKEEP_SITE 0x10f0ca7u
#define CKEEP_BEFORE 0x10f0c9eu
#define CKEEP_AFTER 0x10f0d95u
#define CKEEP_TARGET 0x10f0d9au
#define CKEEP_ROOT_LOAD 0x10f0cc7u
#define CKEEP_ROOT 0x31bf248u
#define CKEEP_ORIGINAL 0x4489482024448d48ULL
#define CKEEP_PATCHED 0x448948000000eee9ULL
static const unsigned char ckeep_before[5] = {0x48, 0x8d, 0x4f, 0x60, 0xe8};
static const unsigned char ckeep_after[12] = {0x48, 0x85, 0xdb, 0x75, 0xd6, 0x48, 0x8b, 0x8f,
                                               0xd8, 0x00, 0x00, 0x00};

static int ckeep_pins(unsigned char *base) {
    int32_t rel = 0;
    uint64_t word = 0;
    if (memcmp(X4B(base, CKEEP_BEFORE), ckeep_before, sizeof(ckeep_before))) {
        return 0;
    }
    memcpy(&rel, X4B(base, CKEEP_BEFORE) + 5, 4);
    if (X4REL(CKEEP_BEFORE + 9u, rel) != 0x110a3d0u) {
        return 0;
    }
    if (memcmp(X4B(base, CKEEP_AFTER), ckeep_after, sizeof(ckeep_after))) {
        return 0;
    }
    const unsigned char *root = X4B(base, CKEEP_ROOT_LOAD);
    if (root[0] != 0x48 || root[1] != 0x8b || root[2] != 0x0d) {
        return 0;
    }
    memcpy(&rel, root + 3, 4);
    if ((size_t)(root + 7 + rel - base) != x4_rva(CKEEP_ROOT)) {
        return 0;
    }
    memcpy(&word, X4B(base, CKEEP_SITE), 8);
    return word == CKEEP_ORIGINAL || word == CKEEP_PATCHED;
}

static int ckeep_swap(unsigned char *site, uint64_t expected, uint64_t value) {
    DWORD old, ignored;
    if (!site || !VirtualProtect(site, 8, PAGE_EXECUTE_READWRITE, &old)) {
        return 0;
    }
    const uint64_t actual =
        (uint64_t)InterlockedCompareExchange64((volatile LONG64 *)site, (LONG64)value, (LONG64)expected);
    VirtualProtect(site, 8, old, &ignored);
    FlushInstructionCache(GetCurrentProcess(), site, 8);
    return actual == expected;
}
