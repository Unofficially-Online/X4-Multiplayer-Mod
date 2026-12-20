//! Pure `core` unit tests for `perf/dirty_pages` (byte ranges, canonical drains, write-watch dedup, soundness check).

use super::bitmap::{DirtyTracker, PAGE_SIZE, pages_for_bytes, words_for_pages};
use super::{mode_of, restore};

/// `mark_byte_range` accurately covers single pages, cross-page spans, 64-page word boundaries, and clamped bounds.
#[test]
fn mark_byte_range_across_page_and_word_boundaries() {
    let mut tracker = DirtyTracker::<200, 4>::new();
    assert_eq!(words_for_pages(200), 4);
    assert_eq!(pages_for_bytes(PAGE_SIZE + 1), 2);
    assert_eq!(tracker.dirty_count(), 0);
    assert_eq!(tracker.epoch(), 0);

    // Zero-length range marks nothing.
    assert_eq!(tracker.mark_byte_range(123, 0), 0);
    assert_eq!(tracker.dirty_count(), 0);

    // Straddling the boundary between page 0 and page 1 (byte 4095..4097).
    assert_eq!(tracker.mark_byte_range(PAGE_SIZE - 1, 2), 2);
    assert!(tracker.is_dirty(0));
    assert!(tracker.is_dirty(1));
    assert!(!tracker.is_dirty(2));

    // Re-marking an overlapping range only counts newly dirtied pages.
    assert_eq!(tracker.mark_byte_range(PAGE_SIZE, PAGE_SIZE * 2), 1);
    assert!(tracker.is_dirty(2));
    assert_eq!(tracker.dirty_count(), 3);

    // Span crossing the 64-page leaf word boundary (pages 62..=130 -> 69 pages).
    let added = tracker.mark_byte_range(62 * PAGE_SIZE + 16, 68 * PAGE_SIZE);
    assert_eq!(added, 69);
    for page in 62..=130 {
        assert!(tracker.is_dirty(page));
    }
    assert!(!tracker.is_dirty(61));
    assert!(!tracker.is_dirty(131));

    // Range extending past `PAGES` clamps cleanly without panicking or setting out-of-range bits.
    let tail = tracker.mark_byte_range(198 * PAGE_SIZE, 10 * PAGE_SIZE);
    assert_eq!(tail, 2);
    assert!(tracker.is_dirty(198));
    assert!(tracker.is_dirty(199));
    assert!(!tracker.is_dirty(200));
    assert_eq!(tracker.mark_byte_range(250 * PAGE_SIZE, PAGE_SIZE), 0);
}

/// `drain_dirty_pages` yields strictly ascending canonical indices, clears drained bits, and supports partial drains.
#[test]
fn drain_dirty_pages_canonical_ascending_and_clears() {
    let mut tracker = DirtyTracker::<512, 8>::new();
    for page in [499, 64, 0, 127, 63, 256, 3, 128] {
        assert!(tracker.mark_page(page));
    }
    assert_eq!(tracker.dirty_count(), 8);
    assert_eq!(tracker.epoch(), 0);

    // Partial drain of 3 pages returns the 3 lowest page indices and leaves the rest intact.
    let mut first = [0usize; 3];
    assert_eq!(tracker.drain_dirty_pages(&mut first), 3);
    assert_eq!(first, [0, 3, 63]);
    assert_eq!(tracker.dirty_count(), 5);
    assert_eq!(tracker.epoch(), 0);
    assert!(!tracker.is_dirty(0));
    assert!(!tracker.is_dirty(63));
    assert!(tracker.is_dirty(64));

    // Draining the rest finishes the cycle, clears every bit, and advances epoch.
    let mut rest = [0usize; 16];
    assert_eq!(tracker.drain_dirty_pages(&mut rest), 5);
    assert_eq!(&rest[..5], &[64, 127, 128, 256, 499]);
    assert_eq!(tracker.dirty_count(), 0);
    assert_eq!(tracker.epoch(), 1);

    // Subsequent drain on a clean tracker returns 0 and leaves epoch unchanged.
    assert_eq!(tracker.drain_dirty_pages(&mut rest), 0);
    assert_eq!(tracker.epoch(), 1);

    // `reset_all` clears dirty bits and advances epoch.
    tracker.mark_page(10);
    tracker.mark_page(300);
    tracker.reset_all();
    assert_eq!(tracker.dirty_count(), 0);
    assert!(!tracker.is_dirty(10));
    assert!(!tracker.is_dirty(300));
    assert_eq!(tracker.epoch(), 2);
}

/// `ingest_write_watch_pages` and address ingestion deduplicate unordered hardware lists and ignore out-of-range pages.
#[test]
fn ingest_write_watch_deduplicates_out_of_order_lists() {
    let mut tracker = DirtyTracker::<256, 4>::new();
    let batch = [190, 5, 190, 64, 5, 0, 255, 256, 999, 64, 12];
    let added = tracker.ingest_write_watch_pages(&batch);
    assert_eq!(added, 6);
    assert_eq!(tracker.dirty_count(), 6);

    // Ingesting raw addresses relative to a base address merges cleanly and ignores below-base entries.
    let base = 0x10_0000usize;
    let addrs = [
        base - PAGE_SIZE,
        base + 5 * PAGE_SIZE,
        base + 129 * PAGE_SIZE,
        base + 129 * PAGE_SIZE,
        base + 300 * PAGE_SIZE,
    ];
    assert_eq!(tracker.ingest_write_watch_addresses(base, &addrs), 1);

    let mut out = [0usize; 16];
    let n = tracker.drain_dirty_pages(&mut out);
    assert_eq!(n, 7);
    assert_eq!(&out[..n], &[0, 5, 12, 64, 129, 190, 255]);
}

/// `verify_against_full_scan` proves 0 missed pages when sound and catches every untracked modified page.
#[test]
fn verify_against_full_scan_catches_missed_dirty_pages() {
    let mut tracker = DirtyTracker::<16, 1>::new();
    let prev = [10u64; 16];
    let mut curr = prev;

    // Modify pages 2, 7, and 15; mark them dirty (plus harmless false-positive page 4).
    curr[2] = 99;
    curr[7] = 100;
    curr[15] = 101;
    tracker.mark_page(2);
    tracker.mark_page(4);
    tracker.mark_page(7);
    tracker.mark_page(15);
    assert_eq!(tracker.verify_against_full_scan(&prev, &curr), 0);

    // Modify two additional pages (0 and 11) WITHOUT marking them dirty -> verifier catches both.
    curr[0] = 200;
    curr[11] = 201;
    assert_eq!(tracker.verify_against_full_scan(&prev, &curr), 2);

    // Marking one leaves exactly one missed.
    tracker.mark_page(11);
    assert_eq!(tracker.verify_against_full_scan(&prev, &curr), 1);
}

/// Switch parser defaults to 0 (off), accepts 0..=2, rejects invalid text, and restore succeeds.
#[test]
fn switch_parsing_and_restore() {
    assert_eq!(mode_of(0, 0, 2, 0), 0);
    assert_eq!(mode_of(1, b'0', 2, 0), 0);
    assert_eq!(mode_of(1, b'1', 2, 0), 1);
    assert_eq!(mode_of(1, b'2', 2, 0), 2);
    assert_eq!(mode_of(1, b'9', 2, 0), 0);
    assert_eq!(mode_of(2, b'1', 2, 0), 0);
    assert!(restore());
}
