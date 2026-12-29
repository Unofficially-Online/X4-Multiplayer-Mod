/* The save as a line of parts (crc_join.h, text_cut.h, line.h), without X4: made-up text and sectors, one to
 * six helpers, text in steps of any size. The file must be the same every time, open as an ordinary .gz (the
 * reader of session/join/tests/test_deflate.h) and hold the text whole; the signer must see it in order. */
#ifdef _WIN32
#include "x4/save_lanes/crc_join.h"
#include "x4/save_lanes/text_cut.h"
#include "x4/save_lanes/line.h"
#define TEST_SVL_SECTORS 12u
#define TEST_SVL_END "<signature/>\n</savegame>\n"
typedef struct {
    unsigned char *data;
    size_t size, cap;
} test_svl_bytes;
static int test_svl_put(void *context, const unsigned char *bytes, size_t size) {
    test_svl_bytes *const b = context;
    if (b->size + size > b->cap) {
        b->cap = (b->size + size) * 2u;
        b->data = realloc(b->data, b->cap);
        assert(b->data);
    }
    memcpy(b->data + b->size, bytes, size);
    b->size += size;
    return 1;
}
static void test_svl_words(test_svl_bytes *b, const char *words) {
    test_svl_put(b, (const unsigned char *)words, strlen(words));
}
/* Sector 3 is empty, sector 5 as long as two blocks exactly, the others up to nine blocks. */
static void test_svl_sector_text(test_svl_bytes *b, unsigned sector) {
    const size_t begin = b->size, whole = sector == 5 ? 2000 : sector * 811u;
    char words[64];
    for (unsigned i = 0; sector != 3 && b->size - begin < whole; i++) {
        snprintf(words, sizeof(words), "<component n=\"%u\" x=\"%u\"/>\n", sector, i * 7919u);
        test_svl_words(b, words);
    }
    if (sector == 5) {
        b->size = begin + whole;
    }
}

