/* Deflate: our own gzip writer, which compresses a save on several threads off the step.
 * X4 compresses its save on the main thread, which held every client for seconds at a join save.
 * Use gzd_gzip on a save X4 wrote uncompressed; the bytes depend on the input alone, not on the threads.
 * Turn on: no switch of its own. The join save uses it while native_gate_join_save_level is unset (default);
 * periodic saves use it with native_gate_save_gzip (off by default).
 * History: docs/native/history/deflate.md */

#ifndef X4MP_RUST_DEFLATE /* the C module; Rust: src/native/rust/engine */
#pragma once
#include <stdint.h>
#include <stdlib.h>
#include <string.h>
/* How it works.
 * The input is cut into chunks, and each chunk is compressed on its own with its own window and blocks.
 * A chunk other than the last ends on an empty stored block, so the chunks put end to end are one stream.
 * Matches are found through hash chains with zlib's lazy step; each block gets its own Huffman codes.
 * The CRC-32 of the whole input runs beside the workers. */

/* Entry points.
 *   gzd_gzip(in, n, threads, out)   session/join/join.h join_save_gzip, on the join's writer thread; also
 *                                   session/periodic_save.h through join_save_gzip, on its writer thread
 *   gzd_crc(crc, p, n)              session/join/tests/test_deflate.h checks the trailer with it
 *   gzd_chunk_bytes                 tests make the chunks small */

/* Switches and status: none of its own (see Turn on). */

/* ---- Limits ---- */

#include "session/join/deflate/types.h"
static size_t gzd_chunk_bytes = (size_t)4u << 20; /* tests make it small */

/* ---- Bit writer ---- */

static int gzd_reserve(gzd_out *o, size_t more) {
    if (o->failed) {
        return 0;
    }
    if (o->size + more + 16u <= o->cap) {
        return 1;
    }
    size_t cap = o->cap ? o->cap : 65536u;
    while (cap < o->size + more + 16u) {
        cap *= 2u;
    }
    unsigned char *p = realloc(o->data, cap);
    if (!p) {
        o->failed = 1;
        return 0;
    }
    o->data = p;
    o->cap = cap;
    return 1;
}
/* count <= 32 bits, LSB first; the caller reserved room */
static inline void gzd_bits(gzd_out *o, uint32_t value, unsigned count) {
    o->bits |= (uint64_t)value << o->nbits;
    o->nbits += count;
    if (o->nbits >= 32u) {
        uint32_t w = (uint32_t)o->bits;
        memcpy(o->data + o->size, &w, 4);
        o->size += 4u;
        o->bits >>= 32;
        o->nbits -= 32u;
    }
}
static void gzd_align(gzd_out *o) {
    while (o->nbits) {
        o->data[o->size++] = (unsigned char)o->bits;
        o->bits >>= 8;
        o->nbits = o->nbits > 8u ? o->nbits - 8u : 0u;
    }
    o->bits = 0;
}

/* ---- Huffman codes ---- */

