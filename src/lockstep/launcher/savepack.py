"""A session save packed smaller for the master's upload only, and the exact save unpacked again by the joiner.

The session's identity is the SHA-256 of session-save.xml.gz as the launcher wrote it (gzip at a fast level: the recipe's
snapshot_sha, session.json). A long game's save outgrows the master's cap for that file (64 MiB before Dec 11), so the host
uploads a pack in its place: the XML in xz (about 40 % of the fast gzip, measured on a 453 MB save) and what it takes to
write the very same gzip bytes again: the gzip header and trailer as they are and the deflate level. The joiner unpacks the
XML and deflates it again at that level, fed in fixed blocks, and keeps the result only when its SHA-256 is the session's.
The host proves this in the same pass that packs: it deflates the XML again as it reads it and compares every byte with
its own file, so a save it cannot give back exactly (another writer, another zlib) is never packed. The same release runs
the same Python and zlib on every PC (the master refuses a join of another release).

A pack: MAGIC, a 4-byte big-endian length, that many bytes of JSON (HEADER_FORMAT), then the XML in xz: since 13 Dec
(fastsync-1) one xz stream per SEGMENT bytes of XML, made on several threads (one stream on one thread took 13-15 s of
the owner's resyncs); the streams follow each other in order (format 2; a format-1 pack is one stream)."""
from collections import deque
from concurrent.futures import ThreadPoolExecutor
import hashlib
import json
import lzma
import mmap
import os
from pathlib import Path
import queue
import struct
import tempfile
import threading
import zlib

MAGIC = b'X4MP-SAVE-PACK\n'          # never the start of a gzip file (1f 8b)
HEADER_FORMAT = 'x4mp-save-pack-2'
DELTA_FORMAT = 'x4mp-save-delta-1'
HEADER_FORMATS = ('x4mp-save-pack-1', HEADER_FORMAT, DELTA_FORMAT)   # read: 1 xz stream (1), segmented (2), or XML delta
SEGMENT = 16 << 20                   # XML bytes per xz stream (format 2): preset 2's dictionary is 1 MiB, so cuts cost ~0
HEADER_MAX = 64 * 1024
HEADER_RESERVE = 1536                # in-place padded header room (fits typical headers; avoids rewriting full file)
SIZE_MAX = 16 * 1024 ** 3   # the largest save (its gzip and its XML) a packed save's header may declare
CHUNK = 1 << 20                      # the XML goes to the deflater in blocks of this size, on both sides
XZ_PRESET = 2                        # 453 MB of XML: 26.7 MB in about 8 s of one core (preset 6: 22 MB, 54 s)
XZ_SLOW_PRESET = 6                   # a slow uplink's (nethost.pack_preset): 18 Dec, a 71.6 MB save: preset 2 33.9 MB in
                                     # 4.7 s on 3 threads, preset 6 27.1 MB (-20 %) in 27.8 s; unpack 2.2 s either way
PROBE_BYTES = 4 << 20                # the XML at the start that picks the deflate level before the whole pass
MMAP_THRESHOLD = 64 << 20            # XML larger than this uses a temp file + mmap during delta diff/unpack
DELTA_OPS_MAX = 256 << 20            # sanity cap on decompressed delta opcode stream
DELTA_MAX_LIT_RATIO = 0.65           # abort delta early and fall back to full pack if >65% of XML is literal bytes
DELTA_MAX_PACK_RATIO = 0.35          # for saves >= 1 MiB: only ship delta when it beats full XZ (~40-44% of gz)
DELTA_SMALL_PACK_RATIO = 0.75        # for tiny test saves (< 1 MiB) where fixed header overhead matters
PARALLEL_PIECE = 4 << 20             # milestone._ParallelGzip piece size (Z_SYNC_FLUSH with 32 KiB sliding dictionary)
PARALLEL_PIECE_MAX = 64 << 20
GZIP_MAGIC = b'\x1f\x8b'
_COPY_STRUCT = struct.Struct('<BqQ')
_INS_STRUCT = struct.Struct('<BQ')
_UNPACK_COPY = struct.Struct('<qQ')
_UNPACK_INS = struct.Struct('<Q')


class PackError(Exception):
    """A save that cannot be packed (or a pack that cannot be unpacked) exactly: why, in words for the page."""


class DeltaTooLarge(PackError):
    """Delta pack did not shrink enough compared to a full pack (caller falls back cleanly to full pack)."""


class DeltaBaseError(PackError):
    """The local base save could not be read or did not match the delta header (caller falls back cleanly)."""


def is_pack(path):
    try:
        with open(path, 'rb') as handle:
            return handle.read(len(MAGIC)) == MAGIC
    except OSError:
        return False


def peek_header(path):
    """Read and validate the header of a pack or delta-pack file without unpacking it."""
    try:
        with open(path, 'rb') as handle:
            return read_header(handle)
    except OSError as error:
        raise PackError(f'the packed session save could not be read ({error.__class__.__name__}: {error})') from None


def is_delta(path):
    """True when `path` is a valid x4mp-save-delta-1 delta-pack file."""
    if not is_pack(path):
        return False
    try:
        return peek_header(path).get('format') == DELTA_FORMAT
    except PackError:
        return False


def gzip_head_length(data):
    """The length of a gzip member's header at the start of data; PackError when data is not one gzip member with deflate."""
    if len(data) < 10 or data[:2] != GZIP_MAGIC or data[2] != 8:
        raise PackError('the session save is not a gzip file')
    flags, pos = data[3], 10
    if flags & 0xe0:
        raise PackError('the session save has gzip flags this launcher does not know')
    try:
        if flags & 4:
            pos += 2 + int.from_bytes(data[pos:pos + 2], 'little')
        if flags & 8:
            pos = data.index(b'\0', pos) + 1
        if flags & 16:
            pos = data.index(b'\0', pos) + 1
    except ValueError:
        raise PackError('the session save\'s gzip header is cut short') from None
    if flags & 2:
        pos += 2
    if pos > len(data):
        raise PackError('the session save\'s gzip header is cut short')
    return pos


def candidate_levels(xfl):
    """The deflate levels to try, likeliest first, by the header's XFL byte (Python's gzip: 4 for level 1, 2 for 9)."""
    first = {4: [1], 2: [9]}.get(xfl, [6, 5])
    return first + [level for level in (1, 6, 5, 9, 2, 3, 4, 7, 8) if level not in first]


def deflater(level):
    return zlib.compressobj(level, zlib.DEFLATED, -zlib.MAX_WBITS, zlib.DEF_MEM_LEVEL, zlib.Z_DEFAULT_STRATEGY)


def parallel_deflate_piece(data, prior, level, last):
    """Deflate one piece of milestone._ParallelGzip (primed with the 32 KiB before it, Z_SYNC_FLUSH / Z_FINISH)."""
    c = zlib.compressobj(level, zlib.DEFLATED, -zlib.MAX_WBITS, zlib.DEF_MEM_LEVEL, zlib.Z_DEFAULT_STRATEGY,
                         *((prior,) if prior else ()))
    return c.compress(data) + c.flush(zlib.Z_FINISH if last else zlib.Z_SYNC_FLUSH)