typedef struct {
    svl_line line;
    svl_cutter cutter;
    test_svl_bytes file, signed_text;
    int broken;    /* this sector's helper reports a fault; -1: none */
    size_t full;   /* so many bytes of the file, and the disk is full; 0: never */
    size_t most;   /* bytes of X4's own text that waited, at the most */
    volatile LONG inside; /* threads in a sector */
} test_svl_save;
static int test_svl_sector(void *context, unsigned helper, unsigned sector, svl_cutter *out) {
    test_svl_save *const s = context;
    assert(helper <= 1 && s->line.go);
    InterlockedIncrement(&s->inside);
    test_svl_bytes text = {NULL, 0, 0};
    test_svl_sector_text(&text, sector);
    for (size_t at = 0; at < text.size; at += 333) {
        svl_cut_feed(out, text.data + at, text.size - at < 333 ? text.size - at : 333);
    }
    free(text.data);
    Sleep(s->broken >= 0 && (int)sector != s->broken ? 50 : 0); /* still at it when the fault comes */
    InterlockedDecrement(&s->inside);
    return (int)sector != s->broken;
}
static int test_svl_sign_text(void *context, const unsigned char *text, size_t size) {
    test_svl_save *const s = context;
    EnterCriticalSection(&s->line.lock);
    s->most = s->line.own > s->most ? s->line.own : s->most;
    LeaveCriticalSection(&s->line.lock);
    return test_svl_put(&s->signed_text, text, size);
}
static int test_svl_file(void *context, const unsigned char *bytes, size_t size) {
    test_svl_save *const s = context;
    return test_svl_put(&s->file, bytes, size) && (!s->full || s->file.size < s->full);
}
static DWORD WINAPI test_svl_helper(LPVOID line) {
    svl_help(line, 0);
    return 0;
}
static DWORD WINAPI test_svl_signer(LPVOID line) {
    return (DWORD)svl_sign(line);
}
static size_t test_svl_room = 3000;
static unsigned test_svl_depth;
static int test_svl_go = 1; /* the helpers are let into the sectors */
/* One save of `text` with its marks: 1 when it went through. */
static int test_svl_run(test_svl_save *s, const test_svl_bytes *text, unsigned helpers, size_t step,
                        int broken, size_t full, unsigned never) {
    const svl_calls calls = {test_svl_sector, test_svl_sign_text, test_svl_file, s};
    HANDLE threads[8];
    DWORD signed_well = 0;
    memset(s, 0, sizeof(*s));
    s->broken = broken;
    s->full = full;
    assert(svl_line_open(&s->line, &calls, TEST_SVL_SECTORS, 1000, test_svl_room));
    s->line.depth = test_svl_depth;
    assert(svl_cut_open(&s->cutter, TEST_SVL_SECTORS, 1000, svl_line_piece, &s->line));
    s->cutter.tail = SVL_TAIL_WANTED;
    threads[0] = CreateThread(NULL, 0, test_svl_signer, &s->line, 0, NULL);
    for (unsigned i = 1; i <= helpers; i++) {
        threads[i] = CreateThread(NULL, 0, test_svl_helper, &s->line, 0, NULL);
    }
    if (test_svl_go) {
        svl_line_go(&s->line);
    }
    for (size_t at = 0; at < text->size; at += step) {
        svl_cut_feed(&s->cutter, text->data + at, text->size - at < step ? text->size - at : step);
    }
    const int home = !test_svl_go || svl_help_out(&s->line, 1), met = svl_cut_whole(&s->cutter, never);
    assert(!s->inside); /* the world is only read while the saver holds it */
    svl_line_end(&s->line, met);
    for (unsigned i = 0; i <= helpers; i++) {
        assert(threads[i] && WaitForSingleObject(threads[i], 60000) == WAIT_OBJECT_0);
        if (!i) {
            GetExitCodeThread(threads[i], &signed_well);
        }
        CloseHandle(threads[i]);
    }
    const int ok = signed_well && svl_line_close(&s->line, s->cutter.text, s->cutter.size);
    assert(home || !ok);
    if (met) {
        assert(s->cutter.size == strlen(TEST_SVL_END));
        assert(!memcmp(s->cutter.text, TEST_SVL_END, s->cutter.size));
    }
    free(s->cutter.text);
    svl_line_free(&s->line);
    return ok;
}
static void test_svl_drop(test_svl_save *s) {
    free(s->file.data);
    free(s->signed_text.data);
}
/* X4's text with a mark for every sector but `never`, out of their order, and the save it stands for. */
static void test_svl_texts(test_svl_bytes *marked, test_svl_bytes *whole, unsigned never) {
    char mark[32];
    test_svl_words(marked, "<savegame>\n<x4mp-sector-00/>\n");
    test_svl_words(whole, "<savegame>\n<x4mp-sector-00/>\n");
    for (unsigned i = 0; i < TEST_SVL_SECTORS; i++) {
        for (unsigned k = 0; k < i * i * 5u; k++) {
            test_svl_words(marked, "<connection a=\"1\">\n");
            test_svl_words(whole, "<connection a=\"1\">\n");
        }
        const unsigned sector = i * 5u % TEST_SVL_SECTORS;
        if (sector == never) {
            continue;
        }
        snprintf(mark, sizeof(mark), "<" SVL_MARK_NAME "/>\n", sector);
        test_svl_words(marked, mark);
        test_svl_sector_text(whole, sector);
    }
    for (unsigned k = 0; k < 900; k++) {
        test_svl_words(marked, "<behind/>\n");
        test_svl_words(whole, "<behind/>\n");
    }
    test_svl_words(marked, TEST_SVL_END);
}
static void test_svl_crc(void) {
    static const unsigned char digits[] = "123456789";
    gzd_crc_init();
    for (size_t cut = 0; cut <= 9; cut++) {
        const uint32_t first = gzd_crc(0, digits, cut), second = gzd_crc(0, digits + cut, 9 - cut);
        assert(svl_crc_join(first, second, 9 - cut) == 0xcbf43926u); /* the CRC-32 everybody knows */
    }
}
/* X4 leaves a sector out of its text: the save is whole without it, but only when that was known. */
static void test_svl_never(test_svl_save *s) {
    test_svl_bytes marked = {NULL, 0, 0}, whole = {NULL, 0, 0};
    test_svl_texts(&marked, &whole, 7);
    assert(test_svl_run(s, &marked, 3, 500, -1, 0, 1));
    assert(s->signed_text.size == whole.size && !memcmp(s->signed_text.data, whole.data, whole.size));
    test_svl_drop(s);
    assert(!test_svl_run(s, &marked, 3, 500, -1, 0, 0));
    test_svl_drop(s);
    /* the helpers were never let in: X4 wrote the sectors into its own text, and there is no mark */
    const size_t size = whole.size;
    test_svl_words(&whole, TEST_SVL_END);
    test_svl_go = 0;
    assert(test_svl_run(s, &whole, 3, 500, -1, 0, TEST_SVL_SECTORS));
    test_svl_go = 1;
    assert(s->signed_text.size == size && !memcmp(s->signed_text.data, whole.data, size));
    test_svl_drop(s);
    free(marked.data);
    free(whole.data);
}
/* The packer looks back less far: another file, the same text. */
static void test_svl_quick(test_svl_save *s, const test_svl_bytes *marked, const test_svl_bytes *whole,
                           const test_svl_bytes *first) {
    unsigned char *back = NULL;
    size_t size = 0;
    test_svl_depth = 4;
    assert(test_svl_run(s, marked, 3, 500, -1, 0, 0));
    test_svl_depth = 0;
    assert(s->file.size != first->size || memcmp(s->file.data, first->data, first->size));
    assert(tgz_gunzip(s->file.data, s->file.size, &back, &size));
    assert(size == whole->size + strlen(TEST_SVL_END) && !memcmp(back, whole->data, size));
    free(back);
    test_svl_drop(s);
}
/* The room is full and the head moves on to a sector nobody has begun: the helper that slept must begin it.
 * Without the signer's wake all stand until the time is over, and the save counts as broken. */
