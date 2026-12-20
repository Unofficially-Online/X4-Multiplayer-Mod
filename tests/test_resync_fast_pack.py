"""Unit tests for tools/dev/resync_fast_pack.py.

Proves:
- Round-trip byte-identity via gzip.decompress and gzip.open across edge cases and multi-block XML.
- Strict determinism across worker counts (1 vs 4 vs 8 threads produce byte-identical .gz output).
- Overlapped prepare+pack streaming yields byte-identical output to batch parallel_pack.
- File-to-file streaming and synthetic XML benchmark timing / speedup telemetry.
"""

from __future__ import annotations

import gzip
import io
import os
from pathlib import Path
import sys
import tempfile
import unittest

REPO_ROOT = Path(__file__).resolve().parents[1]
TOOLS_DEV = REPO_ROOT / "tools" / "dev"
if str(TOOLS_DEV) not in sys.path:
    sys.path.insert(0, str(TOOLS_DEV))

import resync_fast_pack as rfp


class TestResyncFastPack(unittest.TestCase):
    """Tests for RFC-1952 parallel block-deflate and overlapped prepare/pack streaming."""

    def test_roundtrip_byte_identity_edge_cases(self) -> None:
        """Empty, small, exact-boundary, and multi-block payloads round-trip byte-identically."""
        block_size = 4096
        cases = [
            b"",
            b"<savegame/>",
            b"A" * block_size,
            b"B" * (block_size * 3),
            rfp.generate_synthetic_save_xml(block_size * 5 + 317),
        ]
        for payload in cases:
            packed = rfp.parallel_pack(payload, workers=4, level=6, block_size=block_size)
            self.assertEqual(gzip.decompress(packed), payload)
            with gzip.open(io.BytesIO(packed), "rb") as gz_reader:
                self.assertEqual(gz_reader.read(), payload)

    def test_determinism_across_worker_counts(self) -> None:
        """1, 4, and 8 worker threads produce byte-for-byte identical RFC-1952 gzip streams."""
        payload = rfp.generate_synthetic_save_xml(512 * 1024)
        gz_1 = rfp.parallel_pack(payload, workers=1, level=6, block_size=65_536)
        gz_4 = rfp.parallel_pack(payload, workers=4, level=6, block_size=65_536)
        gz_8 = rfp.parallel_pack(payload, workers=8, level=6, block_size=65_536)

        self.assertEqual(gz_1, gz_4)
        self.assertEqual(gz_1, gz_8)
        self.assertEqual(gzip.decompress(gz_8), payload)

    def test_overlapped_prepare_pack_matches_batch_byte_for_byte(self) -> None:
        """Incremental overlapped prepare+pack matches parallel_pack regardless of chunking."""
        payload = rfp.generate_synthetic_save_xml(600 * 1024)
        block_size = 65_536
        expected = rfp.parallel_pack(payload, workers=4, level=6, block_size=block_size)

        # Feed intentionally irregular chunk sizes simulating a live XML prepare pass.
        chunk_sizes = (13, 1024, 4099, 70_000, 511, 131_072, 77)

        def prepare_chunks():
            pos = 0
            idx = 0
            while pos < len(payload):
                step = chunk_sizes[idx % len(chunk_sizes)]
                yield payload[pos : pos + step]
                pos += step
                idx += 1

        sink = io.BytesIO()
        res = rfp.overlap_prepare_and_pack(
            prepare_chunks(), sink, workers=4, level=6, block_size=block_size
        )
        streamed = sink.getvalue()

        self.assertEqual(streamed, expected)
        self.assertEqual(gzip.decompress(streamed), payload)
        self.assertEqual(res.raw_bytes, len(payload))
        self.assertEqual(res.compressed_bytes, len(streamed))
        self.assertEqual(res.block_count, (len(payload) + block_size - 1) // block_size)

    def test_parallel_pack_file_roundtrip_and_determinism(self) -> None:
        """Disk-to-disk streaming produces identical bytes to in-memory parallel_pack."""
        payload = rfp.generate_synthetic_save_xml(400 * 1024)
        block_size = 65_536
        with tempfile.TemporaryDirectory() as tmp:
            src = Path(tmp) / "save.xml"
            dst = Path(tmp) / "save.xml.gz"
            src.write_bytes(payload)
            res = rfp.parallel_pack_file(src, dst, workers=4, level=6, block_size=block_size)
            disk_bytes = dst.read_bytes()

        self.assertEqual(disk_bytes, rfp.parallel_pack(payload, workers=1, level=6, block_size=block_size))
        self.assertEqual(gzip.decompress(disk_bytes), payload)
        self.assertEqual(res.raw_bytes, len(payload))
        self.assertEqual(res.compressed_bytes, len(disk_bytes))

    def test_benchmark_synthetic_xml_timing_and_identity(self) -> None:
        """Benchmark synthetic multi-MB save XML and verify deterministic multi-core speedup."""
        workers = max(1, min(os.cpu_count() or 1, 8))
        single, multi = rfp.benchmark_synthetic(
            size_mb=12.0, workers=workers, level=6, block_size=1024 * 1024
        )
        self.assertEqual(single.raw_bytes, multi.raw_bytes)
        self.assertEqual(single.compressed_bytes, multi.compressed_bytes)
        self.assertGreater(single.raw_bytes, 12 * 1024 * 1024 - 1024)
        self.assertGreater(single.elapsed_s, 0.0)
        self.assertGreater(multi.elapsed_s, 0.0)
        self.assertLess(single.ratio, 0.35)
        speedup = single.elapsed_s / multi.elapsed_s
        if workers >= 4:
            self.assertGreater(speedup, 1.25)
        print(
            f"\n[benchmark] {single.raw_bytes / (1024 * 1024):.2f} MiB XML -> "
            f"{single.compressed_bytes / (1024 * 1024):.2f} MiB gz | "
            f"1T={single.elapsed_s * 1000:.1f} ms | "
            f"{multi.workers}T={multi.elapsed_s * 1000:.1f} ms | "
            f"speedup={speedup:.2f}x"
        )


if __name__ == "__main__":
    unittest.main()