class _ParallelDeflatePipe:
    """XML in -> parallel-gzip deflate pieces in strict order via ThreadPoolExecutor (for pack verify and unpack)."""

    def __init__(self, level, piece, emit, threads=None):
        self.level, self.piece, self.emit = level, piece, emit
        self.threads = threads or pack_threads()
        self.pool = ThreadPoolExecutor(self.threads, thread_name_prefix='save-pack-gz', initializer=lower_this_thread)
        self.held = bytearray()
        self.prior = b''
        self.pending = deque()

    def __enter__(self):
        return self

    def __exit__(self, *exc):
        self.pool.shutdown(wait=True, cancel_futures=True)
        return False

    def _submit(self, data, last):
        self.pending.append(self.pool.submit(parallel_deflate_piece, data, self.prior, self.level, last))
        self.prior = data[-32768:]
        while len(self.pending) > (0 if last else self.threads * 2):
            self.emit(self.pending.popleft().result())

    def add(self, data):
        self.held += data
        while len(self.held) >= self.piece:
            chunk = bytes(self.held[:self.piece])
            del self.held[:self.piece]
            self._submit(chunk, False)

    def close(self):
        self._submit(bytes(self.held), True)
        self.held = bytearray()


class Blocks:
    """Bytes in, fixed CHUNK blocks out to fn (the last block on close): the deflater sees the same blocks on both sides."""

    def __init__(self, fn):
        self.fn = fn
        self.held = bytearray()

    def add(self, data):
        self.held += data
        if len(self.held) >= CHUNK:
            whole = len(self.held) - len(self.held) % CHUNK
            view = memoryview(self.held)
            for start in range(0, whole, CHUNK):
                self.fn(bytes(view[start:start + CHUNK]))
            view.release()
            del self.held[:whole]

    def close(self):
        if self.held:
            self.fn(bytes(self.held))
            self.held = bytearray()


class Same:
    """Two byte streams that must be equal: the file's own deflate bytes and the deflater's, compared as both arrive."""

    def __init__(self):
        self.ours = bytearray()
        self.again = bytearray()
        self.equal = True

    def _match(self):
        common = min(len(self.ours), len(self.again))
        if common:
            if self.ours[:common] != self.again[:common]:
                self.equal = False
            del self.ours[:common]
            del self.again[:common]

    def add_ours(self, data):
        if self.equal and data:
            self.ours += data
            self._match()

    def add_again(self, data):
        if self.equal and data:
            self.again += data
            self._match()

    def done(self):
        return self.equal and not self.ours and not self.again


def pick_deflate(path, head_len, xfl, parallel_piece=None):
    """(level, piece): the deflate level (and 0 for single-stream, or piece bytes for milestone._ParallelGzip) whose
    output starts like the file's deflate stream over the first PROBE_BYTES of XML, or (None, 0)."""
    if parallel_piece is None:
        parallel_piece = PARALLEL_PIECE
    probe = max(PROBE_BYTES, (parallel_piece + (64 << 10)) if parallel_piece else 0)
    inflater = zlib.decompressobj(-zlib.MAX_WBITS)
    deflate_bytes = bytearray()
    xml = bytearray()
    with open(path, 'rb') as handle:
        handle.seek(head_len)
        while len(xml) < probe and not inflater.eof:
            block = handle.read(CHUNK)
            if not block:
                break
            deflate_bytes += block
            xml += inflater.decompress(block, probe - len(xml))
            while inflater.unconsumed_tail and len(xml) < probe:
                xml += inflater.decompress(inflater.unconsumed_tail, probe - len(xml))
    # Check parallel-piece (Z_SYNC_FLUSH at parallel_piece) BEFORE single-stream: single-stream's prefix before the
    # sync flush is identical to piece 0, whereas piece 0 + Z_SYNC_FLUSH only matches a true _ParallelGzip stream.
    if parallel_piece and len(xml) > parallel_piece:
        first = bytes(xml[:parallel_piece])
        for level in candidate_levels(xfl):
            out = parallel_deflate_piece(first, b'', level, False)
            if out and deflate_bytes.startswith(out):
                return level, parallel_piece
    whole = len(xml) - len(xml) % CHUNK
    for level in candidate_levels(xfl):
        packer = deflater(level)
        out = b''.join(packer.compress(bytes(xml[start:start + CHUNK])) for start in range(0, whole, CHUNK))
        if out and deflate_bytes.startswith(out):
            return level, 0
    return (None, 0) if whole else (candidate_levels(xfl)[0], 0)   # a save this small: the whole pass decides


def pick_level(path, head_len, xfl):
    """The deflate level whose output starts like the file's deflate stream (over the first PROBE_BYTES of XML), or None."""
    return pick_deflate(path, head_len, xfl)[0]


def _write_header_inplace_or_move(out, part, body_at, text):
    """Write header JSON in-place into the reserved HEADER_RESERVE room when it fits (avoiding a full-file rewrite),
    otherwise fall back to _close_room after closing `out`."""
    reserve = body_at - len(MAGIC) - 4
    if len(text) <= reserve:
        padded = text + b' ' * (reserve - len(text))
        out.seek(len(MAGIC))
        out.write(len(padded).to_bytes(4, 'big') + padded)
        return True
    return False