/* Code lengths at most limit: when the tree is deeper the counts are halved and the tree built again. */
static void gzd_lengths(const uint32_t *freq, unsigned n, unsigned limit, uint8_t *len) {
    uint32_t f[288];
    unsigned used = 0, last = n;
    for (unsigned i = 0; i < n; i++) {
        f[i] = freq[i];
        len[i] = 0;
        if (f[i]) {
            used++;
            last = i;
        }
    }
    if (used < 2) { /* none or one: two codes of length 1 */
        const unsigned a = last < n ? last : 0u, b = a ? 0u : 1u;
        len[a] = len[b] = 1;
        return;
    }
    for (;;) {
        uint32_t w[2 * 288];
        unsigned parent[2 * 288], depth[2 * 288], sym[288], heap[288], m = 0, hn = 0;
        for (unsigned i = 0; i < n; i++) {
            if (f[i]) {
                sym[m] = i;
                w[m] = f[i];
                m++;
            }
        }
        for (unsigned i = 0; i < m; i++) { /* a min-heap of node indices by weight */
            unsigned at = hn++;
            heap[at] = i;
            while (at && w[heap[(at - 1) / 2]] > w[heap[at]]) {
                unsigned up = (at - 1) / 2, t = heap[up];
                heap[up] = heap[at];
                heap[at] = t;
                at = up;
            }
        }
        unsigned next = m;
        while (hn > 1) {
            unsigned pick[2];
            for (unsigned k = 0; k < 2; k++) {
                pick[k] = heap[0];
                heap[0] = heap[--hn];
                for (unsigned at = 0;;) {
                    unsigned l = 2 * at + 1, r = l + 1, s = at;
                    if (l < hn && w[heap[l]] < w[heap[s]]) {
                        s = l;
                    }
                    if (r < hn && w[heap[r]] < w[heap[s]]) {
                        s = r;
                    }
                    if (s == at) {
                        break;
                    }
                    unsigned t = heap[s];
                    heap[s] = heap[at];
                    heap[at] = t;
                    at = s;
                }
            }
            w[next] = w[pick[0]] + w[pick[1]];
            parent[pick[0]] = parent[pick[1]] = next;
            unsigned at = hn++;
            heap[at] = next;
            while (at && w[heap[(at - 1) / 2]] > w[heap[at]]) {
                unsigned up = (at - 1) / 2, t = heap[up];
                heap[up] = heap[at];
                heap[at] = t;
                at = up;
            }
            next++;
        }
        const unsigned root = next - 1;
        unsigned deepest = 0;
        depth[root] = 0;
        for (unsigned i = root; i-- > 0;) {
            depth[i] = depth[parent[i]] + 1u; /* a parent is made after its children */
        }
        for (unsigned i = 0; i < m; i++) {
            if (depth[i] > deepest) {
                deepest = depth[i];
            }
        }
        if (deepest <= limit) {
            for (unsigned i = 0; i < m; i++) {
                len[sym[i]] = (uint8_t)depth[i];
            }
            return;
        }
        for (unsigned i = 0; i < n; i++) {
            if (f[i]) {
                f[i] = (f[i] + 1u) >> 1;
            }
        }
    }
}
static void gzd_codes(const uint8_t *len, unsigned n, uint16_t *code) {
    unsigned count[16] = {0}, next[16] = {0}, c = 0;
    for (unsigned i = 0; i < n; i++) {
        count[len[i]]++;
    }
    count[0] = 0;
    for (unsigned bits = 1; bits < 16; bits++) {
        c = (c + count[bits - 1]) << 1;
        next[bits] = c;
    }
    for (unsigned i = 0; i < n; i++) {
        code[i] = 0;
        if (!len[i]) {
            continue;
        }
        unsigned v = next[len[i]]++, r = 0;
        for (unsigned b = 0; b < len[i]; b++) {
            r = (r << 1) | (v & 1u);
            v >>= 1;
        }
        code[i] = (uint16_t)r;
    }
}

/* ---- Length and distance symbols ---- */

static inline unsigned gzd_top_bit(uint32_t x) {
    return 31u - (unsigned)__builtin_clz(x);
}
static inline void gzd_len_sym(unsigned length, unsigned *code, unsigned *extra, unsigned *bits) {
    const unsigned y = length - 3u;
    if (length == 258u) {
        *code = 285u;
        *extra = 0;
        *bits = 0;
        return;
    }
    if (y < 8u) {
        *code = 257u + y;
        *extra = 0;
        *bits = 0;
        return;
    }
    const unsigned nb = gzd_top_bit(y), sub = (y >> (nb - 2u)) & 3u;
    *code = 257u + 4u * (nb - 1u) + sub;
    *bits = nb - 2u;
    *extra = y - ((4u | sub) << (nb - 2u));
}
static inline void gzd_dist_sym(unsigned dist, unsigned *code, unsigned *extra, unsigned *bits) {
    const unsigned x = dist - 1u;
    if (x < 4u) {
        *code = x;
        *extra = 0;
        *bits = 0;
        return;
    }
    const unsigned nb = gzd_top_bit(x), odd = (x >> (nb - 1u)) & 1u;
    *code = 2u * nb + odd;
    *bits = nb - 1u;
    *extra = x - ((2u | odd) << (nb - 1u));
}

