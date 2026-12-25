//! Monocypher 4.0.2 (third_party/monocypher-4.0.2, compiled as C into every gate unit) for the wire's crypto:
//! safe wrappers over slices and fixed arrays. Every primitive is Monocypher's own; nothing here re-implements one.
//! Written by the net lane (RESHAPE\CORE-REQUESTS.md "net: x4::crypto and x4::net").
//! Sizes are checked where Monocypher reads or writes a length the caller gives: a mismatch panics (abort).
//! SHA-256 streams (world_hash) are Windows' BCrypt: `sha256`.
use core::ffi::c_int;

mod selftest;
mod sha256;
mod sha256_ni;

pub use sha256::{Sha256Algorithm, Sha256Hash, sha256_block_counts, sha256_block_mode};

/// BLAKE2b's streaming state (Monocypher's `crypto_blake2b_ctx`, C's layout: C callers hold one and pass it in;
/// the fields are public only for c_api layout checks: Monocypher alone writes them).
#[allow(non_camel_case_types)]
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct crypto_blake2b_ctx {
    /// The chained hash words.
    pub hash: [u64; 8],
    /// Bytes hashed so far (128-bit counter).
    pub input_offset: [u64; 2],
    /// The block being filled.
    pub input: [u64; 16],
    /// Bytes in `input`.
    pub input_idx: usize,
    /// The digest length asked for at init, 1..=64.
    pub hash_size: usize,
}

/// ChaCha20-Poly1305 stream state (Monocypher's `crypto_aead_ctx`).
#[repr(C)]
#[derive(Debug)]
pub struct AeadContext {
    /// The block counter.
    counter: u64,
    /// The stream key.
    key: [u8; 32],
    /// The stream nonce.
    nonce: [u8; 8],
}

unsafe extern "C" {
    fn crypto_wipe(secret: *mut u8, size: usize);
    fn crypto_verify16(a: *const u8, b: *const u8) -> c_int;
    fn crypto_verify32(a: *const u8, b: *const u8) -> c_int;
    fn crypto_blake2b(hash: *mut u8, hash_size: usize, message: *const u8, message_size: usize);
    fn crypto_blake2b_keyed(
        hash: *mut u8,
        hash_size: usize,
        key: *const u8,
        key_size: usize,
        message: *const u8,
        message_size: usize,
    );
    fn crypto_blake2b_init(ctx: *mut crypto_blake2b_ctx, hash_size: usize);
    fn crypto_blake2b_update(ctx: *mut crypto_blake2b_ctx, message: *const u8, message_size: usize);
    fn crypto_blake2b_final(ctx: *mut crypto_blake2b_ctx, hash: *mut u8);
    fn crypto_aead_init_ietf(ctx: *mut AeadContext, key: *const u8, nonce: *const u8);
    fn crypto_aead_write(
        ctx: *mut AeadContext,
        cipher_text: *mut u8,
        mac: *mut u8,
        ad: *const u8,
        ad_size: usize,
        plain_text: *const u8,
        text_size: usize,
    );
    fn crypto_aead_read(
        ctx: *mut AeadContext,
        plain_text: *mut u8,
        mac: *const u8,
        ad: *const u8,
        ad_size: usize,
        cipher_text: *const u8,
        text_size: usize,
    ) -> c_int;
    fn crypto_x25519_public_key(public_key: *mut u8, secret_key: *const u8);
    fn crypto_x25519(raw_shared_secret: *mut u8, your_secret_key: *const u8, their_public_key: *const u8);
    fn crypto_ed25519_key_pair(secret_key: *mut u8, public_key: *mut u8, seed: *mut u8);
    fn crypto_ed25519_sign(
        signature: *mut u8,
        secret_key: *const u8,
        message: *const u8,
        message_size: usize,
    );
    fn crypto_ed25519_check(
        signature: *const u8,
        public_key: *const u8,
        message: *const u8,
        message_size: usize,
    ) -> c_int;
}

