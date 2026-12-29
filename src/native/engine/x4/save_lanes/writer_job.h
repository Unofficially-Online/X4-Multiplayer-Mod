/* X4's writer job of a save, with the sectors written and the text packed in blocks by helpers (line.h). X4's
 * own job signs, packs and writes on one thread, which holds up the text and the world's walk behind it. Here
 * the job only lays the text aside; helpers pack it, one thread signs and writes it. The tail with the
 * signature is X4's own work, on this thread, behind all the rest. The file is one ordinary .gz with the text
 * X4 would write. The saver's thread makes the svl_file and frees it (save.h); the job takes it or not. */
#pragma once

/* ---- X4's functions and its record of a file being written (9.00) ---- */

#define SVL_X4_WRITER_JOB 0x12408f0u  /* (record) */
#define SVL_X4_FILE_OPEN 0x12407c0u   /* (record): 1 open */
#define SVL_X4_TEXT 0x1240b30u        /* (record, text, size): signs and writes, or keeps the tail */
#define SVL_X4_TEXT_END 0x1240c20u    /* (record): the signature into the tail, the tail signed and written */
#define SVL_X4_FILE_CLOSE 0x1240e70u  /* (record) */
#define SVL_X4_GZ_WRITE 0x12d3490u    /* (gz, bytes, size): size, 0 at a fault */
#define SVL_X4_SIGN 0x14d8b10u        /* (signer, text, size): 1 signed */
enum {
    SVL_OUT_GZ = 0x21,       /* byte: to be packed */
    SVL_OUT_SIGNED = 0x22,   /* byte */
    SVL_OUT_JOB_FILE = 0x24, /* byte: the job opens and closes the file */
    SVL_OUT_GZ_FILE = 0x38,
    SVL_OUT_TAIL = 0x48, /* std::string */
    SVL_OUT_SIGNER = 0x68,
    SVL_OUT_LOCK = 0x70,
    SVL_OUT_ENDED = 0x98,  /* byte: no more text comes */
    SVL_OUT_FAILED = 0x99, /* byte */
    SVL_OUT_TEXT = 0xa0,   /* std::string: the text that waits for the job */
    SVL_OUT_WAITS = 0xc0,  /* the job waits for text, by the event behind it */
    SVL_OUT_TEXT_CAME = 0xc8,
    SVL_OUT_FULL = 0xd0, /* the text waits for room, by the event behind it */
    SVL_OUT_ROOM_CAME = 0xd8,
    SVL_GZ_ROOM = 0x28,  /* the gz record: 0 before its first byte */
    SVL_GZ_PLAIN = 0x40, /* 1: bytes go into the file as they are */
    SVL_STRING_SIZE = 0x10,
    SVL_STRING_ROOM = 0x18, /* above 15 the text stands elsewhere */
};
#define SVL_HELPERS 8u
#define SVL_STACK (16u << 20) /* a helper's: a sector's walk goes as deep as the main thread's */
#define SVL_HOME_S 30u /* a row says when the helpers of a fault take so long */
#define SVL_PATH 1024u

typedef struct svl_file svl_file;
typedef struct {
    svl_file *file;
    unsigned number;
    svl_writer writer; /* open from its first sector on */
} svl_worker;
/* The CRC of each piece of the text by its place in the save: two saves of one world are compared by them. */
#define SVL_SUM_BYTES (1u << 20)
#define SVL_SUMS 4096u
typedef struct {
    uint64_t bytes;
    uint32_t sum[SVL_SUMS];
} svl_sums;
struct svl_file {
    svl_line line;
    svl_cutter cutter;
    unsigned char *out;                   /* X4's record */
    svl_worker workers[SVL_HELPERS + 1u]; /* the last: the saver's own thread */
    HANDLE threads[SVL_HELPERS + 1u];
    unsigned helpers; /* running; the signer is one thread more, the last */
    int priority;     /* the saver's */
    int well;         /* the signer's answer */
    int saved;        /* the whole file is written */
    char path[SVL_PATH]; /* where X4 lets the job write: a name of its own, the save's comes at the end */
    uint64_t packed;  /* bytes in the file */
    uint64_t full;    /* a test's: so many bytes, and the disk is full; 0: never */
    int torn;         /* a test's: a fault at the file's very end */
    unsigned depth;   /* how far the packer looks back; 0: as far as in a join's save */
    uint32_t came;    /* without sectors: the CRC of all text as it came from X4 */
    int same;         /* 1 the line holds that very text, 0 not, -1 not looked at */
    svl_sums *sums;   /* or NULL */
    /* the saver's: every sector to be written by a helper, and its own words of X4 for them */
    svl_sectors sectors;
    unsigned marked; /* sectors that have a mark in X4's text: it leaves out one that hangs nowhere */
    void *universe;
    unsigned char clock[8], view[4], random[8];
    unsigned control;
    /* told by the job: 1 it works on this file, -1 X4's own job does; then that it is through */
    int job;
    HANDLE decided, through;
};
static svl_file *volatile svl_offered; /* to the writer job of the save being made */

