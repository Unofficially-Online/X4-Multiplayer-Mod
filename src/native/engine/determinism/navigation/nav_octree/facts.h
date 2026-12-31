/* Nav octrees, part: X4's functions, call sites and pinned blocks. */

#ifndef X4MP_RUST_NAV_OCTREE

/* X4's navigation octree cache (a global) and its functions. */
#define NOCT_CACHE X4_RVA_NAV_OCTREE_CACHE_INSTANCE
#define NOCT_POP 0x1092010u
#define NOCT_BUILD X4_RVA_NAV_OCTREE_CACHE_BUILD
#define NOCT_OCTREE 0x1094100u
#define NOCT_REQUEST 0x1092870u
#define NOCT_INVALIDATE 0x75b130u
#define NOCT_GET 0x1092300u
#define NOCT_TAKE_OUT X4_RVA_NAV_OCTREE_CACHE_TAKE_OUT
#define NOCT_EXISTING 0x1093e60u /* root-keyed octree already there (maps +0xa0/+0x120) */
#define NOCT_SLOT1 0x1095830u /* ObjectNavOctreeBuilder slot 1: collects children, transforms, parts */
#define NOCT_SLOT1_ENTRY 0x2c68f70u /* its vtable entry */
#define NOCT_PART_POSE 0x74ccb0u /* (component, part): the published part pose, else the part's own at +0xf0 */
#define NOCT_CHILD_PLACE 0x3dde10u /* (component, m, space, flag): the published place of a component in a space */
#define NOCT_LIVE_PLACE X4_RVA_COMPONENT_TRANSFORM_RELATIVE_TO /* (component, m, time, space, flag): the live one */
#define NOCT_LOOKUP 0x86fc70u /* object by ID, with a reference */
#define NOCT_APPEND X4_RVA_PTR_TRANSFORM_VECTOR_EMPLACE_REALLOCATE /* the parts vector's grow-and-append */
/* The call sites the stubs take over: the builder thread loop's two pops and build always; the rest with
 * 'deadline' or 'agreed', the requests and invalidations also for the snapshot. op: X4's call or jump. */
/* The object in the builder that collects, for our own builder and in X4's; another build has it elsewhere. */
#ifndef NOCT_B_OBJECT
#define NOCT_B_OBJECT 0x10
#define NOCT_B_OBJECT_READ X4_OFF_OBJECT_NAV_OCTREE_BUILDER_OBJECT
#endif
#define NOCT_SITES 19u
#define NOCT_BASE_SITES 3u
enum {
    NOCT_K_POP,
    NOCT_K_BUILD,
    NOCT_K_OCTREE,
    NOCT_K_REQUEST,
    NOCT_K_INVALIDATE,
    NOCT_K_GET,
    NOCT_K_EXISTING,
    NOCT_K_POSE,
    NOCT_K_PLACE
};
static const noct_site noct_sites[NOCT_SITES] = {
        {0x1092233u, NOCT_POP, 0xe8, NOCT_K_POP NOCT_PADS_ZERO},
        {0x1092265u, NOCT_POP, 0xe8, NOCT_K_POP NOCT_PADS_ZERO},
        {0x1092250u, NOCT_BUILD, 0xe8, NOCT_K_BUILD NOCT_PADS_ZERO},
        {0x1093308u, NOCT_OCTREE, 0xe8, NOCT_K_OCTREE NOCT_PADS_ZERO},
        {0x75b2cdu, NOCT_REQUEST, 0xe8, NOCT_K_REQUEST NOCT_PADS_ZERO},
        {X4_RVA_NAV_OCTREE_REQUEST_TAIL_REQUEST, NOCT_REQUEST, 0xe9, NOCT_K_REQUEST NOCT_PADS_ZERO},
        {0x1092462u, NOCT_REQUEST, 0xe8, NOCT_K_REQUEST NOCT_PADS_ZERO},
        {0x7450d3u, NOCT_INVALIDATE, 0xe8, NOCT_K_INVALIDATE NOCT_PADS_ZERO},
        {0x745255u, NOCT_INVALIDATE, 0xe8, NOCT_K_INVALIDATE NOCT_PADS_ZERO},
        {0x753510u, NOCT_INVALIDATE, 0xe8, NOCT_K_INVALIDATE NOCT_PADS_ZERO},
        {0x75b2f2u, NOCT_INVALIDATE, 0xe9, NOCT_K_INVALIDATE NOCT_PADS_ZERO},
        {0x784691u, NOCT_INVALIDATE, 0xe8, NOCT_K_INVALIDATE NOCT_PADS_ZERO},
        {0x446a8bu, NOCT_GET, 0xe8, NOCT_K_GET NOCT_PADS_ZERO},
        {0x53f129u, NOCT_GET, 0xe8, NOCT_K_GET NOCT_PADS_ZERO},
        {0x53fcfau, NOCT_GET, 0xe8, NOCT_K_GET NOCT_PADS_ZERO},
        {0x75b0dbu, NOCT_GET, 0xe8, NOCT_K_GET NOCT_PADS_ZERO},
        {0x10931c0u, NOCT_EXISTING, 0xe8, NOCT_K_EXISTING NOCT_PADS_ZERO},
        {0x1095cd6u, NOCT_PART_POSE, 0xe8, NOCT_K_POSE NOCT_PADS_ZERO},
        {0x1095a32u, NOCT_CHILD_PLACE, 0xe8, NOCT_K_PLACE NOCT_PADS_ZERO},
};
/* Pinned code blocks: these always; with 'deadline' or 'agreed' also noct_deadline_pins; with the snapshot
 * also noct_snapshot_pins. */