def pack(source, dest, progress=None, check=None, preset=None):
    """Pack the gzip session save `source` into `dest` (see the module). Returns the header (dict). PackError when the
    save cannot be given back byte for byte; progress(fraction) as the save is read; check() may raise to cancel."""
    source, dest = Path(source), Path(dest)
    size = source.stat().st_size
    with open(source, 'rb') as handle:
        start = handle.read(HEADER_MAX)
    head_len = gzip_head_length(start)
    head = start[:head_len]
    level, piece = pick_deflate(source, head_len, head[8])
    if level is None:
        raise PackError('the session save was not written by this launcher\'s gzip (its deflate stream is another one)')
    digest = hashlib.sha256(head)
    xml_digest = hashlib.sha256()
    inflater = zlib.decompressobj(-zlib.MAX_WBITS)
    same = Same()
    part = dest.with_name(dest.name + '.part')
    xml_size = 0
    tail = b''
    verify_q = queue.Queue(maxsize=8)
    verify_abort = threading.Event()
    verify_err = [None]

    def _verify_worker():
        lower_this_thread()
        if piece:
            pipe_ctx = _ParallelDeflatePipe(level, piece, same.add_again)
            again = None
            blocks = None
        else:
            pipe_ctx = _NullCtx()
            again = deflater(level)
            blocks = Blocks(lambda block: same.add_again(again.compress(block)))
        try:
            with pipe_ctx as par:
                while True:
                    item = verify_q.get()
                    if item is None:
                        break
                    ours_chunk, xml_chunk = item
                    if ours_chunk:
                        same.add_ours(ours_chunk)
                    if xml_chunk:
                        xml_digest.update(xml_chunk)
                        if par is not None:
                            par.add(xml_chunk)
                        else:
                            blocks.add(xml_chunk)
                    if not same.equal:
                        verify_abort.set()
                        break
                if same.equal and not verify_abort.is_set():
                    if par is not None:
                        par.close()
                    else:
                        blocks.close()
                        same.add_again(again.flush())
                    if not same.equal:
                        verify_abort.set()
        except BaseException as err:   # noqa: BLE001
            verify_err[0] = err
            verify_abort.set()
        finally:
            # Drain any remaining items if we aborted early so producer cannot block on put().
            while True:
                try:
                    verify_q.get_nowait()
                except queue.Empty:
                    break

    verifier = threading.Thread(target=_verify_worker, name='save-pack-verify', daemon=True)
    verifier.start()
    inplace_ok = False
    try:
        with open(source, 'rb') as handle, open(part, 'wb') as out, XzSegments(out, preset=preset) as xz:
            out.write(MAGIC + bytes(4) + bytes(HEADER_RESERVE))   # reserved room: patched in place when header fits
            body_at = out.tell()
            handle.seek(head_len)
            done = head_len
            while True:
                if check:
                    check()
                if verify_abort.is_set():
                    break
                block = handle.read(CHUNK)
                if not block:
                    break
                digest.update(block)
                done += len(block)
                if inflater.eof:
                    tail += block
                    continue
                xml = inflater.decompress(block)
                if inflater.eof:
                    tail = inflater.unused_data
                    ours_chunk = block[:len(block) - len(tail)]
                else:
                    ours_chunk = block
                if xml:
                    xml_size += len(xml)
                    xz.add(xml)
                while not verify_abort.is_set():
                    try:
                        verify_q.put((ours_chunk, xml), timeout=0.1)
                        break
                    except queue.Full:
                        if check:
                            check()
                if verify_abort.is_set():
                    break
                if progress:
                    progress(done / size)
            if not verify_abort.is_set():
                verify_q.put(None)
            verifier.join()
            if verify_err[0] is not None:
                raise verify_err[0]
            if not same.equal:
                raise PackError('the session save cannot be written again byte for byte here (another writer or zlib)')
            if not inflater.eof:
                raise PackError('the session save is cut short (its gzip stream does not end)')
            if len(tail) != 8:
                raise PackError('the session save holds more than one gzip stream')
            if not same.done():
                raise PackError('the session save cannot be written again byte for byte here (another writer or zlib)')
            if int.from_bytes(tail[4:], 'little') != xml_size & 0xffffffff:
                raise PackError('the session save\'s gzip trailer does not match its contents')
            xz.close()
            header = {'format': HEADER_FORMAT, 'size': size, 'sha256': digest.hexdigest(), 'xml_size': xml_size,
                      'xml_sha256': xml_digest.hexdigest(),
                      'level': level, 'chunk': CHUNK, 'zlib': zlib.ZLIB_RUNTIME_VERSION, 'packer': 'xz',
                      'streams': list(xz.lengths),
                      'head': head.hex(), 'tail': tail.hex()}
            if piece:
                header['piece'] = piece
            text = json.dumps(header, sort_keys=True).encode('ascii')
            if len(text) > HEADER_MAX:
                raise PackError('the session save\'s gzip header is too long to pack')
            inplace_ok = _write_header_inplace_or_move(out, part, body_at, text)
        if not inplace_ok:
            _close_room(part, body_at, text)
        os.replace(part, dest)
        return header
    except OSError as error:
        raise PackError(f'the packed save could not be written ({error.__class__.__name__}: {error})') from None
    finally:
        verify_abort.set()
        try:
            verify_q.put_nowait(None)
        except queue.Full:
            pass
        verifier.join(timeout=5)
        part.unlink(missing_ok=True)


# ---- resync XML delta pack (format x4mp-save-delta-1) ----

class _InflatedXml:
    """Context manager holding a gzip save's decompressed XML in memory (<= MMAP_THRESHOLD) or in a temporary file
    mapped read-only via mmap (> MMAP_THRESHOLD) so large saves keep bounded Python heap RAM."""

    def __init__(self, path, *, verify_deflate=False, check=None, error_cls=PackError):
        self.path = Path(path)
        self.verify_deflate = verify_deflate
        self.check = check
        self.error_cls = error_cls
        self._tmp = None
        self._mm = None
        self.buf = b''
        self.gz_size = 0
        self.gz_sha256 = ''
        self.xml_size = 0
        self.xml_sha256 = ''
        self.head = b''
        self.tail = b''
        self.level = 0
        self.piece = 0

    def __enter__(self):
        try:
            self.gz_size = self.path.stat().st_size
            with open(self.path, 'rb') as handle:
                start = handle.read(HEADER_MAX)
        except OSError as error:
            raise self.error_cls(f'the session save could not be read ({error.__class__.__name__}: {error})') from None
        try:
            head_len = gzip_head_length(start)
        except PackError as error:
            raise self.error_cls(str(error)) from None
        self.head = start[:head_len]
        if self.verify_deflate:
            level, piece = pick_deflate(self.path, head_len, self.head[8])
            if level is None:
                raise self.error_cls('the session save was not written by this launcher\'s gzip (its deflate stream is another one)')
            self.level = level
            self.piece = piece
        digest = hashlib.sha256(self.head)
        xml_digest = hashlib.sha256()
        inflater = zlib.decompressobj(-zlib.MAX_WBITS)
        same = Same() if self.verify_deflate else None
        if self.verify_deflate and self.piece:
            pipe_ctx = _ParallelDeflatePipe(self.level, self.piece, same.add_again)
            again = None
            blocks = None
        elif self.verify_deflate:
            pipe_ctx = _NullCtx()
            again = deflater(self.level)
            blocks = Blocks(lambda block: same.add_again(again.compress(block)))
        else:
            pipe_ctx = _NullCtx()
            again = None
            blocks = None
        mem = bytearray()
        tmp = None
        tail = b''
        xml_size = 0
        try:
            with open(self.path, 'rb') as handle, pipe_ctx as par:
                handle.seek(head_len)
                while True:
                    if self.check:
                        self.check()
                    block = handle.read(CHUNK)
                    if not block:
                        break
                    digest.update(block)
                    if inflater.eof:
                        tail += block
                        continue
                    xml = inflater.decompress(block)
                    if inflater.eof:
                        tail = inflater.unused_data
                        if same is not None:
                            same.add_ours(block[:len(block) - len(tail)])
                    elif same is not None:
                        same.add_ours(block)
                    if xml:
                        xml_size += len(xml)
                        xml_digest.update(xml)
                        if par is not None:
                            par.add(xml)
                            if not same.equal:
                                break
                        elif blocks is not None:
                            blocks.add(xml)
                            if not same.equal:
                                break
                        if tmp is None and len(mem) + len(xml) > MMAP_THRESHOLD:
                            tmp = tempfile.TemporaryFile()
                            tmp.write(mem)
                            mem.clear()
                        if tmp is not None:
                            tmp.write(xml)
                        else:
                            mem += xml
                if same is not None and same.equal:
                    if par is not None:
                        par.close()
                    else:
                        blocks.close()
                        same.add_again(again.flush())
            if same is not None and not same.equal:
                raise self.error_cls('the session save cannot be written again byte for byte here (another writer or zlib)')
            if not inflater.eof:
                raise self.error_cls('the session save is cut short (its gzip stream does not end)')
            if len(tail) != 8:
                raise self.error_cls('the session save holds more than one gzip stream')
            if same is not None and not same.done():
                raise self.error_cls('the session save cannot be written again byte for byte here (another writer or zlib)')
            if int.from_bytes(tail[4:], 'little') != xml_size & 0xffffffff:
                raise self.error_cls('the session save\'s gzip trailer does not match its contents')
            self.gz_sha256 = digest.hexdigest()
            self.xml_sha256 = xml_digest.hexdigest()
            self.xml_size = xml_size
            self.tail = tail
            if tmp is not None:
                tmp.flush()
                self._tmp = tmp
                self._mm = mmap.mmap(tmp.fileno(), 0, access=mmap.ACCESS_READ)
                self.buf = self._mm
            else:
                self.buf = bytes(mem)
                mem.clear()
            return self
        except BaseException:
            if tmp is not None:
                try:
                    tmp.close()
                except OSError:
                    pass
            raise

    def __exit__(self, *exc):
        self.buf = b''
        if self._mm is not None:
            try:
                self._mm.close()
            except OSError:
                pass
            self._mm = None
        if self._tmp is not None:
            try:
                self._tmp.close()
            except OSError:
                pass
            self._tmp = None
        return False


