//! Pure `core` unit tests for `perf/cow_save`: O(1) snapshot freeze, CoW page interception,
//! bit-identical Binary/XML streaming under concurrent mutation, RID order invariance, and shadow overflow.

use super::snapshot::{CowArena, EntityRef, InterceptResult};
use super::stream::{AbortReason, BINARY_MAGIC, ChunkStatus, SaveStream, StreamFormat};
use super::{MODE_ACTIVE, MODE_OFF, MODE_VERIFY, parse_mode};

/// Drain `stream` over `arena` into `out` using fixed `chunk_size` slices, returning `(total, digest64, d256)`.
fn drain_stream<const P: usize, const S: usize, const E: usize, const B: usize>(
    arena: &CowArena<P, S, E, B>,
    stream: &mut SaveStream<E>,
    chunk_size: usize,
    out: &mut [u8],
) -> (usize, u64, [u8; 32]) {
    let mut pos = 0usize;
    let mut scratch = [0u8; 512];
    let step = chunk_size.min(scratch.len());
    loop {
        match stream.next_chunk(arena, &mut scratch[..step]) {
            ChunkStatus::Data { written, .. } => {
                out[pos..pos + written].copy_from_slice(&scratch[..written]);
                pos += written;
            }
            ChunkStatus::Finished { written, total_bytes, digest64, digest256 } => {
                out[pos..pos + written].copy_from_slice(&scratch[..written]);
                pos += written;
                assert_eq!(pos as u64, total_bytes);
                return (pos, digest64, digest256);
            }
            ChunkStatus::Aborted(reason) => panic!("unexpected stream abort: {reason:?}"),
        }
    }
}

/// Populate a test arena with deterministic pages and entities in forward or scrambled registration order.
fn populate_arena<const P: usize, const S: usize, const E: usize, const B: usize>(
    arena: &CowArena<P, S, E, B>,
    scrambled: bool,
) {
    arena.clear();
    let count = 12usize;
    for k in 0..count {
        let i = if scrambled { (k * 7 + 5) % count } else { k };
        let page_id = i % 4;
        let offset = (i / 4) * 16;
        let mut payload = [0u8; 16];
        for (j, byte) in payload.iter_mut().enumerate() {
            *byte = ((i * 19 + j * 13 + 7) & 0xff) as u8;
        }
        assert_eq!(arena.write_page_bytes(page_id, offset, &payload), InterceptResult::PassThrough);
        let rid = 1000 + (i as u64) * 17;
        let sector = (i % 3) as u32 + 1;
        let ent = EntityRef {
            rid,
            sector_id: sector,
            page_id: page_id as u32,
            offset: offset as u16,
            len: 16,
            kind: (i % 4) as u16,
            flags: 1,
            born_gen: 0,
        };
        assert!(arena.register_entity(ent).is_some());
    }
}

/// Verify switch parsing defaults to OFF and rejects invalid strings fail-closed.
#[test]
fn switch_parse_mode_defaults_off() {
    assert_eq!(parse_mode(0, 0), MODE_OFF);
    assert_eq!(parse_mode(1, b'0'), MODE_OFF);
    assert_eq!(parse_mode(1, b'1'), MODE_VERIFY);
    assert_eq!(parse_mode(1, b'2'), MODE_ACTIVE);
    assert_eq!(parse_mode(1, b'3'), MODE_OFF);
    assert_eq!(parse_mode(2, b'2'), MODE_OFF);
    assert_eq!(parse_mode(1, b'x'), MODE_OFF);
}