/// crypto_wipe: zeroes `secret` in a way the compiler keeps.
pub fn wipe(secret: &mut [u8]) {
    // SAFETY: Monocypher writes exactly `secret.len()` bytes of the live, exclusive slice.
    unsafe { crypto_wipe(secret.as_mut_ptr(), secret.len()) }
}

/// crypto_verify16 == 0: the two 16-byte values are equal (constant time).
pub fn equal16(a: &[u8; 16], b: &[u8; 16]) -> bool {
    // SAFETY: Monocypher reads 16 bytes of each array.
    unsafe { crypto_verify16(a.as_ptr(), b.as_ptr()) == 0 }
}

/// crypto_verify32 == 0: the two 32-byte values are equal (constant time).
pub fn equal32(a: &[u8; 32], b: &[u8; 32]) -> bool {
    // SAFETY: Monocypher reads 32 bytes of each array.
    unsafe { crypto_verify32(a.as_ptr(), b.as_ptr()) == 0 }
}

/// crypto_blake2b: the BLAKE2b hash of `message`, `hash.len()` bytes (1..=64).
pub fn blake2b(hash: &mut [u8], message: &[u8]) {
    assert!((1..=64).contains(&hash.len()), "blake2b hash size");
    // SAFETY: Monocypher writes hash.len() bytes and reads message.len() bytes of the given slices.
    unsafe { crypto_blake2b(hash.as_mut_ptr(), hash.len(), message.as_ptr(), message.len()) }
}

/// crypto_blake2b_keyed: the keyed BLAKE2b hash of `message`, `hash.len()` bytes (1..=64), key up to 64 bytes.
pub fn blake2b_keyed(hash: &mut [u8], key: &[u8], message: &[u8]) {
    assert!((1..=64).contains(&hash.len()) && key.len() <= 64, "blake2b sizes");
    // SAFETY: Monocypher writes hash.len() bytes and reads key.len() and message.len() bytes of the given slices.
    unsafe {
        crypto_blake2b_keyed(
            hash.as_mut_ptr(),
            hash.len(),
            key.as_ptr(),
            key.len(),
            message.as_ptr(),
            message.len(),
        )
    }
}

impl crypto_blake2b_ctx {
    /// An all-zero state (C's uninitialized local; `init` sets it up).
    pub const fn zeroed() -> Self {
        Self { hash: [0; 8], input_offset: [0; 2], input: [0; 16], input_idx: 0, hash_size: 0 }
    }

    /// crypto_blake2b_init: a fresh unkeyed hash of `hash_size` bytes (1..=64).
    pub fn init(&mut self, hash_size: usize) {
        assert!((1..=64).contains(&hash_size), "blake2b hash size");
        // SAFETY: Monocypher writes the state it is given.
        unsafe { crypto_blake2b_init(self, hash_size) }
    }

    /// crypto_blake2b_update: hashes `message` on.
    pub fn update(&mut self, message: &[u8]) {
        // SAFETY: Monocypher reads message.len() bytes and updates the state.
        unsafe { crypto_blake2b_update(self, message.as_ptr(), message.len()) }
    }

    /// crypto_blake2b_final: writes the digest (the init's size) into the front of `hash`; the state is wiped.
    pub fn finish(&mut self, hash: &mut [u8]) {
        assert!(hash.len() >= self.hash_size && self.hash_size <= 64, "blake2b digest buffer");
        // SAFETY: Monocypher writes hash_size bytes (checked above) and wipes the state.
        unsafe { crypto_blake2b_final(self, hash.as_mut_ptr()) }
    }
}

impl AeadContext {
    /// An all-zero context (C's uninitialized local; `init_ietf` sets it up).
    pub const fn zeroed() -> Self {
        Self { counter: 0, key: [0; 32], nonce: [0; 8] }
    }

    /// crypto_aead_init_ietf: ChaCha20-Poly1305 with a 96-bit nonce.
    pub fn init_ietf(&mut self, key: &[u8; 32], nonce: &[u8; 12]) {
        // SAFETY: Monocypher reads 32 and 12 bytes and writes the context.
        unsafe { crypto_aead_init_ietf(self, key.as_ptr(), nonce.as_ptr()) }
    }

