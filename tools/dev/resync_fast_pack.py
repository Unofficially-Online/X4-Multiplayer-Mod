"""Parallel RFC-1952 block-deflate & overlapped prepare/pack helper for X4 resync saves.

Implements the rt4 cProfile optimization (RESHAPE\\PERFORMANCE.md):
- Splits uncompressed save XML into fixed-size blocks compressed concurrently via Python's
  `zlib` (which releases the GIL) inside `concurrent.futures.ThreadPoolExecutor`.
- Emits deterministic RFC-1952 concatenated gzip members (MTIME=0, OS=0xff) readable by X4
  and Python `gzip.open` / `gzip.decompress` with byte-for-byte identical decompressed XML.
- Output bytes are strictly deterministic across worker counts (1 vs 4 vs 8 threads produce
  identical `.gz` bytes for the same `block_size` and `level`).
- Provides `OverlappedPreparePacker` / `overlap_prepare_and_pack` so compression begins while
  the resync prepare stage is still emitting XML chunks.
"""

from __future__ import annotations

import argparse
from collections import deque
from concurrent.futures import Future, ThreadPoolExecutor
from dataclasses import dataclass
import io
import os
from pathlib import Path
import struct
import sys
import time
from typing import BinaryIO, Iterable
import zlib

DEFAULT_BLOCK_SIZE = 2 * 1024 * 1024  # 2 MiB fixed member blocks
DEFAULT_LEVEL = 6
_GZIP_ID_CM_FLG_MTIME = b"\x1f\x8b\x08\x00\x00\x00\x00\x00"
_GZIP_OS_UNKNOWN = 0xFF


@dataclass(frozen=True)
class PackResult:
    """Summary telemetry from a parallel or overlapped gzip pack operation."""

    raw_bytes: int
    compressed_bytes: int
    block_count: int
    workers: int
    level: int
    block_size: int
    elapsed_s: float

    @property
    def ratio(self) -> float:
        """Compressed-to-raw size ratio (0.0 for empty inputs)."""
        return (self.compressed_bytes / self.raw_bytes) if self.raw_bytes else 0.0

    @property
    def raw_mib_per_s(self) -> float:
        """Uncompressed throughput in MiB/s."""
        if self.elapsed_s <= 0.0:
            return 0.0
        return (self.raw_bytes / (1024.0 * 1024.0)) / self.elapsed_s


def default_workers() -> int:
    """Choose a bounded default worker count leaving headroom on multi-core hosts."""
    cpus = os.cpu_count() or 1
    return max(1, min(cpus, 8))


def _validate_params(workers: int | None, level: int, block_size: int) -> tuple[int, int, int]:
    """Validate and normalize worker count, zlib compression level, and block size."""
    eff_workers = default_workers() if workers is None else int(workers)
    if eff_workers < 1:
        raise ValueError(f"workers must be >= 1, got {eff_workers}")
    if not (0 <= level <= 9):
        raise ValueError(f"level must be in 0..9, got {level}")
    if block_size < 1:
        raise ValueError(f"block_size must be >= 1, got {block_size}")
    return eff_workers, level, block_size


def compress_gzip_member(block: bytes | bytearray | memoryview, level: int = DEFAULT_LEVEL) -> bytes:
    """Compress one block into a standalone deterministic RFC-1952 gzip member.

    Header fixes MTIME=0 and OS=0xff so compressed bytes are identical across platforms,
    runs, and thread schedules.
    """
    view = memoryview(block)
    xfl = 2 if level >= 9 else (4 if level <= 1 else 0)
    header = _GZIP_ID_CM_FLG_MTIME + bytes((xfl, _GZIP_OS_UNKNOWN))

    compressor = zlib.compressobj(level, zlib.DEFLATED, -zlib.MAX_WBITS)
    deflated = compressor.compress(view) + compressor.flush()
    crc = zlib.crc32(view) & 0xFFFFFFFF
    isize = len(view) & 0xFFFFFFFF
    trailer = struct.pack("<II", crc, isize)
    return header + deflated + trailer