static void test_svl_wake(test_svl_save *s) {
    const svl_calls calls = {test_svl_sector, test_svl_sign_text, test_svl_file, s};
    unsigned char *const own = calloc(1, 8);
    memset(s, 0, sizeof(*s));
    s->broken = -1;
    assert(own && svl_line_open(&s->line, &calls, 3, 1000, 1));
    svl_line_go(&s->line);
    for (unsigned sector = 0; sector < 3; sector += 2) { /* 0 and 2 are written: 2 fills the room */
        s->line.sectors[sector].taken = 1;
        s->line.taken++;
        svl_help_sector(&s->line, 1, sector);
    }
    assert(s->line.held >= s->line.room);
    svl_line_text(&s->line, own, 7);
    svl_line_piece(&s->line, NULL, 0, 1);
    svl_line_piece(&s->line, NULL, 0, 2);
    const HANDLE helper = CreateThread(NULL, 0, test_svl_helper, &s->line, 0, NULL);
    svl_block *b = svl_sign_next(&s->line);
    assert(helper && b && b->size == 7 && svl_sign_block(&s->line, b));
    Sleep(300); /* the helper has looked, found no room, and sleeps again */
    const ULONGLONG begin = GetTickCount64();
    b = svl_sign_next(&s->line);
    assert(b && GetTickCount64() - begin < SVL_STAND_MS / 2 && !s->line.failed);
    svl_line_piece(&s->line, NULL, 0, 0);
    svl_line_end(&s->line, 1);
    for (; b; b = svl_sign_next(&s->line)) {
        assert(svl_sign_block(&s->line, b));
    }
    assert(!s->line.failed && !s->line.held && !s->line.own);
    assert(WaitForSingleObject(helper, 60000) == WAIT_OBJECT_0);
    CloseHandle(helper);
    svl_line_free(&s->line);
}
/* On a helper's own thread every read is the save's (determinism/scripts/timed_sweep.h). */
static void test_svl_reader(void) {
    static const svl_calls calls = {NULL, NULL, NULL, NULL};
    svl_file *const f = calloc(1, sizeof(*f));
    assert(f && svl_line_open(&f->line, &calls, 0, SVL_BLOCK, SVL_ROOM));
    f->workers[0].file = f;
    svl_line_fail(&f->line); /* nothing to write: it comes home at once */
    assert(!tsw_saver && !svl_helper(&f->workers[0]) && tsw_saver);
    tsw_saver = 0;
    svl_line_free(&f->line);
    free(f);
}
/* The switch: a way for each save in turn; a joiner's save is X4's own, and no turn is spent on it. */
static unsigned test_svl_own;
static unsigned char test_svl_x4(const char *file, const char *name) {
    (void)file;
    (void)name;
    test_svl_own++;
    return 1;
}
static void test_svl_letters(void) {
    unsigned char (*const prior)(const char *, const char *) = join_save_call;
    const unsigned looks = svl_state.looks;
    svl_state.looks = 0;
    join_save_call = test_svl_x4;
    assert(SetEnvironmentVariableA("X4MP_SAVE_LANES", "soc/sorq/-/pe/sf?"));
    svl_look();
    assert(svl_state.sectors && svl_state.pack && svl_state.beside && svl_state.compare && svl_state.rows);
    assert(svl_save("mpjoin\\join1", "a joiner's", 1, 1) == 1 && test_svl_own == 1 && svl_state.looks == 1);
    assert(svl_save("mpsave\\s1", "without the worker's words", 1, 0) == 1 && svl_state.looks == 1);
    svl_look();
    assert(svl_state.sectors && svl_state.beside && !svl_state.compare && svl_state.rows && !svl_state.torn);
    assert(svl_state.quick);
    assert(svl_save("mpsave\\s2", "X4's own turn", 1, 1) == 1 && svl_state.looks == 3 && !svl_state.pack);
    svl_look();
    assert(svl_state.pack && !svl_state.sectors && svl_state.torn && !svl_state.full && !svl_state.rows);
    assert(!svl_state.quick);
    svl_look();
    assert(svl_state.pack && svl_state.sectors && svl_state.full && !svl_state.torn && !svl_state.beside);
    assert(SetEnvironmentVariableA("X4MP_SAVE_LANES", NULL));
    assert(svl_save("mpsave\\s3", "no switch", 1, 1) == 1 && !svl_state.pack && test_svl_own == 4);
    svl_state.looks = looks;
    join_save_call = prior;
}
static void test_save_lanes(void) {
    static const struct {
        unsigned helpers;
        size_t step;
    } runs[] = {{1, 32768}, {2, 1}, {3, 17}, {6, 1000}, {6, 4097}, {4, 7}};
    test_svl_bytes marked = {NULL, 0, 0}, whole = {NULL, 0, 0}, first = {NULL, 0, 0};
    test_svl_save *const s = malloc(sizeof(*s));
    assert(s);
    test_svl_crc();
    test_svl_letters();
    test_svl_texts(&marked, &whole, TEST_SVL_SECTORS);
    for (unsigned i = 0; i < sizeof(runs) / sizeof(runs[0]); i++) {
        assert(test_svl_run(s, &marked, runs[i].helpers, runs[i].step, -1, 0, 0));
        assert(s->signed_text.size == whole.size && !memcmp(s->signed_text.data, whole.data, whole.size));
        assert(s->most && s->most < test_svl_room + 1000u); /* one block may go over it */
        assert(s->line.most >= s->most);
        if (!i) {
            unsigned char *back = NULL;
            size_t size = 0;
            test_svl_words(&whole, TEST_SVL_END);
            assert(tgz_gunzip(s->file.data, s->file.size, &back, &size));
            assert(size == whole.size && !memcmp(back, whole.data, size));
            whole.size -= strlen(TEST_SVL_END);
            free(back);
            test_svl_put(&first, s->file.data, s->file.size);
        }
        assert(s->file.size == first.size && !memcmp(s->file.data, first.data, first.size));
        test_svl_drop(s);
    }
    test_svl_quick(s, &marked, &whole, &first);
    /* a helper's fault, and a sector whose mark never comes: no save, and every thread goes home */
    assert(!test_svl_run(s, &marked, 3, 500, 7, 0, 0));
    test_svl_drop(s);
    /* a full disk in the middle, and at the first byte; the next save is whole again */
    assert(!test_svl_run(s, &marked, 1, 500, -1, first.size / 2, 0));
    test_svl_drop(s);
    assert(!test_svl_run(s, &marked, 4, 500, -1, 1, 0));
    test_svl_drop(s);
    assert(test_svl_run(s, &marked, 2, 500, -1, 0, 0));
    assert(s->file.size == first.size && !memcmp(s->file.data, first.data, first.size));
    test_svl_drop(s);
    test_svl_never(s);
    test_svl_wake(s);
    test_svl_reader();
    test_svl_drop(s);
    marked.size /= 4;
    test_svl_room = marked.size * 9; /* X4's walk is through by now: every mark was there, or none comes */
    assert(!test_svl_run(s, &marked, 2, 500, -1, 0, 0));
    test_svl_drop(s);
    free(first.data);
    free(marked.data);
    free(whole.data);
    free(s);
}
/* On X4's own file: its functions hold the bytes read, one changed byte is seen, each place we take calls
 * what we think it does, and X4 starts its writer job by the address we change. */