static unsigned char *svl_string(unsigned char *at, size_t *size) {
    size_t room;
    memcpy(size, at + SVL_STRING_SIZE, 8);
    memcpy(&room, at + SVL_STRING_ROOM, 8);
    return room > 15u ? svl_pointer(at) : at;
}
static int svl_file_put(void *context, const unsigned char *bytes, size_t size) {
    svl_file *const f = context;
    void *const gz = svl_pointer(f->out + SVL_OUT_GZ_FILE);
    f->packed += size;
    if (f->full && f->packed > f->full) {
        return 0;
    }
    return ((size_t (*)(void *, const void *, size_t))(X4P(SVL_X4_GZ_WRITE)))(gz, bytes, size) == size;
}
static void svl_sums_add(svl_sums *s, const unsigned char *text, size_t size) {
    while (size) {
        const uint64_t piece = s->bytes / SVL_SUM_BYTES, left = SVL_SUM_BYTES - s->bytes % SVL_SUM_BYTES;
        const size_t n = size < left ? size : (size_t)left;
        if (piece < SVL_SUMS) {
            s->sum[piece] = gzd_crc(s->sum[piece], text, n);
        }
        s->bytes += n;
        text += n;
        size -= n;
    }
}
static int svl_file_sign(void *context, const unsigned char *text, size_t size) {
    const svl_file *const f = context;
    void *const signer = svl_pointer(f->out + SVL_OUT_SIGNER);
    if (f->sums) {
        svl_sums_add(f->sums, text, size);
    }
    return ((unsigned char (*)(void *, const void *, size_t))(X4P(SVL_X4_SIGN)))(signer, text, size) != 0;
}
/* A helper has the saver's clock, view, random word and number modes while it writes. */
static void svl_worker_dress(const svl_file *f) {
    unsigned char *const mine = join_tls_block();
    memcpy(mine + SVL_TLS_CLOCK, f->clock, 8);
    memcpy(mine + SVL_TLS_VIEW, f->view, 4);
    memcpy(mine + SVL_TLS_RANDOM, f->random, 8);
    __builtin_ia32_ldmxcsr(f->control);
}
static int svl_file_sector(void *context, unsigned helper, unsigned sector, svl_cutter *out) {
    svl_file *const f = context;
    svl_writer *const writer = &f->workers[helper].writer;
    svl_worker_dress(f); /* the saver's own thread too: each sector begins with the same random word */
    if (!writer->open) {
        svl_writer_open(writer);
    }
    return writer->open == 1 && svl_writer_sector(writer, f->universe, f->sectors.object[sector], out);
}
static DWORD WINAPI svl_helper(LPVOID worker) {
    svl_worker *const w = worker;
    tsw_saver = 1; /* what it reads is a save's read: an influence that has run out stays for the simulation */
    svl_help(&w->file->line, w->number);
    svl_writer_close(&w->writer);
    return 0;
}
static DWORD WINAPI svl_signer(LPVOID file) {
    svl_file *const f = file;
    f->well = svl_sign(&f->line);
    return 0;
}

/* ---- The job's steps ---- */

