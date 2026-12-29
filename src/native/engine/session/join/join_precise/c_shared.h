/* Join precise, kept C part: X4's calls (the entries, the sites, the thunk slots) and the state. The hooks
 * count on X4's threads by Interlocked and the join (engine_save.h, joiner_load.h, admit.h, status.h,
 * join_lua.h) reads and sets the switches: C-owned during the transition. Included by
 * session/join/join_precise.h at this spot, and by join_precise/rust.h. */

/* ---- X4's calls ---- */

#define JOIN_FMT_ENTRY 0x13eb20u
/* The float conversion: the double sites do not reach it. Its callers are told apart by return address. */
#define JOIN_FMTF_ENTRY 0x137db0u
static const uint32_t join_fmtf_sites[] = {
        0x12f60du, 0x135fbau, 0x33fe13u, 0x3b59e3u, 0x3b5a49u, 0x3bf991u, 0x3bf9f0u,  0x3bfafcu, 0x48a44du,
        0x491ebdu, 0x492318u, 0x5a27dcu, 0x5a2c5cu, 0x5a323cu, 0x5a36bcu, 0x64bb55u,  0x683d05u, 0x6ac672u,
        0x6aca58u, 0x8d1d6au, 0x96450cu, 0xa67d6eu, 0xa67dd1u, 0xa67e35u, 0xcc1bcdu,  0xcc1c30u, 0xcc1c93u,
        0xcc340fu, 0xcc34a5u, 0xcc3544u, 0xe7d6a2u, 0xf4554eu, 0xf455afu, 0x11395f1u, 0x1235885u};
#define JOIN_FMTF_SITES (sizeof(join_fmtf_sites) / sizeof(join_fmtf_sites[0]))
#define JOIN_FMT_THUNK 112u
#define JOIN_PARSE_ENTRY 0x14c3090u
#define JOIN_PARSE_THUNK 1008u
static const uint32_t join_fmt_sites[] = {
        0x13839au, 0x13be6du, 0x3b5a1du, 0x3b5d3cu, 0x4cd892u,  0x64bb73u,  0x7b4618u, 0x7b4f83u, 0x7b58f3u,
        0x7b6260u, 0x8d1d99u, 0x9a10dau, 0x9e5d68u, 0xa0bc80u,  0xa0bcc3u,  0xa0bd06u, 0xa0bfbfu, 0xa0c002u,
        0xa0c045u, 0xa23c59u, 0xc3557au, 0xcc1cf6u, 0xcc1d59u,  0xcc1dbcu,  0xcc35e3u, 0xcc3682u, 0xcc3721u,
        0xccbd39u, 0xe30cb1u, 0xf4548cu, 0xf454edu, 0x12308bbu, 0x125f1e5u, 0x125f620u};
static const uint32_t join_parse_sites[] = {
        0x106d18u,  0x128a90u,  0x12fdadu,  0x376ba9u,  0x376e72u,  0x3f10c7u,  0x48ace4u,  0x48b6fcu,
        0x4cbb9bu,  0x4cbddbu,  0x5eab40u,  0x621af4u,  0x621b78u,  0x621c84u,  0x621d10u,  0x630d7au,
        0x64ad2bu,  0x64ada9u,  0x64afabu,  0x64b029u,  0x67da29u,  0x67e4cau,  0x69fc87u,  0x6a3c31u,
        0x6ad71bu,  0x6fc292u,  0x6fcd27u,  0x6fcdb8u,  0x726014u,  0x7286a4u,  0x7297e8u,  0x72ab86u,
        0x73d631u,  0x87a14du,  0x8d06a1u,  0x8d31d2u,  0x909afeu,  0x94e956u,  0x9be594u,  0x9be844u,
        0x9beaf4u,  0x9beda4u,  0x9bef74u,  0x9d1529u,  0x9e4894u,  0x9e5101u,  0xa07402u,  0xa07487u,
        0xa07508u,  0xa077f5u,  0xa0787au,  0xa078e2u,  0xa23797u,  0xa7a775u,  0xa7a7f0u,  0xa7aa0au,
        0xa7b579u,  0xa7b5f4u,  0xa7b820u,  0xa7c3c9u,  0xa7c444u,  0xa7c670u,  0xa7d1b9u,  0xa7d234u,
        0xa7d460u,  0xa7dfa9u,  0xa7e024u,  0xa7e244u,  0xd846b4u,  0xe2ff8cu,  0xe34264u,  0xee52d6u,
        0xef7645u,  0xf45846u,  0xf458c8u,  0x10dc1e6u, 0x10e0624u, 0x10e10e6u, 0x10e4005u, 0x10eae0eu,
        0x10ef151u, 0x10f3e6du, 0x10f40eau, 0x10fdf75u, 0x110c40eu, 0x11672bau, 0x12298cbu, 0x122f352u,
        0x1258286u};
#define JOIN_FMT_SITES (sizeof(join_fmt_sites) / sizeof(join_fmt_sites[0]))
#define JOIN_PARSE_SITES (sizeof(join_parse_sites) / sizeof(join_parse_sites[0]))

/* ---- State (the counters are interlocked, on X4's threads) ---- */

static int join_precise_on; /* native_gate_join_precise: both sides */
static volatile DWORD join_fmt_thread; /* the saver's thread while its join save runs, 0 otherwise */
static volatile LONG join_fmt_several; /* x4/save_lanes: helpers write for the saver, not counted */
static volatile LONG join_parse_on;
static volatile LONG64 join_fmt_calls, join_fmt_raised, join_parse_calls, join_parse_long, join_parse_exact,
        join_parse_far;
static int32_t join_fmt_original[JOIN_FMT_SITES], join_parse_original[JOIN_PARSE_SITES],
        join_fmt_patched[JOIN_FMT_SITES], join_parse_patched[JOIN_PARSE_SITES];
static unsigned char join_fmt_taken[JOIN_FMT_SITES], join_parse_taken[JOIN_PARSE_SITES];
static unsigned join_fmt_sites_on, join_parse_sites_on;
static int32_t join_fmtf_original[JOIN_FMTF_SITES], join_fmtf_patched[JOIN_FMTF_SITES];
static unsigned char join_fmtf_taken[JOIN_FMTF_SITES];
static unsigned join_fmtf_sites_on;
static volatile LONG64 join_fmtf_raised;
static volatile LONG64 join_fmt_none; /* numbers that were none, written as 0 */
static int join_fmt_stands; /* the hook is the session's: a save leaves it in */
static volatile LONG join_fmt_none_call; /* the last one's caller: its return address, from the image's start */