/// Verify `write_intercept_page` clones a page at most once per generation and leaves untouched pages uncloned.
#[test]
fn cow_write_intercept_clones_once_per_generation() {
    let arena = CowArena::<8, 4, 16, 64>::new();
    assert_eq!(arena.write_page_bytes(2, 0, &[0x11, 0x22, 0x33, 0x44]), InterceptResult::PassThrough);
    assert_eq!(arena.shadow_used(), 0);

    let gen1 = arena.begin_cow_snapshot(500).expect("begin snapshot");
    assert_eq!(gen1, 1);
    assert_eq!(arena.shadow_used(), 0);

    // First write to page 2 clones original into shadow slot 0.
    assert_eq!(
        arena.write_page_bytes(2, 0, &[0xaa, 0xbb, 0xcc, 0xdd]),
        InterceptResult::Cloned { shadow_slot: 0 }
    );
    assert_eq!(arena.shadow_used(), 1);

    // Second write to page 2 reuses shadow slot 0 without extra cloning.
    assert_eq!(
        arena.write_page_bytes(2, 0, &[0xfe, 0xed, 0xfa, 0xce]),
        InterceptResult::AlreadyCloned { shadow_slot: 0 }
    );
    assert_eq!(arena.shadow_used(), 1);

    // Frozen read returns original pre-snapshot bytes while live read returns latest mutation.
    let mut frozen = [0u8; 64];
    let mut live = [0u8; 64];
    assert!(arena.read_frozen_page(2, &mut frozen));
    assert!(arena.read_live_page(2, &mut live));
    assert_eq!(&frozen[..4], &[0x11, 0x22, 0x33, 0x44]);
    assert_eq!(&live[..4], &[0xfe, 0xed, 0xfa, 0xce]);

    let receipt = arena.finish_cow_snapshot(64, 0x1234, [0u8; 32]).expect("finish");
    assert!(receipt.ok);
    assert_eq!(receipt.tick, 500);
    assert_eq!(receipt.pages_cloned, 1);
    assert_eq!(arena.ring().find_by_tick(500), Some(receipt));
}

/// Prove live-mutated CoW binary stream is bit-identical to a paused zero-mutation save.
#[test]
fn cow_binary_stream_matches_paused_save_bit_for_bit() {
    let paused_arena = CowArena::<8, 8, 32, 64>::new();
    let live_arena = CowArena::<8, 8, 32, 64>::new();
    populate_arena(&paused_arena, false);
    populate_arena(&live_arena, true);

    assert!(paused_arena.begin_cow_snapshot(777).is_some());
    assert!(live_arena.begin_cow_snapshot(777).is_some());

    let mut paused_stream = SaveStream::<32>::new();
    let mut live_stream = SaveStream::<32>::new();
    assert!(paused_stream.open(&paused_arena, StreamFormat::Binary));
    assert!(live_stream.open(&live_arena, StreamFormat::Binary));

    let mut paused_bytes = [0u8; 2048];
    let (p_len, p_d64, p_d256) = drain_stream(&paused_arena, &mut paused_stream, 256, &mut paused_bytes);
    assert_eq!(&paused_bytes[..4], &BINARY_MAGIC);

    // Stream live_arena in small chunks while mutating pages and spawning new post-freeze entities!
    let mut live_bytes = [0u8; 2048];
    let mut pos = 0usize;
    let mut chunk = [0u8; 48];
    let mut step_num = 0usize;
    let (l_d64, l_d256) = loop {
        if step_num < 4 {
            let mut dirty = [0xffu8; 16];
            dirty[0] = step_num as u8;
            let _ = live_arena.write_page_bytes(step_num, 0, &dirty);
            // Spawn a post-freeze entity that MUST NOT appear in the frozen tick-777 save.
            let post = EntityRef {
                rid: 99_900 + step_num as u64,
                sector_id: 9,
                page_id: 5,
                offset: 0,
                len: 8,
                kind: 1,
                flags: 0,
                born_gen: 0,
            };
            let _ = live_arena.register_entity(post);
        }
        step_num += 1;
        match live_stream.next_chunk(&live_arena, &mut chunk) {
            ChunkStatus::Data { written, .. } => {
                live_bytes[pos..pos + written].copy_from_slice(&chunk[..written]);
                pos += written;
            }
            ChunkStatus::Finished { written, digest64, digest256, .. } => {
                live_bytes[pos..pos + written].copy_from_slice(&chunk[..written]);
                pos += written;
                break (digest64, digest256);
            }
            ChunkStatus::Aborted(r) => panic!("unexpected live abort: {r:?}"),
        }
    };

    assert_eq!(pos, p_len);
    assert_eq!(&live_bytes[..pos], &paused_bytes[..p_len]);
    assert_eq!(l_d64, p_d64);
    assert_eq!(l_d256, p_d256);
    assert_eq!(live_arena.shadow_used(), 4);
}