typedef struct {
    unsigned rva, size;
    const char *sha;
} noct_pin;
static const noct_pin noct_pins[] = {
        {0x1092190u, 0x10cu,
         "9bd4e758e141bbb73b5d6e5dfdf67226d0bf8f80b0045f8eebdc8c5c54b52183"}, /* the builder thread's loop */
        {0x1092010u, 0x17bu, "cd8718cb641be3f6eb18554fbd28865694d05e383e84695dc2eeaf2795f70951"}, /* pop */
        {0x1092870u, 0xaeu, "7d10ea937968d75b77512f627aaa1d3707e6440c8d1b956a632f642ba16b3cbd"}, /* request */
        {0x1093000u, 0x5cau, "3d5817331c409a6568c69db73b96bf19aef70d79d844a20aa48908f9a4c16f9c"}, /* build */
        {0x10922a0u, 0x5du,
         "ae205e6e042310c92045fdb331143f3b82528f61c49cc663c51a57882999b6e4"}}; /* invalidated-set swap */
static const noct_pin noct_deadline_pins[] = {
        {0x1092300u, 0x18au, "21f3a5bbc6d6735fb281b8aee969285b8d8d245f4c5350f922dc3f33ada30d48"}, /* lookup */
        {0x75b130u, 0x144u,
         "978c046cec382b2f6728b1b288fea58a2dd84fa96b043a2a1c0419cfa6fbd96b"}, /* invalidation */
        {0x75b280u, 0x77u,
         "6b767bfe0c4003fa1902a9f8798858e542d872dd34bceeb4be140d6054504b5d"}, /* creation request */
        {0x446a70u, 0x29u,
         "96c521c25c1b3f28cf1f6c464eff7749cfe2bacf64f8c8266787da0b7c462875"}, /* lookup caller */
        {0x75b090u, 0x7du,
         "4f22c3862459f99918ab5220e8c49ba339f508745efd6702350494a9473c9159"}, /* lookup caller (Positional slot 891) */
        {0x1094100u, 0x23fu,
         "0e6ad78fc8a3159dc99605c278c20e986b04c98b1ae35a5bad1f2f5338244769"}, /* NavOctreeBuilder: the new octree */
        {0x1093e60u, 0xc5u,
         "c97122725335701cc81e8cd337dedb74579196df88c03a3b7ea75f01a05c9cca"}, /* root-keyed octree lookup */
        {0x7450c3u, 0x15u,
         "319e20feccdc1a56fe75ff1b431e674e595f60f608ba439b391237901515a7de"}, /* invalidation call blocks */
        {0x745245u, 0x15u, "4d430e5265e716ba160b8d1b05d3246c626afdb3c855cad2cd3b65048ae3b22a"},
        {0x753500u, 0x15u, "f02cf2c9067105b708a3d4cc149c3c1d6b9c7e9d042cbc78a9f3191dbb17e483"},
        {0x784681u, 0x15u, "d213929185816c35b694d54780fee56eae32f7b2a7c8a8dddcaa6dacd7ab5de4"},
        {0x53f119u, 0x15u,
         "3c2fd150ef069c0d66218cb265a66c6bc2197fdbaa2cb5a4d44900bb1f8224a1"}, /* lookup call blocks */
        {0x53fceau, 0x15u, "059ef721a8d74f34492b9925ff0c226d3d94625fa630c4f4146f349bf448b7a4"}};