/* Packed, signed, and nothing written yet: a save as this job makes it. Else X4's own job does the work. */
static int svl_file_fits(const unsigned char *out) {
    return out[SVL_OUT_GZ] && out[SVL_OUT_SIGNED] && svl_pointer(out + SVL_OUT_SIGNER);
}
/* 1: open and empty. 0: X4's own job does the work. -1: a fault, and this job has opened the file. */
static int svl_file_open(unsigned char *out) {
    const int mine = out[SVL_OUT_JOB_FILE];
    if (mine && !((unsigned char (*)(void *))(X4P(SVL_X4_FILE_OPEN)))(out)) {
        return 0;
    }
    unsigned char *const gz = svl_pointer(out + SVL_OUT_GZ_FILE);
    uint32_t begun = 1;
    if (gz) {
        memcpy(&begun, gz + SVL_GZ_ROOM, 4);
    }
    return !begun ? 1 : mine ? -1 : 0;
}
/* One for each processor but the saver's own thread, which helps too; at most SVL_HELPERS. The signer has no
 * processor of its own: it works a tenth of the time. */
static unsigned svl_file_helpers(void) {
    DWORD_PTR mine = 0, all = 0;
    const int known = GetProcessAffinityMask(GetCurrentProcess(), &mine, &all) != 0;
    const unsigned n = known ? (unsigned)__builtin_popcountll(mine) : 4u;
    return n < 3u ? 1u : n - 1u > SVL_HELPERS ? SVL_HELPERS : n - 1u;
}
static void svl_file_begin(svl_file *f, unsigned char *out) {
    const svl_calls calls = {svl_file_sector, svl_file_sign, svl_file_put, f};
    const uint32_t plain = 1;
    size_t length;
    const unsigned char *const path = svl_string(out, &length);
    memcpy(f->path, path, length < SVL_PATH ? length : 0); /* the record begins with it */
    f->out = out;
    f->same = -1;
    memcpy((unsigned char *)svl_pointer(out + SVL_OUT_GZ_FILE) + SVL_GZ_PLAIN, &plain, 4);
    int ok = svl_line_open(&f->line, &calls, f->sectors.count, SVL_BLOCK, SVL_ROOM);
    f->line.depth = f->depth;
    ok &= svl_cut_open(&f->cutter, f->sectors.count, SVL_BLOCK, svl_line_piece, &f->line);
    f->cutter.tail = SVL_TAIL_WANTED;
    const unsigned wanted = svl_file_helpers();
    while (f->helpers < wanted) {
        svl_worker *const worker = &f->workers[f->helpers];
        const HANDLE thread =
                CreateThread(NULL, SVL_STACK, svl_helper, worker, STACK_SIZE_PARAM_IS_A_RESERVATION, NULL);
        if (!thread) {
            break;
        }
        SetThreadPriority(thread, f->priority);
        f->threads[f->helpers++] = thread;
    }
    f->threads[f->helpers] = CreateThread(NULL, 0, svl_signer, f, 0, NULL);
    if (!ok || !f->helpers || !f->threads[f->helpers]) {
        svl_line_fail(&f->line);
    } else {
        SetThreadPriority(f->threads[f->helpers], f->priority); /* never behind the helpers */
    }
}
/* Under the record's lock: waits for text; 0 when none comes any more. */
static size_t svl_file_wait(unsigned char *out, unsigned char **text) {
    CRITICAL_SECTION *const lock = (CRITICAL_SECTION *)(void *)(out + SVL_OUT_LOCK);
    volatile LONG *const waits = (volatile LONG *)(void *)(out + SVL_OUT_WAITS);
    size_t size;
    *text = svl_string(out + SVL_OUT_TEXT, &size);
    while (!size && !out[SVL_OUT_ENDED]) {
        ResetEvent(svl_pointer(out + SVL_OUT_TEXT_CAME));
        InterlockedExchange(waits, 1);
        LeaveCriticalSection(lock);
        WaitForSingleObject(svl_pointer(out + SVL_OUT_TEXT_CAME), INFINITE);
        InterlockedExchange(waits, 0);
        EnterCriticalSection(lock);
        *text = svl_string(out + SVL_OUT_TEXT, &size);
    }
    return size;
}
/* All of the text into the line. A fault is told to X4, which then breaks its walk off. */
static void svl_file_text(svl_file *f) {
    unsigned char *const out = f->out, *text;
    CRITICAL_SECTION *const lock = (CRITICAL_SECTION *)(void *)(out + SVL_OUT_LOCK);
    const size_t none = 0;
    EnterCriticalSection(lock);
    for (size_t size = svl_file_wait(out, &text); size; size = svl_file_wait(out, &text)) {
        LONG full;
        if (f->sums && !f->sectors.count) {
            f->came = gzd_crc(f->came, text, size);
        }
        svl_cut_feed(&f->cutter, text, size);
        memcpy(out + SVL_OUT_TEXT + SVL_STRING_SIZE, &none, 8);
        text[0] = 0;
        out[SVL_OUT_FAILED] |= (unsigned char)(f->line.failed || f->cutter.failed);
        memcpy(&full, out + SVL_OUT_FULL, 4);
        if (full) {
            SetEvent(svl_pointer(out + SVL_OUT_ROOM_CAME));
        }
    }
    LeaveCriticalSection(lock);
}
/* Every thread home, however long it takes: X4's Save waits for this job, and the world for the Save. A
 * helper that went on reading while the world moves could end X4. */