def parallel_pack(
    data: bytes | bytearray | memoryview,
    *,
    workers: int | None = None,
    level: int = DEFAULT_LEVEL,
    block_size: int = DEFAULT_BLOCK_SIZE,
) -> bytes:
    """Compress `data` into deterministic RFC-1952 concatenated gzip members across worker threads."""
    eff_workers, level, block_size = _validate_params(workers, level, block_size)
    view = memoryview(data)
    total = len(view)
    if total == 0:
        return compress_gzip_member(b"", level)

    blocks = [view[off : off + block_size] for off in range(0, total, block_size)]
    if eff_workers == 1 or len(blocks) == 1:
        return b"".join(compress_gzip_member(blk, level) for blk in blocks)

    pool_size = min(eff_workers, len(blocks))
    with ThreadPoolExecutor(max_workers=pool_size) as pool:
        members = list(pool.map(lambda blk: compress_gzip_member(blk, level), blocks))
    return b"".join(members)


class OverlappedPreparePacker:
    """Streaming parallel gzip packer that overlaps deflation with an incremental XML prepare pass.

    Feed raw XML bytes via `write(chunk)` as they are generated. Every `block_size` bytes is
    dispatched immediately to a worker thread while earlier completed members are drained to
    `out_stream` in strict block order. Final output is byte-identical to `parallel_pack`.
    """

    def __init__(
        self,
        out_stream: BinaryIO,
        *,
        workers: int | None = None,
        level: int = DEFAULT_LEVEL,
        block_size: int = DEFAULT_BLOCK_SIZE,
        max_in_flight: int | None = None,
    ) -> None:
        eff_workers, level, block_size = _validate_params(workers, level, block_size)
        self._out = out_stream
        self._workers = eff_workers
        self._level = level
        self._block_size = block_size
        self._max_in_flight = (
            max(eff_workers * 2, 2) if max_in_flight is None else max(1, int(max_in_flight))
        )
        self._pool: ThreadPoolExecutor | None = (
            ThreadPoolExecutor(max_workers=eff_workers) if eff_workers > 1 else None
        )
        self._pending: deque[Future[bytes]] = deque()
        self._buf = bytearray()
        self._raw_bytes = 0
        self._compressed_bytes = 0
        self._block_count = 0
        self._started = time.perf_counter()
        self._finished = False

    def __enter__(self) -> "OverlappedPreparePacker":
        return self

    def __exit__(self, exc_type, exc, tb) -> None:
        if exc_type is None and not self._finished:
            self.finish()
        else:
            self._close_pool()

    def _close_pool(self) -> None:
        if self._pool is not None:
            self._pool.shutdown(wait=True)
            self._pool = None

    def _drain_ready(self, block_if_full: bool) -> None:
        while self._pending and (
            self._pending[0].done()
            or (block_if_full and len(self._pending) >= self._max_in_flight)
        ):
            member = self._pending.popleft().result()
            self._out.write(member)
            self._compressed_bytes += len(member)

    def _submit_block(self, block: bytes) -> None:
        self._block_count += 1
        if self._pool is None:
            member = compress_gzip_member(block, self._level)
            self._out.write(member)
            self._compressed_bytes += len(member)
            return
        self._drain_ready(block_if_full=True)
        self._pending.append(self._pool.submit(compress_gzip_member, block, self._level))
        self._drain_ready(block_if_full=False)

    def write(self, chunk: bytes | bytearray | memoryview) -> int:
        """Append freshly prepared XML bytes and dispatch any completed `block_size` blocks."""
        if self._finished:
            raise RuntimeError("Cannot write after OverlappedPreparePacker.finish()")
        view = memoryview(chunk)
        n = len(view)
        if n == 0:
            return 0
        self._raw_bytes += n

        offset = 0
        if self._buf:
            need = self._block_size - len(self._buf)
            take = min(need, n)
            self._buf.extend(view[:take])
            offset += take
            if len(self._buf) == self._block_size:
                self._submit_block(bytes(self._buf))
                self._buf.clear()

        while n - offset >= self._block_size:
            self._submit_block(bytes(view[offset : offset + self._block_size]))
            offset += self._block_size

        if offset < n:
            self._buf.extend(view[offset:])
        return n

    def finish(self) -> PackResult:
        """Flush any trailing partial block, wait for all in-flight members, and return telemetry."""
        if self._finished:
            raise RuntimeError("OverlappedPreparePacker.finish() called more than once")
        self._finished = True
        try:
            if self._buf or self._block_count == 0:
                self._submit_block(bytes(self._buf))
                self._buf.clear()
            while self._pending:
                member = self._pending.popleft().result()
                self._out.write(member)
                self._compressed_bytes += len(member)
            self._out.flush()
        finally:
            self._close_pool()

        elapsed = time.perf_counter() - self._started
        return PackResult(
            raw_bytes=self._raw_bytes,
            compressed_bytes=self._compressed_bytes,
            block_count=self._block_count,
            workers=self._workers,
            level=self._level,
            block_size=self._block_size,
            elapsed_s=elapsed,
        )


