/* The journal: rows go into memory at once and to the file from a thread of its own, twice a second, so
 * that no thread of X4's ever opens, writes or waits for a file. X4NULL_LOG_DIR names the folder;
 * else the temporary one. */
#define JOURNAL_ROWS 1024
#define JOURNAL_WIDTH 240

static struct {
    SRWLOCK lock;
    char row[JOURNAL_ROWS][JOURNAL_WIDTH];
    unsigned added, written, lost;
    int ending; /* the process ends: a lock held by a thread that is gone must not stop it */
    HANDLE file, thread;
    LARGE_INTEGER began, rate;
} journal = {.lock = SRWLOCK_INIT, .file = INVALID_HANDLE_VALUE};

static int64_t ticks(void) {
    LARGE_INTEGER now;
    QueryPerformanceCounter(&now);
    return now.QuadPart;
}

static int64_t ticks_of_ms(int64_t ms) {
    return ms * journal.rate.QuadPart / 1000;
}

static int journal_enter(void) {
    if (journal.ending) {
        return TryAcquireSRWLockExclusive(&journal.lock);
    }
    AcquireSRWLockExclusive(&journal.lock);
    return 1;
}

static void say(const char *format, ...) {
    char text[JOURNAL_WIDTH];
    double seconds = (double)(ticks() - journal.began.QuadPart) / (double)journal.rate.QuadPart;
    int head = snprintf(text, sizeof(text), "%10.3f VK_NULL ", seconds);
    va_list words;
    va_start(words, format);
    vsnprintf(text + head, sizeof(text) - (size_t)head, format, words);
    va_end(words);
    if (!journal_enter()) {
        return;
    }
    if (journal.added - journal.written < JOURNAL_ROWS) {
        memcpy(journal.row[journal.added % JOURNAL_ROWS], text, sizeof(text));
        journal.added++;
    } else {
        journal.lost++;
    }
    ReleaseSRWLockExclusive(&journal.lock);
}

static void journal_write(const char *text) {
    DWORD done;
    WriteFile(journal.file, text, (DWORD)strlen(text), &done, 0);
    WriteFile(journal.file, "\r\n", 2, &done, 0);
}

/* Rows not yet in the file go there. */
static void journal_flush(void) {
    char text[JOURNAL_WIDTH];
    if (journal.file == INVALID_HANDLE_VALUE) {
        return;
    }
    while (journal_enter()) {
        int more = journal.written != journal.added;
        if (more) {
            memcpy(text, journal.row[journal.written % JOURNAL_ROWS], sizeof(text));
            journal.written++;
        }
        ReleaseSRWLockExclusive(&journal.lock);
        if (!more) {
            return;
        }
        journal_write(text);
    }
}

/* One setting of this DLL: X4NULL_<name>, or its first name X4MP_VK_NULL_<name>. The launcher takes unknown
 * X4MP_ names from a player who joins, and Proton hands on no name that begins with VK_. */
static DWORD heard(const wchar_t *name, wchar_t *text, DWORD size) {
    static const wchar_t *const before[] = {L"X4NULL_", L"X4MP_VK_NULL_"};
    for (int i = 0; i < 2; i++) {
        wchar_t whole[48];
        _snwprintf(whole, 48, L"%ls%ls", before[i], name);
        whole[47] = 0;
        DWORD length = GetEnvironmentVariableW(whole, text, size);
        if (length) {
            return length < size ? length : 0;
        }
    }
    return 0;
}

static void journal_open(void) {
    wchar_t folder[MAX_PATH - 40], path[MAX_PATH];
    DWORD length = heard(L"LOG_DIR", folder, MAX_PATH - 40);
    if (!length) {
        length = GetTempPathW(MAX_PATH - 40, folder);
    }
    if (!length || length >= MAX_PATH - 40) {
        return;
    }
    /* Two X4 of one game, each in its own Wine, may have the same process number: the tick parts them. */
    _snwprintf(path, MAX_PATH, L"%ls\\x4mp-vk-null-%lu-%lld.log", folder, GetCurrentProcessId(),
               journal.began.QuadPart);
    path[MAX_PATH - 1] = 0;
    journal.file =
            CreateFileW(path, GENERIC_WRITE, FILE_SHARE_READ, 0, CREATE_ALWAYS, FILE_ATTRIBUTE_NORMAL, 0);
}
