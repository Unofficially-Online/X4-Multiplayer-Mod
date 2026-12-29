/* UI guard, part: the name of the page that calls one of X4's deeds that no road of ours shares (the group
 * mods), for the row and for nothing else: refused is whoever calls. The nearest file of a mod on Lua's
 * stack, by the path X4 loaded it by; without one the nearest page of X4's, which called something that
 * has no name of its own (a text run as Lua, a file without a folder). X4's pages come compiled and carry
 * the name they were built under. Rust: ui_guard/caller_find.rs. */

#define UIGUARD_LEVELS 32       /* calls looked through at most */
#define UIGUARD_PATH 260u       /* the longest path taken for one: a text run as Lua is its own name */
#define UIGUARD_SHOWN 36u       /* the longest folder or file in a row */
#define UIGUARD_DEBUG_SOURCE 4u /* the word of LuaJIT's debug record that points at the file's name */
/* LuaJIT's debug record, with room to spare. */
typedef struct {
    const char *words[32];
} uiguard_debug;
_Static_assert(2 * UIGUARD_SHOWN + 2 <= UIGUARD_ARGS_TEXT, "a page's folder and file do not fit a row");

/* The pages' Lua and its two functions, set at the arming. */
static struct {
    void *lua;
    int (*getstack)(void *L, int level, uiguard_debug *record);
    int (*getinfo)(void *L, const char *what, uiguard_debug *record);
} uiguard_pages;
#define uiguard_lua uiguard_pages.lua

/* The arming: L is the pages' Lua. */
static void uiguard_lua_known(void *L) {
    HMODULE runtime = GetModuleHandleW(L"lua51_64.dll");
    uiguard_lua = L;
    uiguard_pages.getstack = runtime ? (void *)GetProcAddress(runtime, "lua_getstack") : NULL;
    uiguard_pages.getinfo = runtime ? (void *)GetProcAddress(runtime, "lua_getinfo") : NULL;
}
/* A text as the rows show it, `most` letters at most: letters, digits and _ . - as they are, anything else
 * '?'. */
static void uiguard_text(const char *s, size_t length, size_t most, char *out) {
    size_t n = 0;
    for (size_t i = 0; s && i < length && n < most; i++) {
        unsigned char c = (unsigned char)s[i];
        out[n++] = (char)((c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z') || (c >= '0' && c <= '9') ||
                                          c == '_' || c == '.' || c == '-'
                                  ? c
                                  : '?');
    }
    out[n] = 0;
}
static int uiguard_slash(char c) {
    return c == '/' || c == '\\';
}
/* Where the part of a path that ends before `end` begins. */
static const char *uiguard_part(const char *path, const char *end) {
    while (end > path && !uiguard_slash(end[-1])) {
        --end;
    }
    return end;
}
/* The mod's folder and the file, of a path X4 or `require` loaded a page by; where no mod is named, the
 * page's folder. 0: it is no path. */
static int uiguard_page_of(const char *source, const char **folder, size_t *folder_length, const char **file,
                           size_t *file_length) {
    const size_t length = strnlen(source, UIGUARD_PATH + 1);
    const char *end = source + length;
    if (length > UIGUARD_PATH || length <= 4 ||
        (_strnicmp(end - 4, ".lua", 4) && _strnicmp(end - 4, ".xpl", 4))) {
        return 0;
    }
    for (size_t i = 0; i < length; i++) {
        if ((unsigned char)source[i] < ' ') {
            return 0;
        }
    }
    const char *part = uiguard_part(source, end);
    *file = part;
    *file_length = (size_t)(end - part);
    if (part == source) {
        return 0;
    }
    end = part - 1;
    part = uiguard_part(source, end);
    *folder = part;
    *folder_length = (size_t)(end - part);
    while (part > source) { /* below "extensions" stands the mod's folder */
        const char *below = part, *below_end = end;
        end = part - 1;
        part = uiguard_part(source, end);
        if (end - part == 10 && !_strnicmp(part, "extensions", 10)) {
            *folder = below;
            *folder_length = (size_t)(below_end - below);
        }
    }
    return 1;
}
/* The walk of uiguard_page_name: out holds "-". */
static __attribute__((noinline)) void uiguard_page_walk(void *L, char *out) {
    char x4s[UIGUARD_ARGS_TEXT] = "-";
    for (int level = 0; level < UIGUARD_LEVELS; level++) {
        uiguard_debug record = {{NULL}};
        const char *folder = NULL, *file = NULL;
        size_t folder_length = 0, file_length = 0;
        if (!uiguard_pages.getstack(L, level, &record) || !uiguard_pages.getinfo(L, "S", &record) ||
            !record.words[UIGUARD_DEBUG_SOURCE]) {
            break;
        }
        const char *source = record.words[UIGUARD_DEBUG_SOURCE];
        const int is_x4s = !strncmp(source, "@P:\\SVN\\", 8);
        if (!uiguard_page_of(source, &folder, &folder_length, &file, &file_length) ||
            (is_x4s && x4s[0] != '-')) {
            continue;
        }
        char ta[UIGUARD_SHOWN + 1], tb[UIGUARD_SHOWN + 1];
        uiguard_text(is_x4s ? "x4" : folder, is_x4s ? 2 : folder_length, UIGUARD_SHOWN, ta);
        uiguard_text(file, file_length, UIGUARD_SHOWN, tb);
        snprintf(is_x4s ? x4s : out, UIGUARD_ARGS_TEXT, "%s/%s", ta, tb);
        if (!is_x4s) {
            return;
        }
    }
    memcpy(out, x4s, sizeof(x4s));
}
static void (*const volatile uiguard_page_walk_fn)(void *,
                                                   char *) = uiguard_page_walk; /* __try covers calls only */
/* "folder/file" of the page that calls, looked for on L's stack; "-" when nobody can be named. A page that
 * runs as machine code calls X4 without telling Lua where its stack stands: what the walk then takes for
 * an address may be none, and such a page has no name. */
static void uiguard_page_name(void *L, char out[UIGUARD_ARGS_TEXT]) {
    int ok = 1;
    memcpy(out, "-", 2);
    if (!L || !uiguard_pages.getstack || !uiguard_pages.getinfo) {
        return;
    }
    ++crash_note_guard_depth;
    __try {
        uiguard_page_walk_fn(L, out);
    } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION || GetExceptionCode() == EXCEPTION_GUARD_PAGE
                        ? EXCEPTION_EXECUTE_HANDLER
                        : EXCEPTION_CONTINUE_SEARCH) {
        ok = 0;
    }
    --crash_note_guard_depth;
    if (!ok) {
        memcpy(out, "-", 2);
    }
}