def overlap_prepare_and_pack(
    chunks: Iterable[bytes | bytearray | memoryview],
    out_stream: BinaryIO,
    *,
    workers: int | None = None,
    level: int = DEFAULT_LEVEL,
    block_size: int = DEFAULT_BLOCK_SIZE,
) -> PackResult:
    """Stream chunks from a prepare generator directly into `OverlappedPreparePacker`."""
    with OverlappedPreparePacker(
        out_stream, workers=workers, level=level, block_size=block_size
    ) as packer:
        for chunk in chunks:
            packer.write(chunk)
        return packer.finish()


def parallel_pack_file(
    src_path: str | Path,
    dst_path: str | Path,
    *,
    workers: int | None = None,
    level: int = DEFAULT_LEVEL,
    block_size: int = DEFAULT_BLOCK_SIZE,
) -> PackResult:
    """Stream-compress an uncompressed XML save file on disk using bounded parallel memory."""
    src = Path(src_path)
    dst = Path(dst_path)
    with src.open("rb") as fin, dst.open("wb") as fout:
        with OverlappedPreparePacker(
            fout, workers=workers, level=level, block_size=block_size
        ) as packer:
            while True:
                buf = fin.read(block_size)
                if not buf:
                    break
                packer.write(buf)
            return packer.finish()


def generate_synthetic_save_xml(target_bytes: int) -> bytes:
    """Generate deterministic X4-like save XML of approximately `target_bytes` for benchmarking."""
    out = bytearray()
    out.extend(b'<?xml version="1.0" encoding="UTF-8"?>\n<savegame>\n<universe>\n')
    idx = 0
    while len(out) < max(0, target_bytes - 256):
        sector = idx % 64
        x = (idx * 37) % 100000 - 50000
        y = (idx * 17) % 20000 - 10000
        z = (idx * 53) % 100000 - 50000
        hull = 10000 + (idx % 45000)
        line = (
            f'  <component class="ship_m" macro="ship_arg_m_frigate_01_a_macro" '
            f'id="[0x{idx + 1024:08x}]" sector="{sector}" hull="{hull}">'
            f'<offset><position x="{x}.25" y="{y}.5" z="{z}.75"/></offset>'
            f'<log entry="{idx}" ware="hullparts" amount="{(idx % 97) + 1}"/>'
            f"</component>\n"
        ).encode("ascii")
        out.extend(line)
        idx += 1
    out.extend(b"</universe>\n</savegame>\n")
    return bytes(out)