static void svl_file_home(svl_file *f) {
    const DWORD threads = f->helpers + !!f->threads[f->helpers];
    unsigned waited = 0;
    while (threads && WaitForMultipleObjects(threads, f->threads, TRUE, 1000) == WAIT_TIMEOUT) {
        if (f->line.failed && ++waited == SVL_HOME_S) {
            static const char row[] = "[X4LAN] NATIVE_GATE SAVE_LANES_WAITS for a helper behind a fault\r\n";
            crash_note_write(row, (int)sizeof(row) - 1);
        }
    }
    for (DWORD i = 0; i < threads; i++) {
        CloseHandle(f->threads[i]);
    }
}
/* 1 when all text is signed and written but the tail. */
static int svl_file_finish(svl_file *f) {
    svl_line_end(&f->line, svl_cut_whole(&f->cutter, f->sectors.count - f->marked));
    svl_file_home(f);
    return f->well;
}
/* X4 puts the signature into the tail and signs it; without a file it writes nothing, so we pack the tail. */
static int svl_file_tail(svl_file *f) {
    unsigned char *const out = f->out;
    void *const gz = svl_pointer(out + SVL_OUT_GZ_FILE), *const none = NULL;
    size_t size;
    if (f->sums && !f->sectors.count) {
        const uint32_t last = gzd_crc(0, f->cutter.text, f->cutter.size);
        f->same = svl_crc_join(f->line.crc, last, f->cutter.size) == f->came;
    }
    f->cutter.text[f->cutter.size] = 0;
    ((uint64_t (*)(void *, const void *, size_t))(X4P(SVL_X4_TEXT)))(out, f->cutter.text, f->cutter.size);
    memcpy(out + SVL_OUT_GZ_FILE, &none, 8);
    ((void (*)(void *))(X4P(SVL_X4_TEXT_END)))(out);
    memcpy(out + SVL_OUT_GZ_FILE, &gz, 8);
    const unsigned char *const tail = svl_string(out + SVL_OUT_TAIL, &size);
    return f->same && !out[SVL_OUT_FAILED] && svl_line_close(&f->line, tail, size);
}
/* In place of X4's writer job, with its record: the save's file when one is offered, else X4's own work. */
static __attribute__((noinline)) void svl_writer_job(void *record) {
    unsigned char *const out = record;
    svl_file *const f = InterlockedExchangePointer((void *volatile *)(void *)&svl_offered, NULL);
    const int open = f && svl_file_fits(out) ? svl_file_open(out) : 0;
    if (!open) {
        if (f) {
            f->job = -1;
            SetEvent(f->decided);
        }
        ((void (*)(void *))(X4P(SVL_X4_WRITER_JOB)))(out);
        if (f) {
            SetEvent(f->through);
        }
        return;
    }
    svl_file_begin(f, out);
    if (open < 0) {
        svl_line_fail(&f->line); /* X4's text is taken to its end all the same: its maker waits for room */
    }
    f->job = 1;
    SetEvent(f->decided);
    svl_file_text(f);
    f->saved = svl_file_finish(f) && svl_file_tail(f) && !f->torn;
    out[SVL_OUT_FAILED] |= (unsigned char)!f->saved;
    if (out[SVL_OUT_JOB_FILE]) {
        ((void (*)(void *))(X4P(SVL_X4_FILE_CLOSE)))(out);
    }
    SetEvent(f->through); /* the file is the saver's again */
}
