/* Deflate, limits and the output record: the C module and its Rust form (session/join/deflate.h) share them;
 * the join's writer, the periodic save and the tests use them. */
#define GZD_WINDOW 32768u
#define GZD_HASH_BITS 16u
#define GZD_CHAIN 64u /* chain positions tried at most (a quarter after a match of GZD_GOOD) */
#define GZD_NICE 128u /* a match this long ends the search */
#define GZD_LAZY 16u /* a match this long is taken without looking at the next position */
#define GZD_GOOD 8u
#define GZD_MIN 4u
#define GZD_MAX 258u
#define GZD_BLOCK_SYMS 32768u
#define GZD_THREADS_MAX 16u
typedef struct {
    unsigned char *data;
    size_t size, cap;
    uint64_t bits;
    unsigned nbits;
    int failed;
    unsigned depth; /* chain positions tried at most, set before the first chunk; 0: GZD_CHAIN */
    unsigned pad;
} gzd_out;
/* The code-length code's order (the tests' reader uses it too). */
static const uint8_t gzd_cl_order[19] = {16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15};