static const noct_pin noct_snapshot_pins[] = {
        {0x1095830u, 0xa30u,
         "4c166c7482ddfa39b21739ea01f2aaed242a5e0798824e8a29a224837d48a00e"}, /* builder slot 1 */
        {0x86fc70u, 0x90u,
         "38569f64a87057d7373b5a33becb7e7446bbcf021b192a22fc296fd4ee5a8576"}, /* object by ID */
        {0x85b760u, 0x295u,
         "6ff0046c237d6e37836a83475715bacd648c52e94f6862e869d5c03965703d90"}, /* parts grow-and-append */
        {0x1092300u, 0x18au,
         "21f3a5bbc6d6735fb281b8aee969285b8d8d245f4c5350f922dc3f33ada30d48"}, /* the request sites' blocks */
        {0x75b130u, 0x144u, "978c046cec382b2f6728b1b288fea58a2dd84fa96b043a2a1c0419cfa6fbd96b"},
        {0x75b280u, 0x77u, "6b767bfe0c4003fa1902a9f8798858e542d872dd34bceeb4be140d6054504b5d"},
        {0x7450c3u, 0x15u, "319e20feccdc1a56fe75ff1b431e674e595f60f608ba439b391237901515a7de"},
        {0x745245u, 0x15u, "4d430e5265e716ba160b8d1b05d3246c626afdb3c855cad2cd3b65048ae3b22a"},
        {0x753500u, 0x15u, "f02cf2c9067105b708a3d4cc149c3c1d6b9c7e9d042cbc78a9f3191dbb17e483"},
        {0x784681u, 0x15u, "d213929185816c35b694d54780fee56eae32f7b2a7c8a8dddcaa6dacd7ab5de4"}};
#endif

/* X4's functions as the stubs, the vtable entry and the snapshot call them. */
#ifndef X4MP_RUST_NAV_OCTREE /* Rust: the shell names the callback types of its state */
typedef uint64_t (*noct_pop_fn)(void *, uint8_t *);
typedef uint8_t (*noct_build_fn)(void *, uint64_t, uint32_t);
typedef void *(*noct_octree_fn)(void *);
typedef void (*noct_request_fn)(void *, uint64_t, uint32_t);
typedef void (*noct_invalidate_fn)(void *);
typedef void **(*noct_get_fn)(void *, void **, void *, uint32_t, uint32_t);
typedef void **(*noct_existing_fn)(void *, void **, void *, uint32_t);
typedef void (*noct_slot1_fn)(void *);
typedef void **(*noct_lookup_fn)(void **, uint64_t);
typedef void (*noct_append_fn)(void *, void *, void *, void *);
typedef void (*noct_take_fn)(void *, void *, uint64_t);
#endif