def benchmark_synthetic(
    size_mb: float = 16.0,
    *,
    workers: int | None = None,
    level: int = DEFAULT_LEVEL,
    block_size: int = DEFAULT_BLOCK_SIZE,
) -> tuple[PackResult, PackResult]:
    """Compare single-thread vs multi-thread parallel_pack on synthetic save XML."""
    eff_workers, level, block_size = _validate_params(workers, level, block_size)
    payload = generate_synthetic_save_xml(int(size_mb * 1024 * 1024))

    t0 = time.perf_counter()
    gz_single = parallel_pack(payload, workers=1, level=level, block_size=block_size)
    t1 = time.perf_counter()

    t2 = time.perf_counter()
    gz_multi = parallel_pack(payload, workers=eff_workers, level=level, block_size=block_size)
    t3 = time.perf_counter()

    if gz_single != gz_multi:
        raise AssertionError("Non-deterministic compressed output between 1 and N workers")

    blocks = max(1, (len(payload) + block_size - 1) // block_size)
    single_res = PackResult(
        raw_bytes=len(payload),
        compressed_bytes=len(gz_single),
        block_count=blocks,
        workers=1,
        level=level,
        block_size=block_size,
        elapsed_s=t1 - t0,
    )
    multi_res = PackResult(
        raw_bytes=len(payload),
        compressed_bytes=len(gz_multi),
        block_count=blocks,
        workers=eff_workers,
        level=level,
        block_size=block_size,
        elapsed_s=t3 - t2,
    )
    return single_res, multi_res


def main(argv: list[str] | None = None) -> int:
    """CLI entrypoint for packing a save XML file or running the synthetic benchmark."""
    parser = argparse.ArgumentParser(description="Parallel deterministic RFC-1952 gzip packer.")
    parser.add_argument("src", nargs="?", help="Input uncompressed XML save path")
    parser.add_argument("dst", nargs="?", help="Output .xml.gz path")
    parser.add_argument("--workers", type=int, default=None, help="Worker thread count")
    parser.add_argument("--level", type=int, default=DEFAULT_LEVEL, help="Deflate level 0..9")
    parser.add_argument(
        "--block-size", type=int, default=DEFAULT_BLOCK_SIZE, help="Block size in bytes"
    )
    parser.add_argument(
        "--benchmark", action="store_true", help="Run synthetic XML benchmark (1 vs N workers)"
    )
    parser.add_argument(
        "--size-mb", type=float, default=16.0, help="Synthetic XML size in MiB for --benchmark"
    )
    args = parser.parse_args(argv)

    if args.benchmark:
        single, multi = benchmark_synthetic(
            size_mb=args.size_mb,
            workers=args.workers,
            level=args.level,
            block_size=args.block_size,
        )
        speedup = (single.elapsed_s / multi.elapsed_s) if multi.elapsed_s > 0 else 0.0
        print(
            f"synthetic={single.raw_bytes / (1024 * 1024):.2f} MiB "
            f"gz={single.compressed_bytes / (1024 * 1024):.2f} MiB "
            f"ratio={single.ratio:.3f} blocks={single.block_count} level={single.level}"
        )
        print(
            f"1-thread={single.elapsed_s * 1000:.1f} ms ({single.raw_mib_per_s:.1f} MiB/s) "
            f"{multi.workers}-thread={multi.elapsed_s * 1000:.1f} ms ({multi.raw_mib_per_s:.1f} MiB/s) "
            f"speedup={speedup:.2f}x byte_identical=1"
        )
        return 0

    if not args.src or not args.dst:
        parser.error("Provide both <src> and <dst>, or pass --benchmark")

    res = parallel_pack_file(
        args.src,
        args.dst,
        workers=args.workers,
        level=args.level,
        block_size=args.block_size,
    )
    print(
        f"packed raw={res.raw_bytes} gz={res.compressed_bytes} ratio={res.ratio:.3f} "
        f"blocks={res.block_count} workers={res.workers} elapsed_ms={res.elapsed_s * 1000:.1f}"
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