def _diff_xml(base, new, *, check=None, max_lit_ratio=DELTA_MAX_LIT_RATIO):
    """Fast lockstep + next-line local-resync + lazy global-anchor XML diff.

    Returns (ops_bytes, literal_bytes) where ops_bytes is a binary sequence of:
      - COPY   (0x00, int64 rel_offset_from_prev_end, uint64 length)
      - INSERT (0x01, uint64 length)
    Raises DeltaTooLarge early if literal bytes exceed max_lit_ratio of `new`."""
    blen, nlen = len(base), len(new)
    if nlen == 0:
        return b'', b''
    if blen == 0:
        return _INS_STRUCT.pack(1, nlen), bytes(new)
    bv, nv = memoryview(base), memoryview(new)
    index = None
    anchor_len = 64

    def build_index():
        idx = {}
        pos = 0
        while pos + anchor_len < blen:
            nl = base.find(b'\n', pos)
            if nl == -1 or nl + 1 + anchor_len > blen:
                break
            a = nl + 1
            key = bytes(bv[a:a + anchor_len])
            if key not in idx:
                idx[key] = a
            pos = a + 2048
        return idx

    ops = bytearray()
    lits = bytearray()
    bc = 0
    nc = 0
    prev_end = 0
    big_block = 16384
    med_block = 1024
    tiny_block = 64
    tight_fwd = 4096
    local_back = 2048
    local_fwd = 32768
    needle_len = 64
    pack_copy = _COPY_STRUCT.pack
    pack_ins = _INS_STRUCT.pack
    lit_limit = int(nlen * max_lit_ratio) if (max_lit_ratio is not None and nlen >= 256 * 1024) else None

    copy_start = -1
    copy_len = 0
    iters = 0

    def flush_copy():
        nonlocal copy_start, copy_len, prev_end
        if copy_len > 0:
            ops.extend(pack_copy(0, copy_start - prev_end, copy_len))
            prev_end = copy_start + copy_len
            copy_start = -1
            copy_len = 0

    def add_copy(bpos, length):
        nonlocal copy_start, copy_len
        if copy_len > 0 and copy_start + copy_len == bpos:
            copy_len += length
        else:
            flush_copy()
            copy_start = bpos
            copy_len = length

    try:
        while nc < nlen:
            iters += 1
            if check and (iters & 0x3FF) == 0:
                check()
            if lit_limit is not None and nc >= 256 * 1024 and len(lits) > lit_limit:
                raise DeltaTooLarge('too much of the session save changed for delta compression')
            if bc < blen:
                rem = blen - bc
                nrem = nlen - nc
                if nrem < rem:
                    rem = nrem
                if rem >= big_block and bv[bc:bc + big_block] == nv[nc:nc + big_block]:
                    add_copy(bc, big_block)
                    bc += big_block
                    nc += big_block
                    continue
                if rem >= med_block and bv[bc:bc + med_block] == nv[nc:nc + med_block]:
                    add_copy(bc, med_block)
                    bc += med_block
                    nc += med_block
                    continue
                matched = 0
                while matched + tiny_block <= rem and bv[bc + matched:bc + matched + tiny_block] == nv[nc + matched:nc + matched + tiny_block]:
                    matched += tiny_block
                while matched < rem and base[bc + matched] == new[nc + matched]:
                    matched += 1
                if matched > 0:
                    add_copy(bc, matched)
                    bc += matched
                    nc += matched
                    if nc >= nlen:
                        break

            found_b = -1
            found_n = -1
            tight_hi = min(blen, bc + tight_fwd)
            nl = new.find(b'\n', nc, min(nlen, nc + 512))
            p = (nl + 1) if nl != -1 else (nc + 32)
            if p + needle_len <= nlen:
                hit = base.find(bytes(nv[p:p + needle_len]), bc, tight_hi)
                if hit != -1:
                    found_b, found_n = hit, p
            if found_b == -1:
                win_lo = max(0, bc - local_back)
                win_hi = min(blen, bc + local_fwd)
                p2 = p
                for _ in range(6):
                    nl2 = new.find(b'\n', p2, min(nlen, p2 + 512))
                    p2 = (nl2 + 1) if nl2 != -1 else (p2 + 64)
                    if p2 + needle_len > nlen:
                        break
                    needle = bytes(nv[p2:p2 + needle_len])
                    hit = base.find(needle, bc, tight_hi)
                    if hit == -1:
                        hit = base.find(needle, win_lo, win_hi)
                    if hit != -1:
                        found_b, found_n = hit, p2
                        break
            if found_b == -1:
                if index is None:
                    index = build_index()
                p3 = nc
                limit = min(nlen - anchor_len, nc + 4 * 1024 * 1024)
                while p3 < limit:
                    nl3 = new.find(b'\n', p3, min(nlen, p3 + 4096))
                    if nl3 == -1 or nl3 + 1 + anchor_len > nlen:
                        break
                    a = nl3 + 1
                    hit = index.get(bytes(nv[a:a + anchor_len]))
                    if hit is not None:
                        found_b, found_n = hit, a
                        break
                    p3 = a
            if found_b == -1:
                flush_copy()
                end_ins = min(nlen, nc + 4 * 1024 * 1024)
                ops.extend(pack_ins(1, end_ins - nc))
                lits.extend(nv[nc:end_ins])
                nc = end_ins
                continue
            while found_n > nc and found_b > 0 and base[found_b - 1] == new[found_n - 1]:
                found_n -= 1
                found_b -= 1
            if found_n > nc:
                flush_copy()
                ops.extend(pack_ins(1, found_n - nc))
                lits.extend(nv[nc:found_n])
            bc = found_b
            nc = found_n
        flush_copy()
        if lit_limit is not None and len(lits) > lit_limit:
            raise DeltaTooLarge('too much of the session save changed for delta compression')
        return bytes(ops), bytes(lits)
    finally:
        bv.release()
        nv.release()


