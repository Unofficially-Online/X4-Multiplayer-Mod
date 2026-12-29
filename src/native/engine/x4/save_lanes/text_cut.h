/* X4's own text of a save, cut into blocks, and the marks in it that stand where a sector's text belongs.
 * The main thread writes a small element in place of each sector, so the line breaks and the parent's open
 * tag come out as X4 makes them; the mark goes with its own line break, a sector's text ends with one. The
 * text arrives in pieces of any size: a mark may lie in two of them. The blocks are counted from the end of
 * the mark before, so the cuts are the same however the text arrives. The tail begins at X4's signature
 * element: from there the text stays with the cutter, for X4 to sign. */
#pragma once

#define SVL_BLOCK (4u << 20) /* text in one block: part of the file's bytes, one number for every PC */
#define SVL_MARK "<x4mp-sector-" /* how a mark begins, as X4's text maker writes an element without content */
#define SVL_MARK_NAME "x4mp-sector-%03u"
#define SVL_MARK_HEAD (sizeof(SVL_MARK) - 1u)
#define SVL_MARK_BYTES (SVL_MARK_HEAD + 6u) /* whole: the beginning, three digits, "/>", the line break */
#define SVL_TAIL "<signature/>"
#define SVL_TAIL_BYTES (sizeof(SVL_TAIL) - 1u)
enum { SVL_FOUND_NONE = -1, SVL_FOUND_TAIL = -2 }; /* svl_cut_look, beside a mark's sector */
enum { SVL_TAIL_NEVER, SVL_TAIL_WANTED, SVL_TAIL_KEPT };

/* A part of the save, in the file's order: text (the taker frees it), or a sector's number (text NULL). */
typedef void (*svl_piece)(void *context, unsigned char *text, size_t size, unsigned sector);
typedef struct {
    unsigned char *text; /* behind the last piece; room for a block, a mark and an ending 0 */
    size_t size, known;  /* bytes in it; so many of them hold no mark for certain */
    size_t block;        /* SVL_BLOCK (tests take less) */
    unsigned marks;      /* that may still come: behind the last one nothing is looked at any more */
    int tail;            /* SVL_TAIL_: not looked for, looked for, or found (text begins with it) */
    int failed;          /* no memory; a tail longer than a block */
    svl_piece piece;
    void *context;
} svl_cutter;

static int svl_cut_open(svl_cutter *c, unsigned marks, size_t block, svl_piece piece, void *context) {
    memset(c, 0, sizeof(*c));
    c->marks = marks;
    c->block = block;
    c->piece = piece;
    c->context = context;
    c->text = malloc(block + SVL_MARK_BYTES + 1u);
    c->failed = !c->text;
    return !c->failed;
}
/* The sector a mark names; -1 when the SVL_MARK_BYTES bytes are none. */
static int svl_cut_sector(const unsigned char *text) {
    const unsigned char *const digit = text + SVL_MARK_HEAD;
    int sector = 0;
    if (memcmp(text, SVL_MARK, SVL_MARK_HEAD) || memcmp(digit + 3, "/>\n", 3)) {
        return -1;
    }
    for (unsigned i = 0; i < 3u; i++) {
        if (digit[i] < '0' || digit[i] > '9') {
            return -1;
        }
        sector = sector * 10 + (digit[i] - '0');
    }
    return sector;
}
static int svl_cut_may_be(const unsigned char *text, size_t size, const char *word, size_t length) {
    return !memcmp(text, word, size < length ? size : length);
}
/* Where the first mark or tail stands (*found: the mark's sector, or SVL_FOUND_TAIL), or the first place at
 * which one may still begin (SVL_FOUND_NONE). */
