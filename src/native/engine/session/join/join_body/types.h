/* session/join/join_body.h's constants (also the tests' and the Rust module's). */
#define JOIN_BODY_RECORD 0x260u /* U::Destructible: three XPhys records */
#define JOIN_BODY_RECORDS 3u /* its two bodies, and the field that finds ships beside it (a dock's) */
#define JOIN_BODY_MADE 2u /* the first two: X4 makes them together, their numbers have a route of their own */
#define JOIN_BODY_MOTION_BYTES 92u
#define JOIN_BODY_SENSOR (1u << 24) /* in a record's flags, whose fourth byte X4 leaves alone */