    /// crypto_aead_write: encrypts `plain` into `cipher` (same length) and writes the 16-byte tag.
    pub fn write(&mut self, cipher: &mut [u8], mac: &mut [u8; 16], ad: &[u8], plain: &[u8]) {
        assert_eq!(cipher.len(), plain.len(), "aead text sizes");
        // SAFETY: lengths equal (checked); the slices do not overlap (one is exclusive); Monocypher reads and
        // writes exactly these extents and updates the context.
        unsafe {
            crypto_aead_write(
                self,
                cipher.as_mut_ptr(),
                mac.as_mut_ptr(),
                ad.as_ptr(),
                ad.len(),
                plain.as_ptr(),
                plain.len(),
            )
        }
    }

    /// crypto_aead_read == 0: the tag holds and `cipher` was decrypted into `plain` (same length); on a bad tag
    /// nothing is written to `plain`.
    pub fn read(&mut self, plain: &mut [u8], mac: &[u8; 16], ad: &[u8], cipher: &[u8]) -> bool {
        assert_eq!(cipher.len(), plain.len(), "aead text sizes");
        // SAFETY: as write.
        unsafe {
            crypto_aead_read(
                self,
                plain.as_mut_ptr(),
                mac.as_ptr(),
                ad.as_ptr(),
                ad.len(),
                cipher.as_ptr(),
                cipher.len(),
            ) == 0
        }
    }

    /// The counter, key and nonce as they stand (for the selftest's check of a wiped context).
    pub(crate) fn parts(&self) -> (u64, &[u8; 32], &[u8; 8]) {
        (self.counter, &self.key, &self.nonce)
    }

    /// crypto_wipe over the whole context, as C's `crypto_wipe(&ctx, sizeof ctx)`.
    pub fn wipe(&mut self) {
        wipe(&mut self.key);
        wipe(&mut self.nonce);
        let mut counter = self.counter.to_ne_bytes();
        wipe(&mut counter);
        self.counter = u64::from_ne_bytes(counter);
    }
}

/// crypto_x25519_public_key: the X25519 public key of `secret`.
pub fn x25519_public_key(public: &mut [u8; 32], secret: &[u8; 32]) {
    // SAFETY: Monocypher reads 32 bytes and writes 32.
    unsafe { crypto_x25519_public_key(public.as_mut_ptr(), secret.as_ptr()) }
}

/// crypto_x25519: the raw shared secret of `secret` and `their_public`.
pub fn x25519(shared: &mut [u8; 32], secret: &[u8; 32], their_public: &[u8; 32]) {
    // SAFETY: Monocypher reads 32 + 32 bytes and writes 32.
    unsafe { crypto_x25519(shared.as_mut_ptr(), secret.as_ptr(), their_public.as_ptr()) }
}

/// crypto_ed25519_key_pair: the signing key pair of `seed`; Monocypher wipes the seed.
pub fn ed25519_key_pair(secret: &mut [u8; 64], public: &mut [u8; 32], seed: &mut [u8; 32]) {
    // SAFETY: Monocypher writes 64 + 32 bytes, reads and then wipes 32.
    unsafe { crypto_ed25519_key_pair(secret.as_mut_ptr(), public.as_mut_ptr(), seed.as_mut_ptr()) }
}

/// crypto_ed25519_sign: the Ed25519 signature of `message`.
pub fn ed25519_sign(signature: &mut [u8; 64], secret: &[u8; 64], message: &[u8]) {
    // SAFETY: Monocypher writes 64 bytes, reads 64 and message.len().
    unsafe { crypto_ed25519_sign(signature.as_mut_ptr(), secret.as_ptr(), message.as_ptr(), message.len()) }
}

/// crypto_ed25519_check == 0: `signature` is `public`'s valid signature of `message`.
pub fn ed25519_check(signature: &[u8; 64], public: &[u8; 32], message: &[u8]) -> bool {
    // SAFETY: Monocypher reads 64 + 32 bytes and message.len().
    unsafe { crypto_ed25519_check(signature.as_ptr(), public.as_ptr(), message.as_ptr(), message.len()) == 0 }
}