/* ---- One block ---- */

/* The symbols: sl a literal byte, or a match length when sd, its distance, is not 0. */
static int gzd_block(gzd_out *o, const uint16_t *sl, const uint16_t *sd, unsigned ns, int final) {
    uint32_t fl[286] = {0}, fd[30] = {0}, fc[19] = {0};
    uint8_t ll[286], ld[30], lc[19], all[286 + 30], rs[286 + 30], rx[286 + 30];
    uint16_t cl[286], cd[30], cc[19];
    unsigned c, e, b;
    for (unsigned i = 0; i < ns; i++) {
        if (!sd[i]) {
            fl[sl[i]]++;
            continue;
        }
        gzd_len_sym(sl[i], &c, &e, &b);
        fl[c]++;
        gzd_dist_sym(sd[i], &c, &e, &b);
        fd[c]++;
    }
    fl[256] = 1;
    gzd_lengths(fl, 286, 15, ll);
    gzd_lengths(fd, 30, 15, ld);
    unsigned hlit = 286, hdist = 30, hclen = 19, total, nr = 0;
    while (hlit > 257u && !ll[hlit - 1]) {
        hlit--;
    }
    while (hdist > 1u && !ld[hdist - 1]) {
        hdist--;
    }
    memcpy(all, ll, hlit);
    memcpy(all + hlit, ld, hdist);
    total = hlit + hdist;
    for (unsigned i = 0;
         i < total;) { /* the code lengths, run-length coded (16: the last length 3..6 times, 17/18: zeros) */
        const uint8_t v = all[i];
        unsigned run = 1;
        while (i + run < total && all[i + run] == v) {
            run++;
        }
        i += run;
        if (!v) {
            while (run >= 11u) {
                unsigned r = run < 138u ? run : 138u;
                rs[nr] = 18;
                rx[nr++] = (uint8_t)(r - 11u);
                run -= r;
            }
            if (run >= 3u) {
                rs[nr] = 17;
                rx[nr++] = (uint8_t)(run - 3u);
                run = 0;
            }
            while (run) {
                rs[nr] = 0;
                rx[nr++] = 0;
                run--;
            }
        } else {
            rs[nr] = v;
            rx[nr++] = 0;
            run--;
            while (run >= 3u) {
                unsigned r = run < 6u ? run : 6u;
                rs[nr] = 16;
                rx[nr++] = (uint8_t)(r - 3u);
                run -= r;
            }
            while (run) {
                rs[nr] = v;
                rx[nr++] = 0;
                run--;
            }
        }
    }
    for (unsigned i = 0; i < nr; i++) {
        fc[rs[i]]++;
    }
    gzd_lengths(fc, 19, 7, lc);
    while (hclen > 4u && !lc[gzd_cl_order[hclen - 1]]) {
        hclen--;
    }
    gzd_codes(ll, 286, cl);
    gzd_codes(ld, 30, cd);
    gzd_codes(lc, 19, cc);
    if (!gzd_reserve(o, (size_t)ns * 6u + 1024u)) {
        return 0;
    }
    gzd_bits(o, final ? 1u : 0u, 1);
    gzd_bits(o, 2u, 2);
    gzd_bits(o, hlit - 257u, 5);
    gzd_bits(o, hdist - 1u, 5);
    gzd_bits(o, hclen - 4u, 4);
    for (unsigned k = 0; k < hclen; k++) {
        gzd_bits(o, lc[gzd_cl_order[k]], 3);
    }
    for (unsigned i = 0; i < nr; i++) {
        gzd_bits(o, cc[rs[i]], lc[rs[i]]);
        if (rs[i] == 16) {
            gzd_bits(o, rx[i], 2);
        } else if (rs[i] == 17) {
            gzd_bits(o, rx[i], 3);
        } else if (rs[i] == 18) {
            gzd_bits(o, rx[i], 7);
        }
    }
    for (unsigned i = 0; i < ns; i++) {
        if (!sd[i]) {
            gzd_bits(o, cl[sl[i]], ll[sl[i]]);
            continue;
        }
        gzd_len_sym(sl[i], &c, &e, &b);
        gzd_bits(o, cl[c], ll[c]);
        if (b) {
            gzd_bits(o, e, b);
        }
        gzd_dist_sym(sd[i], &c, &e, &b);
        gzd_bits(o, cd[c], ld[c]);
        if (b) {
            gzd_bits(o, e, b);
        }
    }
    gzd_bits(o, cl[256], ll[256]);
    return 1;
}