def pack_delta(source, base, dest, progress=None, check=None, preset=None, max_lit_ratio=DELTA_MAX_LIT_RATIO):
    """Pack `source` as an x4mp-save-delta-1 delta against previous round's `base` save into `dest`.

    Preserves the exact same byte-for-byte gzip verification guarantees as pack(). Raises DeltaBaseError if `base`
    is invalid/unreadable, DeltaTooLarge if delta would not shrink enough, or PackError if `source` cannot be packed."""
    source, base, dest = Path(source), Path(base), Path(dest)
    xz_preset = XZ_PRESET if preset is None else int(preset)
    part = dest.with_name(dest.name + '.part')
    inplace_ok = False
    try:
        base_ctx = _InflatedXml(base, verify_deflate=False, check=check, error_cls=DeltaBaseError)
        new_ctx = _InflatedXml(source, verify_deflate=True, check=check, error_cls=PackError)
        # Inflate base_save and inflate+verify source concurrently on two threads (~1.3s win on 50 MB saves).
        with ThreadPoolExecutor(max_workers=1, thread_name_prefix='save-delta-base', initializer=lower_this_thread) as pool:
            base_fut = pool.submit(base_ctx.__enter__)
            new_entered = False
            base_entered = False
            try:
                new_ctx.__enter__()
                new_entered = True
                base_fut.result()
                base_entered = True
                if progress:
                    progress(0.5)
                ops_raw, lits_raw = _diff_xml(base_ctx.buf, new_ctx.buf, check=check, max_lit_ratio=max_lit_ratio)
                if progress:
                    progress(0.8)
                ops_xz = lzma.compress(ops_raw, lzma.FORMAT_XZ, -1, xz_preset)
                with open(part, 'wb') as out:
                    out.write(MAGIC + bytes(4) + bytes(HEADER_RESERVE))
                    body_at = out.tell()
                    out.write(ops_xz)
                    with XzSegments(out, preset=xz_preset) as xz:
                        if lits_raw:
                            xz.add(lits_raw)
                        xz.close()
                        lit_lengths = list(xz.lengths)
                    header = {
                        'format': DELTA_FORMAT,
                        'packer': 'xz',
                        'base_sha256': base_ctx.gz_sha256,
                        'base_xml_sha256': base_ctx.xml_sha256,
                        'base_xml_size': base_ctx.xml_size,
                        'size': new_ctx.gz_size,
                        'sha256': new_ctx.gz_sha256,
                        'xml_size': new_ctx.xml_size,
                        'xml_sha256': new_ctx.xml_sha256,
                        'level': new_ctx.level,
                        'chunk': CHUNK,
                        'zlib': zlib.ZLIB_RUNTIME_VERSION,
                        'ops_stream_len': len(ops_xz),
                        'streams': lit_lengths,
                        'head': new_ctx.head.hex(),
                        'tail': new_ctx.tail.hex(),
                    }
                    if new_ctx.piece:
                        header['piece'] = new_ctx.piece
                    text = json.dumps(header, sort_keys=True).encode('ascii')
                    if len(text) > HEADER_MAX:
                        raise PackError('the session save\'s gzip header is too long to pack')
                    inplace_ok = _write_header_inplace_or_move(out, part, body_at, text)
            finally:
                if not base_entered:
                    try:
                        base_fut.result()
                        base_entered = True
                    except BaseException:   # noqa: BLE001 - original exception takes precedence
                        pass
                if new_entered:
                    new_ctx.__exit__(None, None, None)
                if base_entered:
                    base_ctx.__exit__(None, None, None)
        if not inplace_ok:
            _close_room(part, body_at, text)
        os.replace(part, dest)
        if progress:
            progress(1.0)
        return header
    except OSError as error:
        raise PackError(f'the delta session save could not be written ({error.__class__.__name__}: {error})') from None
    finally:
        part.unlink(missing_ok=True)


class _NullCtx:
    def __enter__(self):
        return None

    def __exit__(self, *exc):
        return False


def pack_threads():
    """The xz threads of a pack: the PC's cores but one (X4 and the page keep one), at most 8, at least 1."""
    return max(1, min(8, (os.cpu_count() or 2) - 1))


class XzSegments:
    """XML in, xz out to `out` in order: one xz stream per SEGMENT bytes, compressed on pack_threads() threads below
    normal priority; at most threads + 2 segments held at once. with: the threads end (unfinished work dropped)."""

    def __init__(self, out, threads=None, segment=None, preset=None):
        self.out, self.segment = out, segment or SEGMENT
        self.preset = XZ_PRESET if preset is None else int(preset)
        self.threads = threads or pack_threads()
        self.pool = ThreadPoolExecutor(self.threads, thread_name_prefix='save-pack-xz', initializer=lower_this_thread)
        self.held = bytearray()
        self.pending = deque()
        self.streams = 0
        self.lengths = []   # each stream's bytes, in order (the header's streams: the joiner decodes them on threads)

    def __enter__(self):
        return self

    def __exit__(self, *exc):
        self.pool.shutdown(wait=True, cancel_futures=True)
        return False

    def _submit(self, data):
        self.pending.append(self.pool.submit(lzma.compress, data, lzma.FORMAT_XZ, -1, self.preset))
        self.streams += 1
        while len(self.pending) > self.threads + 1:
            self._write(self.pending.popleft().result())

    def _write(self, data):
        self.out.write(data)
        self.lengths.append(len(data))

    def add(self, xml):
        self.held += xml
        while len(self.held) >= self.segment:
            self._submit(bytes(self.held[:self.segment]))
            del self.held[:self.segment]

    def close(self):
        if self.held or not self.streams:   # an empty save still has one (empty) stream
            self._submit(bytes(self.held))
            self.held = bytearray()
        while self.pending:
            self._write(self.pending.popleft().result())


class Cancelled(Exception):
    """A PackJob ended before its pack was made (the host's job ended)."""


def lower_this_thread():
    """This thread below normal priority (Windows: THREAD_PRIORITY_BELOW_NORMAL; Linux: nice 10 for this thread only), so
    packing never takes a core from X4 or the page. Best effort."""
    try:
        if os.name == 'nt':
            import ctypes
            kernel = ctypes.windll.kernel32
            kernel.SetThreadPriority(kernel.GetCurrentThread(), -1)
        elif hasattr(os, 'setpriority'):
            import threading
            os.setpriority(os.PRIO_PROCESS, threading.get_native_id(), 10)
    except (OSError, AttributeError, ValueError):
        pass


