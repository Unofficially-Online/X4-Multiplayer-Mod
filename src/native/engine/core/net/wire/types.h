/* Wire, part: the wire's size limits; it defines no variable and no function.
 * Included first by core/net/wire.h, and by wire/rust.h when the module is Rust.
 * Many files use these as array sizes. */
/* ---- Protocol 3 blobs and limits ---- */

/* One proposal per client and frame: 0..480 lowercase hex characters, whole bytes. Limits as in the relay. */
#define GATE_CLIENTS_MAX 8u
#define GATE_BLOB_HEX_MAX 480u
#define GATE_STATE_MAX 1024u /* NGSTATE with a maximal blob is at most 649 bytes */
#define GATE_PERMIT_MAX 8192u /* NGGO for eight maximal blobs is at most 3,912 bytes */
/* Protocol 4 (core/net/lookahead.h): the widest permit window in ticks; LOOKAHEAD_MAX in the relay. */
#define GATE_LOOKAHEAD_MAX 8u
/* Relay forwarding (adaptive.h): the widest window k+m on forwarded copies; the relay's FORWARD_MAX. */
#define GATE_FORWARD_MAX 32u