/* ---- One chunk: LZ77 over in[0..n), its own window ---- */

static inline uint32_t gzd_hash(const unsigned char *p) {
    uint32_t v;
    memcpy(&v, p, 4);
    return (v * 2654435761u) >> (32u - GZD_HASH_BITS);
}
static inline unsigned gzd_match(const unsigned char *a, const unsigned char *b, unsigned limit) {
    unsigned l = 0;
    while (l + 8u <= limit) {
        uint64_t x, y;
        memcpy(&x, a + l, 8);
        memcpy(&y, b + l, 8);
        if (x != y) {
            return l + ((unsigned)__builtin_ctzll(x ^ y) >> 3);
        }
        l += 8u;
    }
    while (l < limit && a[l] == b[l]) {
        l++;
    }
    return l;
}
static inline void gzd_insert(const unsigned char *in, size_t k, uint32_t *head, uint32_t *prev) {
    const uint32_t h = gzd_hash(in + k);
    prev[k & (GZD_WINDOW - 1u)] = head[h];
    head[h] = (uint32_t)k + 1u;
}
/* The longest earlier match for position i (inserted into the chains here), at most `chain` tried; one longer
 * than
 * `beat` only. */
static inline unsigned gzd_find(const unsigned char *in, size_t n, size_t i, uint32_t *head, uint32_t *prev,
                                unsigned chain, unsigned beat, unsigned *dist) {
    const uint32_t h = gzd_hash(in + i);
    uint32_t cand = head[h];
    prev[i & (GZD_WINDOW - 1u)] = cand;
    head[h] = (uint32_t)i + 1u;
    const unsigned limit = n - i < GZD_MAX ? (unsigned)(n - i) : GZD_MAX;
    unsigned best = beat;
    *dist = 0;
    if (best >= limit) {
        return 0;
    }
    for (; cand && chain; chain--) {
        const size_t p = cand - 1u;
        if (p >= i || i - p >= GZD_WINDOW) {
            break;
        }
        if (in[p + best] == in[i + best]) {
            const unsigned l = gzd_match(in + p, in + i, limit);
            if (l > best) {
                best = l;
                *dist = (unsigned)(i - p);
                if (l >= GZD_NICE || l == limit) {
                    break;
                }
            }
        }
        cand = prev[p & (GZD_WINDOW - 1u)];
    }
    return *dist ? best : 0;
}
/* One step of lazy matching: a match found at i is held while the match at i+1 is looked up; a longer one
 * there makes i
 * a literal (zlib's order of choices). */