/// Prove XML streaming is deterministic across chunk sizes, registration order, and live mutations.
#[test]
fn cow_xml_stream_is_chunk_size_and_mutation_invariant() {
    let arena_a = CowArena::<8, 8, 32, 64>::new();
    let arena_b = CowArena::<8, 8, 32, 64>::new();
    populate_arena(&arena_a, false);
    populate_arena(&arena_b, true);

    assert!(arena_a.begin_cow_snapshot(1200).is_some());
    assert!(arena_b.begin_cow_snapshot(1200).is_some());

    // Mutate all 4 populated pages on arena_b immediately after O(1) freeze.
    for p in 0..4 {
        let _ = arena_b.write_page_bytes(p, 0, &[0xde, 0xad, 0xbe, 0xef]);
    }

    let mut sa = SaveStream::<32>::new();
    let mut sb = SaveStream::<32>::new();
    assert!(sa.open(&arena_a, StreamFormat::Xml));
    assert!(sb.open(&arena_b, StreamFormat::Xml));

    let mut buf_a = [0u8; 4096];
    let mut buf_b = [0u8; 4096];
    let (la, d64_a, d256_a) = drain_stream(&arena_a, &mut sa, 32, &mut buf_a);
    let (lb, d64_b, d256_b) = drain_stream(&arena_b, &mut sb, 257, &mut buf_b);

    assert_eq!(la, lb);
    assert_eq!(&buf_a[..la], &buf_b[..lb]);
    assert_eq!(d64_a, d64_b);
    assert_eq!(d256_a, d256_b);
    assert!(buf_a[..la].starts_with(b"<x4save tick=\"1200\" entities=\"12\">\n"));
    assert!(buf_a[..la].ends_with(b"</x4save>\n"));
}

/// Verify shadow slab exhaustion aborts the active snapshot fail-closed.
#[test]
fn shadow_slab_overflow_aborts_fail_closed() {
    let arena = CowArena::<8, 2, 16, 64>::new();
    populate_arena(&arena, false);
    assert!(arena.begin_cow_snapshot(42).is_some());

    let mut stream = SaveStream::<16>::new();
    assert!(stream.open(&arena, StreamFormat::Binary));

    assert_eq!(arena.write_intercept_page(0), InterceptResult::Cloned { shadow_slot: 0 });
    assert_eq!(arena.write_intercept_page(1), InterceptResult::Cloned { shadow_slot: 1 });
    assert_eq!(arena.write_intercept_page(2), InterceptResult::ShadowFull);
    assert!(arena.is_snapshot_aborted());

    let mut chunk = [0u8; 64];
    assert_eq!(stream.next_chunk(&arena, &mut chunk), ChunkStatus::Aborted(AbortReason::ShadowOverflow));
    let receipt = arena.finish_cow_snapshot(0, 0, [0u8; 32]).expect("receipt");
    assert!(!receipt.ok);
    assert_eq!(arena.shadow_overflows(), 1);
}

/// Verify runtime `cow_save` entrypoints, `restore()`, and `csave_*` status row fields.
#[test]
fn runtime_api_and_status_row_fields() {
    crate::with_runtime_lock(|| {
        assert!(super::restore());
        super::set_mode(MODE_ACTIVE);
        assert_eq!(super::mode(), MODE_ACTIVE);
        assert_eq!(super::write_page_bytes(0, 0, &[1, 2, 3, 4]), InterceptResult::PassThrough);
        let ent = EntityRef {
            rid: 42,
            sector_id: 1,
            page_id: 0,
            offset: 0,
            len: 4,
            kind: 1,
            flags: 0,
            born_gen: 0,
        };
        assert!(super::register_entity(ent).is_some());
        assert!(super::begin_cow_snapshot(900, StreamFormat::Binary));
        assert_eq!(super::write_page_bytes(0, 0, &[9, 9, 9, 9]), InterceptResult::Cloned { shadow_slot: 0 });
        let mut chunk = [0u8; 256];
        let done = super::next_chunk(&mut chunk);
        assert!(matches!(done, ChunkStatus::Finished { .. }));
        assert!(super::latest_receipt().is_some_and(|r| r.ok && r.tick == 900 && r.pages_cloned == 1));

        let mut buf = [0u8; 512];
        let mut row = x4::Row::begin(&mut buf);
        super::fields(&mut row);
        let len = row.finish();
        let text = core::str::from_utf8(&buf[..len]).expect("utf8");
        assert!(text.contains("csave_mode=2"));
        assert!(text.contains("csave_snapshots="));
        assert!(text.contains("csave_pages_cloned="));
        assert!(text.contains("csave_digest="));
        assert!(super::restore());
        super::set_mode(MODE_OFF);
    });
}