class PackJob:
    """pack() (or pack_delta() with automatic fallback to pack() when `base` is given) on a thread of its own at
    below-normal priority, started as soon as the session save is known; wait() takes the result."""

    def __init__(self, source, dest, preset=None, base=None):
        self.source, self.dest = Path(source), Path(dest)
        self.preset = XZ_PRESET if preset is None else int(preset)
        self.base = Path(base) if base is not None else None
        self.done = 0.0
        self.header = None
        self.error = None
        self.seconds = 0.0
        self.stopped = False
        self.finished = threading.Event()
        self.thread = threading.Thread(target=self.run, name='save-pack', daemon=True)
        self.thread.start()

    def run(self):
        import time
        lower_this_thread()
        began = time.monotonic()
        try:
            used_delta = False
            if self.base is not None and self.base.is_file():
                try:
                    same_file = self.base.resolve() == self.source.resolve()
                except OSError:
                    same_file = False
                if not same_file:
                    try:
                        hdr = pack_delta(self.source, self.base, self.dest, progress=self.moved,
                                         check=self.still_wanted, preset=self.preset)
                        src_size = self.source.stat().st_size
                        delta_size = self.dest.stat().st_size
                        max_ratio = DELTA_MAX_PACK_RATIO if src_size >= (1 << 20) else DELTA_SMALL_PACK_RATIO
                        if src_size == 0 or delta_size < src_size * max_ratio:
                            self.header = hdr
                            used_delta = True
                        else:
                            self.dest.unlink(missing_ok=True)
                    except (DeltaTooLarge, DeltaBaseError):
                        self.dest.unlink(missing_ok=True)
            if not used_delta:
                self.header = pack(self.source, self.dest, progress=self.moved, check=self.still_wanted, preset=self.preset)
        except (PackError, Cancelled) as error:
            self.error = error
        except Exception as error:   # a thread's failure is the host's to report, never lost
            self.error = PackError(f'{error.__class__.__name__}: {error}')
        finally:
            self.seconds = time.monotonic() - began
            self.finished.set()

    def moved(self, done):
        self.done = done

    def still_wanted(self):
        if self.stopped:
            raise Cancelled('the pack is no longer wanted')

    def wait(self, check=None, progress=None, every=0.2):
        """(path, header) of the finished pack; PackError when it could not be made; check() may raise to stop waiting
        (the pack stops too)."""
        while not self.finished.wait(every):
            if progress:
                progress(self.done)
            if check:
                try:
                    check()
                except BaseException:
                    self.stop()
                    raise
        if self.error is not None:
            raise self.error if isinstance(self.error, PackError) else PackError(str(self.error))
        return self.dest, self.header

    def stop(self):
        """No longer wanted: the thread stops at its next block, the pack's file is deleted."""
        self.stopped = True
        self.finished.wait(10)
        self.dest.unlink(missing_ok=True)


def _close_room(path, body_at, text):
    """The header put in its room after MAGIC and the xz stream moved up behind it (a rewrite of the file, in blocks)."""
    moved = path.with_name(path.name + '.2')
    try:
        with open(path, 'rb') as old, open(moved, 'wb') as new:
            new.write(MAGIC + len(text).to_bytes(4, 'big') + text)
            old.seek(body_at)
            while True:
                block = old.read(CHUNK * 4)
                if not block:
                    break
                new.write(block)
        os.replace(moved, path)
    finally:
        moved.unlink(missing_ok=True)


def read_header(handle):
    if handle.read(len(MAGIC)) != MAGIC:
        raise PackError('the file is not a packed session save')
    length = int.from_bytes(handle.read(4), 'big')
    if not 0 < length <= HEADER_MAX:
        raise PackError('the packed session save\'s header is damaged')
    try:
        header = json.loads(handle.read(length).decode('ascii'))
    except (UnicodeDecodeError, ValueError):
        raise PackError('the packed session save\'s header is damaged') from None
    if not isinstance(header, dict) or header.get('format') not in HEADER_FORMATS or header.get('packer') != 'xz':
        raise PackError('the session save is packed in a way this launcher does not know (another release?)')
    try:
        level, chunk = int(header['level']), int(header['chunk'])
        piece = int(header.get('piece') or 0)
        head, tail = bytes.fromhex(header['head']), bytes.fromhex(header['tail'])
        size, xml_size, sha = int(header['size']), int(header['xml_size']), str(header['sha256'])
    except (KeyError, TypeError, ValueError):
        raise PackError('the packed session save\'s header is damaged') from None
    if not 1 <= level <= 9 or chunk != CHUNK or not (0 <= piece <= PARALLEL_PIECE_MAX) or len(tail) != 8 or len(sha) != 64:
        raise PackError('the session save is packed in a way this launcher does not know (another release?)')
    if not (0 <= size <= SIZE_MAX and 0 <= xml_size <= SIZE_MAX):
        raise PackError('the session save is packed in a way this launcher does not know (another release?)')
    out = {'level': level, 'piece': piece, 'head': head, 'tail': tail, 'size': size, 'xml_size': xml_size, 'sha256': sha,
           'xml_sha256': str(header.get('xml_sha256') or ''),
           'zlib': str(header.get('zlib') or ''), 'format': header['format'], 'streams': stream_lengths(header)}
    if header['format'] == DELTA_FORMAT:
        try:
            base_sha = str(header['base_sha256'])
            base_xml_sha = str(header['base_xml_sha256'])
            base_xml_size = int(header['base_xml_size'])
            ops_len = int(header['ops_stream_len'])
        except (KeyError, TypeError, ValueError):
            raise PackError('the delta session save\'s header is damaged') from None
        if len(base_sha) != 64 or len(base_xml_sha) != 64 or not (0 <= base_xml_size <= SIZE_MAX) or ops_len <= 0:
            raise PackError('the delta session save\'s header is damaged')
        if out['streams'] is None:
            raise PackError('the delta session save\'s header is missing literal streams')
        out.update(base_sha256=base_sha, base_xml_sha256=base_xml_sha,
                   base_xml_size=base_xml_size, ops_stream_len=ops_len)
    return out


def stream_lengths(header):
    """A format-2 header's xz stream lengths (list of ints), or None (format 1, or none named: read in one pass)."""
    lengths = header.get('streams') if header.get('format') != HEADER_FORMATS[0] else None
    if not isinstance(lengths, list) or not lengths or not all(type(n) is int and n > 0 for n in lengths):
        return None
    return lengths


