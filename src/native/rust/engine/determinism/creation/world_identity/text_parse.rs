//! A saved ID from the save's text (C's world_identity_parse): only the canonical `[0xHEX]` form is accepted;
//! X4 importing another form fails closed.
use x4::Address;

/// X4's string record: 16 bytes of inline text or the text's address, then its length and its capacity.
const STRING_BYTES: usize = 32;
/// The length's offset in the string record.
const LENGTH_AT: usize = 16;
/// The capacity's offset in the string record.
const CAPACITY_AT: usize = 24;
/// From this capacity on the text lives in its own block, not inline.
const INLINE_BELOW: u64 = 16;
/// The shortest text: `[0x`, one digit, `]`.
const SHORTEST: u64 = 5;
/// The longest text: `[0x`, 16 digits, `]`.
const LONGEST: u64 = 20;
/// Bytes the text is read into: the longest text and its terminating 0.
const TEXT_BYTES: usize = 21;

/// The 8 bytes at `at` of the string record as a number.
fn word(storage: &[u8; STRING_BYTES], at: usize) -> u64 {
    let mut bytes = [0u8; 8];
    bytes.copy_from_slice(&storage[at..at + 8]);
    u64::from_le_bytes(bytes)
}

/// The saved ID of X4's string at `source`; None for an unreadable string, another form, or 0.
pub fn parse(source: Address) -> Option<u64> {
    let mut storage = [0u8; STRING_BYTES];
    if !source.read_into(&mut storage) {
        return None;
    }
    let length = word(&storage, LENGTH_AT);
    let capacity = word(&storage, CAPACITY_AT);
    if !(SHORTEST..=LONGEST).contains(&length) || capacity < length {
        return None;
    }
    let length = length as usize;
    let mut text = [0u8; TEXT_BYTES];
    let slice: &[u8] = if capacity < INLINE_BELOW {
        // Inline MSVC SSO string: all `length + 1` bytes (including NUL) are already in `storage[..16]`.
        &storage[..=length]
    } else {
        let address = Address::new(word(&storage, 0) as usize);
        if !address.read_into(&mut text[..=length]) {
            return None;
        }
        &text[..=length]
    };
    if slice[0] != b'['
        || slice[1] != b'0'
        || slice[2] != b'x'
        || slice[length - 1] != b']'
        || slice[length] != 0
    {
        return None;
    }
    let mut value = 0u64;
    for &c in &slice[3..length - 1] {
        let digit = match c {
            b'0'..=b'9' => c - b'0',
            b'a'..=b'f' => c - b'a' + 10,
            _ => return None,
        };
        value = (value << 4) | u64::from(digit);
    }
    (value != 0).then_some(value)
}