static int gzd_chunk(const unsigned char *in, size_t n, int final, gzd_out *o) {
    uint32_t *head = calloc((size_t)1u << GZD_HASH_BITS, 4), *prev = calloc(GZD_WINDOW, 4);
    uint16_t *sl = malloc(GZD_BLOCK_SYMS * 2u), *sd = malloc(GZD_BLOCK_SYMS * 2u);
    int ok = head && prev && sl && sd, held = 0;
    const unsigned chain = o->depth ? o->depth : GZD_CHAIN;
    unsigned ns = 0, held_len = 0, held_dist = 0;
    size_t i = 0;
    while (ok && i < n) {
        unsigned len = 0, dist = 0;
        if (i + GZD_MIN <= n) {
            if (held && held_len >= GZD_LAZY) {
                gzd_insert(in, i, head, prev); /* long enough: no search at i */
            } else {
                len = gzd_find(in, n, i, head, prev,
                               held && held_len >= GZD_GOOD ? chain / 4u : chain,
                               held && held_len >= GZD_MIN ? held_len : GZD_MIN - 1u, &dist);
            }
        }
        if (held && held_len >= GZD_MIN && len <= held_len) { /* the match held at i-1 */
            sl[ns] = (uint16_t)held_len;
            sd[ns] = (uint16_t)held_dist;
            ns++;
            const size_t end = i - 1u + held_len;
            for (size_t k = i + 1u; k < end && k + GZD_MIN <= n; k++) {
                gzd_insert(in, k, head, prev);
            }
            i = end;
            held = 0;
        } else {
            if (held) {
                sl[ns] = in[i - 1u];
                sd[ns] = 0;
                ns++;
            } /* i-1 a literal */
            held = 1;
            held_len = len;
            held_dist = dist;
            i++;
        }
        if (ns == GZD_BLOCK_SYMS) {
            ok = gzd_block(o, sl, sd, ns, 0);
            ns = 0;
        }
    }
    if (ok && held) { /* the last byte (no match of four bytes starts there) */
        sl[ns] = in[n - 1u];
        sd[ns] = 0;
        ns++;
        if (ns == GZD_BLOCK_SYMS) {
            ok = gzd_block(o, sl, sd, ns, 0);
            ns = 0;
        }
    }
    if (ok && (ns || final)) {
        ok = gzd_block(o, sl, sd, ns, final);
    }
    if (ok && !final) { /* an empty stored block: the chunk ends on a byte */
        ok = gzd_reserve(o, 16);
        if (ok) {
            gzd_bits(o, 0, 3);
            gzd_align(o);
            memcpy(o->data + o->size, "\x00\x00\xff\xff", 4);
            o->size += 4u;
        }
    }
    if (ok && final) {
        ok = gzd_reserve(o, 16);
        if (ok) {
            gzd_align(o);
        }
    }
    free(head);
    free(prev);
    free(sl);
    free(sd);
    return ok && !o->failed;
}

/* ---- CRC-32 (the gzip trailer), eight bytes a step ---- */

static uint32_t gzd_crc_table[8][256];
static volatile long gzd_crc_ready;
static void gzd_crc_init(void) {
    if (gzd_crc_ready) {
        return;
    }
    for (uint32_t i = 0; i < 256; i++) {
        uint32_t c = i;
        for (int k = 0; k < 8; k++) {
            c = c & 1u ? (c >> 1) ^ 0xedb88320u : c >> 1;
        }
        gzd_crc_table[0][i] = c;
    }
    for (uint32_t i = 0; i < 256; i++) {
        for (int t = 1; t < 8; t++) {
            gzd_crc_table[t][i] =
                    (gzd_crc_table[t - 1][i] >> 8) ^ gzd_crc_table[0][gzd_crc_table[t - 1][i] & 0xffu];
        }
    }
    gzd_crc_ready = 1;
}
static uint32_t gzd_crc(uint32_t crc, const unsigned char *p, size_t n) {
    crc = ~crc;
    while (n >= 8u) {
        uint32_t a, b;
        memcpy(&a, p, 4);
        memcpy(&b, p + 4, 4);
        a ^= crc;
        crc = gzd_crc_table[7][a & 0xffu] ^ gzd_crc_table[6][(a >> 8) & 0xffu] ^
              gzd_crc_table[5][(a >> 16) & 0xffu] ^ gzd_crc_table[4][a >> 24] ^ gzd_crc_table[3][b & 0xffu] ^
              gzd_crc_table[2][(b >> 8) & 0xffu] ^ gzd_crc_table[1][(b >> 16) & 0xffu] ^
              gzd_crc_table[0][b >> 24];
        p += 8;
        n -= 8u;
    }
    while (n--) {
        crc = (crc >> 8) ^ gzd_crc_table[0][(crc ^ *p++) & 0xffu];
    }
    return ~crc;
}

#include "session/join/deflate/c_kept.h"
#ifdef X4MP_RUST_SHELL_CHECK
#include "session/join/deflate/rust_check.h"
#endif
#else
#include "session/join/deflate/rust.h"
#endif
