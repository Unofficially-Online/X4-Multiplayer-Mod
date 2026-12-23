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
import os
from pathlib import Path
import zlib

MAGIC = b'X4MP-SAVE-PACK\n'          # never the start of a gzip file (1f 8b)
HEADER_FORMAT = 'x4mp-save-pack-2'
HEADER_FORMATS = ('x4mp-save-pack-1', HEADER_FORMAT)   # read: one xz stream (1) or several in a row (2)
SEGMENT = 16 << 20                   # XML bytes per xz stream (format 2): preset 2's dictionary is 1 MiB, so cuts cost ~0
HEADER_MAX = 64 * 1024
SIZE_MAX = 16 * 1024 ** 3   # the largest save (its gzip and its XML) a packed save's header may declare
CHUNK = 1 << 20                      # the XML goes to the deflater in blocks of this size, on both sides
XZ_PRESET = 2                        # 453 MB of XML: 26.7 MB in about 8 s of one core (preset 6: 22 MB, 54 s)
XZ_SLOW_PRESET = 6                   # a slow uplink's (nethost.pack_preset): 18 Dec, a 71.6 MB save: preset 2 33.9 MB in
                                     # 4.7 s on 3 threads, preset 6 27.1 MB (-20 %) in 27.8 s; unpack 2.2 s either way
PROBE_BYTES = 4 << 20                # the XML at the start that picks the deflate level before the whole pass
PARALLEL_PIECE = 4 << 20             # milestone._ParallelGzip piece size (Z_SYNC_FLUSH with 32 KiB sliding dictionary)
PARALLEL_PIECE_MAX = 64 << 20
GZIP_MAGIC = b'\x1f\x8b'


class PackError(Exception):
    """A save that cannot be packed (or a pack that cannot be unpacked) exactly: why, in words for the page."""


def is_pack(path):
    try:
        with open(path, 'rb') as handle:
            return handle.read(len(MAGIC)) == MAGIC
    except OSError:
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
    try:
        with open(source, 'rb') as handle, open(part, 'wb') as out, XzSegments(out, preset=preset) as xz:
            out.write(MAGIC + bytes(4) + bytes(HEADER_MAX))   # the header's room: written last, the room cut to its size
            body_at = out.tell()
            handle.seek(head_len)
            done = head_len
            if piece:
                pipe_ctx = _ParallelDeflatePipe(level, piece, same.add_again)
                again = None
            else:
                again = deflater(level)
                pipe_ctx = None
                blocks = Blocks(lambda block: same.add_again(again.compress(block)))
            with (pipe_ctx if pipe_ctx is not None else _NullCtx()) as par:
                while True:
                    if check:
                        check()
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
                        same.add_ours(block[:len(block) - len(tail)])
                    else:
                        same.add_ours(block)
                    if xml:
                        xml_size += len(xml)
                        xml_digest.update(xml)
                        xz.add(xml)
                        if par is not None:
                            par.add(xml)
                        else:
                            blocks.add(xml)
                    if not same.equal:
                        break
                    if progress:
                        progress(done / size)
                if same.equal:
                    if par is not None:
                        par.close()
                    else:
                        blocks.close()
                        same.add_again(again.flush())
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
        _close_room(part, body_at, text)
        os.replace(part, dest)
        return header
    except OSError as error:
        raise PackError(f'the packed save could not be written ({error.__class__.__name__}: {error})') from None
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
    """pack() on a thread of its own at below-normal priority, started as soon as the session save is known (the host's
    other steps go on meanwhile: X4's start, the ports, the master's registration); wait() takes the result."""

    def __init__(self, source, dest, preset=None):
        import threading
        self.source, self.dest = Path(source), Path(dest)
        self.preset = XZ_PRESET if preset is None else int(preset)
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
    return {'level': level, 'piece': piece, 'head': head, 'tail': tail, 'size': size, 'xml_size': xml_size, 'sha256': sha,
            'xml_sha256': str(header.get('xml_sha256') or ''),
            'zlib': str(header.get('zlib') or ''), 'format': header['format'], 'streams': stream_lengths(header)}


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