static size_t svl_cut_look(const unsigned char *text, size_t size, int *found) {
    *found = SVL_FOUND_NONE;
    for (size_t at = 0; at < size; at++) {
        const unsigned char *const next = memchr(text + at, '<', size - at);
        if (!next) {
            return size;
        }
        at = (size_t)(next - text);
        const size_t left = size - at;
        if (left >= SVL_TAIL_BYTES && !memcmp(next, SVL_TAIL, SVL_TAIL_BYTES)) {
            *found = SVL_FOUND_TAIL;
            return at;
        }
        if (left >= SVL_MARK_BYTES) {
            *found = svl_cut_sector(next);
            if (*found >= 0) {
                return at;
            }
        } else if (svl_cut_may_be(next, left, SVL_MARK, SVL_MARK_HEAD) ||
                   svl_cut_may_be(next, left, SVL_TAIL, SVL_TAIL_BYTES)) {
            return at;
        }
    }
    return size;
}
/* The first `bytes` bytes go out as a piece, `skip` more are left out, the rest begins the next piece. */
static void svl_cut_give(svl_cutter *c, size_t bytes, size_t skip) {
    const size_t rest = c->size - bytes - skip;
    const int small = bytes < c->block / 2u; /* before a mark: in room of its own size, for many wait */
    if (bytes) {
        const size_t room = small ? bytes : c->block + SVL_MARK_BYTES + 1u;
        unsigned char *const text = c->text, *const more = malloc(room);
        if (!more) {
            c->failed = 1;
            return;
        }
        if (small) {
            memcpy(more, text, bytes);
            memmove(text, text + bytes + skip, rest);
        } else {
            memcpy(more, text + bytes + skip, rest);
            c->text = more;
        }
        c->piece(c->context, small ? more : text, bytes, 0);
    } else {
        memmove(c->text, c->text + skip, rest);
    }
    c->size = rest;
    c->known = c->known > bytes + skip ? c->known - bytes - skip : 0;
}
static void svl_cut_blocks(svl_cutter *c) {
    while (c->known >= c->block && !c->failed) {
        svl_cut_give(c, c->block, 0);
    }
}
static void svl_cut_scan(svl_cutter *c) {
    int found = 0;
    while ((c->marks || c->tail == SVL_TAIL_WANTED) && found != SVL_FOUND_NONE && !c->failed) {
        c->known += svl_cut_look(c->text + c->known, c->size - c->known, &found);
        svl_cut_blocks(c);
        if (found == SVL_FOUND_NONE || c->failed) {
            return;
        }
        svl_cut_give(c, c->known, found == SVL_FOUND_TAIL ? 0 : SVL_MARK_BYTES);
        if (found == SVL_FOUND_TAIL) {
            c->tail = SVL_TAIL_KEPT;
            return;
        }
        c->failed |= !c->marks;
        c->marks -= !!c->marks;
        c->piece(c->context, NULL, 0, (unsigned)found);
    }
    if (c->tail != SVL_TAIL_KEPT) {
        c->known = c->size;
        svl_cut_blocks(c);
    }
}
/* More text: every piece that is whole now goes out. */
static void svl_cut_feed(svl_cutter *c, const unsigned char *more, size_t size) {
    while (size && !c->failed) {
        const size_t room = c->block + SVL_MARK_BYTES - c->size, n = size < room ? size : room;
        c->failed = !room;
        memcpy(c->text + c->size, more, n);
        c->size += n;
        more += n;
        size -= n;
        if (c->tail != SVL_TAIL_KEPT) {
            svl_cut_scan(c);
        }
    }
}
/* The text is at its end: what is left goes out, but for a tail, which stays in text (its marks are the
 * caller's to count: svl_cut_whole). 1 when all was met. */
static int svl_cut_end(svl_cutter *c) {
    if (c->tail == SVL_TAIL_KEPT) {
        return !c->failed;
    }
    c->known = c->size;
    svl_cut_blocks(c);
    if (c->size && !c->failed) {
        c->piece(c->context, c->text, c->size, 0);
    } else {
        free(c->text);
    }
    c->text = NULL;
    c->size = c->known = 0;
    return !c->marks && c->tail == SVL_TAIL_NEVER && !c->failed;
}
/* The end of a save's own text: its tail was met, and every mark but `never`, which was not written. */
static int svl_cut_whole(svl_cutter *c, unsigned never) {
    return svl_cut_end(c) && c->tail == SVL_TAIL_KEPT && c->marks == never;
}
