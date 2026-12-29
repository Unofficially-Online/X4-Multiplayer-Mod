/* The CRC-32 of two texts end to end, from the CRC-32 of each and the second one's length. */
#pragma once

#define SVL_CRC_POLYNOMIAL 0xedb88320u /* reflected, as in session/join/deflate.h */
#define SVL_CRC_ONE 0x80000000u        /* x to the power 0 */
#define SVL_CRC_BYTE 0x00800000u       /* x to the power 8: one byte further */

/* a times b modulo the polynomial. */
static uint32_t svl_crc_product(uint32_t a, uint32_t b) {
    uint32_t sum = 0;
    for (uint32_t bit = SVL_CRC_ONE; bit; bit >>= 1) {
        if (a & bit) {
            sum ^= b;
        }
        b = b & 1u ? (b >> 1) ^ SVL_CRC_POLYNOMIAL : b >> 1;
    }
    return sum;
}
/* The CRC of a text with the CRC first, followed by one of `bytes` bytes with the CRC second. */
static uint32_t svl_crc_join(uint32_t first, uint32_t second, uint64_t bytes) {
    uint32_t shift = SVL_CRC_ONE, power = SVL_CRC_BYTE;
    for (; bytes; bytes >>= 1) {
        if (bytes & 1u) {
            shift = svl_crc_product(power, shift);
        }
        power = svl_crc_product(power, power);
    }
    return svl_crc_product(shift, first) ^ second;
}