static unsigned char *test_pmath_map(const char *path); /* determinism/float/tests/test_portable_math.h */
static void test_save_lanes_native_image(const char *path) {
    unsigned char *const prior = image;
    image = test_pmath_map(path);
    assert(image && svl_x4_holds());
    X4P(X4_RVA_SAVE_WRITER_WRITE_ELEMENT + 0x40)[0] ^= 1;
    assert(!svl_x4_holds());
    X4P(X4_RVA_SAVE_WRITER_WRITE_ELEMENT + 0x40)[0] ^= 1;
    assert(svl_x4_holds());
    for (unsigned i = 0; i < SVL_SITES; i++) {
        const unsigned char *const call = X4P(svl_site[i]);
        int32_t rel;
        memcpy(&rel, call + 1, 4);
        assert(call[0] == 0xe8 && call + 5 + rel == X4P(svl_site_entry[i]));
    }
    const unsigned char *const lea = X4P(SVL_JOB_AT);
    int32_t rel;
    memcpy(&rel, lea + 3, 4);
    assert(!memcmp(lea, "\x48\x8d\x05", 3) && lea + 7 + rel == X4P(SVL_X4_WRITER_JOB));
    VirtualFree(image, 0, MEM_RELEASE);
    image = prior;
    puts("save lanes native image: 23 functions held, 7 calls and the writer job's address as read PASS");
}
#else
static void test_save_lanes(void) {
}
static void test_save_lanes_native_image(const char *path) {
    (void)path;
}
#endif
