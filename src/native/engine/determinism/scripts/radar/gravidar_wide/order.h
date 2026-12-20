/* Gravidar wide, part: 'sort', the portable order of a sector entry's zone groups. */

/* 'sort': the zone groups of every sector entry in portable order for the gated
 * pass, the address order back after it. Keys (determinism/creation/world_identity.h order):
 * saved ID < created ID < runtime ID of a zone with neither (counted unnamed;
 * runtime IDs keep the clients' creation order). */
#include "determinism/scripts/radar/gravidar_wide/c_shared_order.h"
static uint64_t gwide_qpc(void) {
    LARGE_INTEGER now;
    QueryPerformanceCounter(&now);
    return (uint64_t)now.QuadPart;
}
static uint64_t gwide_qpc_us(uint64_t ticks) {
    static LARGE_INTEGER f;
    if (!f.QuadPart) {
        QueryPerformanceFrequency(&f);
    }
    double us = f.QuadPart > 0 ? (double)ticks * 1000000.0 / (double)f.QuadPart : 0;
    return us >= 1.8e19 ? UINT64_MAX : (uint64_t)us;
}
static uint64_t gwide_zones_hash(const unsigned char *groups, unsigned n) {
    uint64_t hash = 0xcbf29ce484222325ULL;
    for (unsigned i = 0; i < n; i++) {
        uintptr_t zone;
        memcpy(&zone, groups + (size_t)i * GWIDE_GROUP, 8);
        hash = (hash ^ zone) * 0x100000001b3ULL;
    }
    return hash;
}
static int gwide_before(unsigned a, unsigned b) {
    return gwide_classes[a] != gwide_classes[b] ? gwide_classes[a] < gwide_classes[b]
                                                : gwide_keys[a] < gwide_keys[b];
}
/* Stable sort of perm[0..n) by gwide_before (perm[new] = old): insertion sort for small sectors,
 * bottom-up iterative merge sort with static scratch for larger ones (O(N log N), zero heap alloc). */
static void gwide_sort_perm(uint32_t *perm, unsigned n) {
    static uint32_t tmp[GWIDE_SORT_SCRATCH];
    if (n <= 24u) {
        for (unsigned i = 1; i < n; i++) {
            uint32_t v = perm[i];
            unsigned j = i;
            while (j && gwide_before(v, perm[j - 1])) {
                perm[j] = perm[j - 1];
                --j;
            }
            perm[j] = v;
        }
        return;
    }
    /* Insertion-sort runs of 16, then iteratively merge runs bottom-up. */
    const unsigned run = 16u;
    for (unsigned base = 0; base < n; base += run) {
        unsigned end = base + run < n ? base + run : n;
        for (unsigned i = base + 1; i < end; i++) {
            uint32_t v = perm[i];
            unsigned j = i;
            while (j > base && gwide_before(v, perm[j - 1])) {
                perm[j] = perm[j - 1];
                --j;
            }
            perm[j] = v;
        }
    }
    uint32_t *src = perm, *dst = tmp;
    for (unsigned width = run; width < n; width <<= 1) {
        for (unsigned left = 0; left < n; left += width << 1) {
            unsigned mid = left + width;
            if (mid >= n) {
                memcpy(dst + left, src + left, (size_t)(n - left) * sizeof(uint32_t));
                break;
            }
            unsigned right = mid + width < n ? mid + width : n;
            if (!gwide_before(src[mid], src[mid - 1])) {
                memcpy(dst + left, src + left, (size_t)(right - left) * sizeof(uint32_t));
                continue;
            }
            unsigned i = left, j = mid, k = left;
            while (i < mid && j < right) {
                if (gwide_before(src[j], src[i])) {
                    dst[k++] = src[j++];
                } else {
                    dst[k++] = src[i++];
                }
            }
            if (i < mid) {
                memcpy(dst + k, src + i, (size_t)(mid - i) * sizeof(uint32_t));
            } else if (j < right) {
                memcpy(dst + k, src + j, (size_t)(right - j) * sizeof(uint32_t));
            }
        }
        uint32_t *swap = src;
        src = dst;
        dst = swap;
    }
    if (src != perm) {
        memcpy(perm, src, (size_t)n * sizeof(uint32_t));
    }
}
/* Neighbour index lists (+0x38, u64 group indices): every index through map. 0 on a bad list. */
static int gwide_remap(unsigned char *groups, unsigned n, const uint32_t *map) {
    for (unsigned i = 0; i < n; i++) {
        uintptr_t list[2];
        if (!gwide_vector(groups + (size_t)i * GWIDE_GROUP + 0x38, 8, GWIDE_SORT_SCRATCH, list)) {
            return 0;
        }
        for (uint64_t *at = (uint64_t *)list[0]; at < (uint64_t *)list[1]; at++) {
            if (*at >= n) {
                return 0;
            }
            *at = map[*at];
        }
    }
    return 1;
}