def unpack(source, dest, expect_sha=None, progress=None, check=None, allow_other_zlib=False):
    """The exact session save of the pack `source`, written to `dest` (dest.part first). PackError when the result is
    not the save the pack names (or not expect_sha, the session's own). When `allow_other_zlib` is True and this PC's
    zlib runtime differs from the host's (e.g. Linux zlib-ng vs Windows stock zlib 1.3.1), a re-compressed gzip whose
    decompressed XML matches the host's xml_size, CRC-32, ISIZE, and xml_sha256 (when present) is accepted. Returns dest."""
    source, dest = Path(source), Path(dest)
    total = source.stat().st_size
    part = dest.with_name(dest.name + '.part')
    try:
        with open(source, 'rb') as handle, open(part, 'wb') as out:
            header = read_header(handle)
            if header['format'] == DELTA_FORMAT:
                raise PackError('the packed save is a resync delta (needs the previous round\'s base save)')
            if expect_sha and header['sha256'] != expect_sha:
                raise PackError('the packed save is not the session\'s save (another SHA-256)')
            digest = hashlib.sha256(header['head'])
            xml_digest = hashlib.sha256()
            xml_crc = 0
            out.write(header['head'])
            piece = int(header.get('piece') or 0)

            def emit_deflated(data):
                if data:
                    digest.update(data)
                    out.write(data)

            if piece:
                par_ctx = _ParallelDeflatePipe(header['level'], piece, emit_deflated)
                packer = None
            else:
                par_ctx = _NullCtx()
                packer = deflater(header['level'])

            with par_ctx as par:
                def put(block):
                    nonlocal xml_crc
                    xml_crc = zlib.crc32(block, xml_crc)
                    xml_digest.update(block)
                    if par is not None:
                        par.add(block)
                    else:
                        emit_deflated(packer.compress(block))
                blocks = Blocks(put)
                if header['streams'] is not None:   # format 2: the streams decoded on threads, deflated here in order
                    xml_size = unpack_streams(handle, header, blocks, total, progress, check)
                    if handle.read(1):
                        raise PackError('the packed session save has bytes after its end')
                else:
                    xml_size = unpack_one_pass(handle, header, blocks, total, progress, check)
                if xml_size != header['xml_size']:
                    raise PackError('the packed session save is cut short')
                blocks.close()
                if par is not None:
                    par.close()
                else:
                    emit_deflated(packer.flush())
            digest.update(header['tail'])
            out.write(header['tail'])
            size = out.tell()
        tail_crc = int.from_bytes(header['tail'][:4], 'little')
        tail_isize = int.from_bytes(header['tail'][4:8], 'little')
        if (xml_crc & 0xffffffff) != tail_crc or (xml_size & 0xffffffff) != tail_isize:
            raise PackError('the unpacked session save XML does not match the host\'s gzip trailer')
        if header.get('xml_sha256') and xml_digest.hexdigest() != header['xml_sha256']:
            raise PackError('the unpacked session save XML does not match the host\'s SHA-256')
        if size != header['size'] or digest.hexdigest() != header['sha256']:
            mine = zlib.ZLIB_RUNTIME_VERSION
            if not (allow_other_zlib and header['zlib'] and header['zlib'] != mine):
                why = 'the unpacked session save is not the host\'s byte for byte'
                if header['zlib'] and header['zlib'] != mine:
                    why += f' (the host packs with zlib {header["zlib"]}, this PC has {mine}: install the host\'s release)'
                raise PackError(why)
        os.replace(part, dest)
        return dest
    except lzma.LZMAError:
        raise PackError('the packed session save is damaged (its xz stream does not read)') from None
    except OSError as error:
        raise PackError(f'the session save could not be written ({error.__class__.__name__}: {error})') from None
    finally:
        part.unlink(missing_ok=True)


def decode_stream(data, limit):
    """One whole xz stream's XML; PackError when it is not exactly one stream or gives more than `limit` bytes."""
    xz = lzma.LZMADecompressor(lzma.FORMAT_XZ)
    xml = xz.decompress(data, limit + 1)
    if len(xml) > limit:
        raise PackError('the packed session save holds more than its header says')
    if not xz.eof or xz.unused_data:
        raise PackError('the packed session save is damaged (an xz stream does not end where its header says)')
    return xml


def unpack_streams(handle, header, blocks, total, progress=None, check=None):
    """The format-2 streams (header['streams'] bytes each) read in order, decoded on pack_threads() threads (at most
    threads + 2 at once), their XML given to blocks in order. Returns the XML's size."""
    limit, xml_size, pending = max(SEGMENT, header['xml_size']), 0, deque()
    threads = pack_threads()
    with ThreadPoolExecutor(threads, thread_name_prefix='save-unpack-xz') as pool:
        def take():
            nonlocal xml_size
            xml = pending.popleft().result()
            xml_size += len(xml)
            if xml_size > header['xml_size']:
                raise PackError('the packed session save holds more than its header says')
            blocks.add(xml)
        try:
            for length in header['streams']:
                if check:
                    check()
                data = handle.read(length)
                if len(data) != length:
                    raise PackError('the packed session save is cut short')
                pending.append(pool.submit(decode_stream, data, limit))
                while len(pending) > threads + 1:
                    take()
                if progress:
                    progress(handle.tell() / total)
            while pending:
                take()
        finally:
            for future in pending:
                future.cancel()
    return xml_size


def unpack_one_pass(handle, header, blocks, total, progress=None, check=None):
    """A pack without stream lengths (format 1: one stream; format 2 without them: the streams one after another) read
    and decoded on this thread. Returns the XML's size."""
    streams = header['format'] != HEADER_FORMATS[0]
    xz = lzma.LZMADecompressor(lzma.FORMAT_XZ)
    xml_size = 0
    while True:
        if check:
            check()
        block = handle.read(CHUNK)
        if not block:
            break
        if xz.eof and streams:   # the next xz stream (format 2)
            block, xz = xz.unused_data + block, lzma.LZMADecompressor(lzma.FORMAT_XZ)
        if xz.eof:
            raise PackError('the packed session save has bytes after its end')
        while block or (xz.needs_input is False and not xz.eof):
            if xz.eof and streams:
                block, xz = xz.unused_data + block, lzma.LZMADecompressor(lzma.FORMAT_XZ)
            xml = xz.decompress(block, CHUNK * 8)
            block = b''
            xml_size += len(xml)
            if xml_size > header['xml_size']:
                raise PackError('the packed session save holds more than its header says')
            blocks.add(xml)
        if progress:
            progress(handle.tell() / total)
    while streams and xz.eof and xz.unused_data and xml_size < header['xml_size']:   # streams in the last block
        rest, xz = xz.unused_data, lzma.LZMADecompressor(lzma.FORMAT_XZ)
        while rest or (xz.needs_input is False and not xz.eof):
            xml = xz.decompress(rest, CHUNK * 8)
            rest = b''
            xml_size += len(xml)
            if xml_size > header['xml_size']:
                raise PackError('the packed session save holds more than its header says')
            blocks.add(xml)
            if xz.eof:
                break
    if not xz.eof or xml_size != header['xml_size']:
        raise PackError('the packed session save is cut short')
    if xz.unused_data:
        raise PackError('the packed session save has bytes after its end')
    return xml_size


def unpack_delta(source, base, dest, expect_sha=None, progress=None, check=None, allow_other_zlib=False):
    """Reconstruct the exact session save from an x4mp-save-delta-1 `source` against local `base` save into `dest`.

    Verifies base XML identity (size + SHA-256), reconstructed XML CRC-32 / ISIZE / SHA-256, and final gzip SHA-256
    (with `allow_other_zlib` cross-platform fallback identical to unpack()). Raises DeltaBaseError if `base` does not
    match or cannot be read, or PackError on corrupt delta data."""
    source, base, dest = Path(source), Path(base), Path(dest)
    part = dest.with_name(dest.name + '.part')
    try:
        with open(source, 'rb') as handle:
            header = read_header(handle)
            if header['format'] != DELTA_FORMAT:
                raise PackError('the file is not a delta session save')
            if expect_sha and header['sha256'] != expect_sha:
                raise PackError('the delta save is not the session\'s save (another SHA-256)')
            ops_data = handle.read(header['ops_stream_len'])
            if len(ops_data) != header['ops_stream_len']:
                raise PackError('the delta session save is cut short')
            ops_raw = decode_stream(ops_data, DELTA_OPS_MAX)
            raw_streams = []
            for length in header['streams']:
                if check:
                    check()
                chunk = handle.read(length)
                if len(chunk) != length:
                    raise PackError('the delta session save is cut short')
                raw_streams.append(chunk)
            if handle.read(1):
                raise PackError('the delta session save has bytes after its end')

        limit = max(SEGMENT, header['xml_size'])
        if len(raw_streams) == 1:
            lit_chunks = [decode_stream(raw_streams[0], limit)]
        else:
            with ThreadPoolExecutor(pack_threads(), thread_name_prefix='save-delta-xz') as pool:
                lit_chunks = list(pool.map(lambda d: decode_stream(d, limit), raw_streams))
        lits = b''.join(lit_chunks)
        del lit_chunks, raw_streams

        with _InflatedXml(base, verify_deflate=False, check=check, error_cls=DeltaBaseError) as base_xml:
            if base_xml.xml_size != header['base_xml_size'] or base_xml.xml_sha256 != header['base_xml_sha256']:
                raise DeltaBaseError('the local base save does not match the delta header')
            if progress:
                progress(0.25)
            bv = memoryview(base_xml.buf)
            lv = memoryview(lits)
            try:
                with open(part, 'wb') as out:
                    digest = hashlib.sha256(header['head'])
                    xml_digest = hashlib.sha256()
                    xml_crc = 0
                    out.write(header['head'])
                    piece = int(header.get('piece') or 0)

                    def emit_deflated(data):
                        if data:
                            digest.update(data)
                            out.write(data)

                    if piece:
                        par_ctx = _ParallelDeflatePipe(header['level'], piece, emit_deflated)
                        packer = None
                    else:
                        par_ctx = _NullCtx()
                        packer = deflater(header['level'])

                    with par_ctx as par:
                        def put(block):
                            nonlocal xml_crc
                            xml_crc = zlib.crc32(block, xml_crc)
                            xml_digest.update(block)
                            if par is not None:
                                par.add(block)
                            else:
                                emit_deflated(packer.compress(block))

                        blocks = Blocks(put)
                        i = 0
                        ops_len = len(ops_raw)
                        lpos = 0
                        llen = len(lits)
                        blen = base_xml.xml_size
                        prev_end = 0
                        xml_size = 0
                        unpack_copy = _UNPACK_COPY.unpack_from
                        unpack_ins = _UNPACK_INS.unpack_from
                        target_xml = header['xml_size']
                        step_count = 0
                        while i < ops_len:
                            step_count += 1
                            if check and (step_count & 0x3FF) == 0:
                                check()
                            op = ops_raw[i]
                            if op == 0:
                                if i + 17 > ops_len:
                                    raise PackError('the delta opcode stream is cut short')
                                rel, length = unpack_copy(ops_raw, i + 1)
                                i += 17
                                bpos = prev_end + rel
                                if bpos < 0 or length < 0 or bpos + length > blen:
                                    raise PackError('the delta copy range is out of bounds')
                                xml_size += length
                                if xml_size > target_xml:
                                    raise PackError('the delta session save holds more than its header says')
                                pos = bpos
                                end = bpos + length
                                while pos < end:
                                    step = min(CHUNK, end - pos)
                                    blocks.add(bv[pos:pos + step])
                                    pos += step
                                prev_end = end
                            elif op == 1:
                                if i + 9 > ops_len:
                                    raise PackError('the delta opcode stream is cut short')
                                (length,) = unpack_ins(ops_raw, i + 1)
                                i += 9
                                if length < 0 or lpos + length > llen:
                                    raise PackError('the delta literal range is out of bounds')
                                xml_size += length
                                if xml_size > target_xml:
                                    raise PackError('the delta session save holds more than its header says')
                                pos = lpos
                                end = lpos + length
                                while pos < end:
                                    step = min(CHUNK, end - pos)
                                    blocks.add(lv[pos:pos + step])
                                    pos += step
                                lpos = end
                            else:
                                raise PackError('the delta opcode stream is damaged')
                            if progress and target_xml and (step_count & 0xFF) == 0:
                                progress(0.25 + 0.70 * min(1.0, xml_size / target_xml))
                        if lpos != llen or xml_size != target_xml:
                            raise PackError('the delta session save is cut short')
                        blocks.close()
                        if par is not None:
                            par.close()
                        else:
                            emit_deflated(packer.flush())
                    digest.update(header['tail'])
                    out.write(header['tail'])
                    size = out.tell()
            finally:
                bv.release()
                lv.release()

        tail_crc = int.from_bytes(header['tail'][:4], 'little')
        tail_isize = int.from_bytes(header['tail'][4:8], 'little')
        if (xml_crc & 0xffffffff) != tail_crc or (xml_size & 0xffffffff) != tail_isize:
            raise PackError('the unpacked delta session save XML does not match the host\'s gzip trailer')
        if header.get('xml_sha256') and xml_digest.hexdigest() != header['xml_sha256']:
            raise PackError('the unpacked delta session save XML does not match the host\'s SHA-256')
        if size != header['size'] or digest.hexdigest() != header['sha256']:
            mine = zlib.ZLIB_RUNTIME_VERSION
            if not (allow_other_zlib and header['zlib'] and header['zlib'] != mine):
                why = 'the unpacked delta session save is not the host\'s byte for byte'
                if header['zlib'] and header['zlib'] != mine:
                    why += f' (the host packs with zlib {header["zlib"]}, this PC has {mine}: install the host\'s release)'
                raise PackError(why)
        os.replace(part, dest)
        if progress:
            progress(1.0)
        return dest
    except lzma.LZMAError:
        raise PackError('the delta session save is damaged (its xz stream does not read)') from None
    except OSError as error:
        raise PackError(f'the session save could not be written ({error.__class__.__name__}: {error})') from None
    finally:
        part.unlink(missing_ok=True)
