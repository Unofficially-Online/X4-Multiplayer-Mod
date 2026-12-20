//! Deep bounded reader queue (`READER_QUEUE_CAP = 65536`) and parallel XML tail-section splitter.
//! Partitions save-XML tail sections into disjoint deterministic worker chunks merged in canonical document order.

/// Deep bounded reader queue capacity (16x X4's legacy 4096-entry queue to eliminate parser-wait stalls).
pub const READER_QUEUE_CAP: usize = 65_536;
/// X4's legacy reader queue capacity recorded for comparison and telemetry.
pub const X4_LEGACY_QUEUE_CAP: usize = 4_096;
/// Maximum parallel tail-section worker threads supported by the splitter.
pub const MAX_TAIL_WORKERS: usize = 8;
/// Default maximum chunk plan capacity for save-tail partitioning.
pub const MAX_TAIL_CHUNKS: usize = 64;

/// FNV-1a 64-bit offset basis for chunk and document digests.
const FNV_OFFSET: u64 = 14_695_981_039_346_656_037;
/// FNV-1a 64-bit prime for chunk and document digests.
const FNV_PRIME: u64 = 1_099_511_628_211;

/// Fixed-capacity FIFO ring buffer replacing X4's shallow reader queue without heap allocation.
/// Tracks `high_water` occupancy and `stall_count` backpressure events.
pub struct BoundedRing<T: Copy, const CAP: usize> {
    /// Backing circular storage (`CAP` slots; up to `CAP` elements held using `count`).
    buf: [T; CAP],
    /// Index of the next element to pop.
    head: usize,
    /// Number of valid elements currently stored in the ring.
    count: usize,
    /// Peak observed occupancy across the ring's lifetime.
    high_water: usize,
    /// Number of push attempts rejected because the ring was full.
    stall_count: u64,
}

impl<T: Copy + Default, const CAP: usize> BoundedRing<T, CAP> {
    /// Construct an empty `BoundedRing` initialized with default sentinel elements.
    pub fn new(zero: T) -> Self {
        Self { buf: [zero; CAP], head: 0, count: 0, high_water: 0, stall_count: 0 }
    }

    /// Return the fixed capacity of the ring buffer.
    pub const fn capacity(&self) -> usize {
        CAP
    }

    /// Return the number of items currently queued.
    pub fn len(&self) -> usize {
        self.count
    }

    /// Return true when no items are queued.
    pub fn is_empty(&self) -> bool {
        self.count == 0
    }

    /// Return true when the ring is at full capacity.
    pub fn is_full(&self) -> bool {
        self.count == CAP
    }

    /// Return the peak occupancy observed since creation or last reset.
    pub fn high_water(&self) -> usize {
        self.high_water
    }

    /// Return the cumulative number of full-ring push stalls.
    pub fn stall_count(&self) -> u64 {
        self.stall_count
    }

    /// Enqueue one item; returns false and increments `stall_count` if the ring is full.
    pub fn push(&mut self, item: T) -> bool {
        if CAP == 0 || self.count == CAP {
            self.stall_count = self.stall_count.saturating_add(1);
            return false;
        }
        let tail = (self.head + self.count) % CAP;
        self.buf[tail] = item;
        self.count += 1;
        if self.count > self.high_water {
            self.high_water = self.count;
        }
        true
    }

    /// Dequeue the oldest item in strict FIFO order, or `None` when empty.
    pub fn pop(&mut self) -> Option<T> {
        if CAP == 0 || self.count == 0 {
            return None;
        }
        let item = self.buf[self.head];
        self.head = (self.head + 1) % CAP;
        self.count -= 1;
        Some(item)
    }

    /// Push as many items from `src` as fit; returns the count enqueued.
    pub fn push_batch(&mut self, src: &[T]) -> usize {
        let mut pushed = 0;
        for &item in src {
            if !self.push(item) {
                break;
            }
            pushed += 1;
        }
        pushed
    }

    /// Pop up to `dst.len()` items in FIFO order; returns the count dequeued.
    pub fn pop_batch(&mut self, dst: &mut [T]) -> usize {
        let mut popped = 0;
        for slot in dst.iter_mut() {
            let Some(item) = self.pop() else {
                break;
            };
            *slot = item;
            popped += 1;
        }
        popped
    }
}

/// Logical save-XML tail section eligible for disjoint parallel parsing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TailSection {
    /// Trade/transaction history log (`<log>`, `<economylog>`, `<economy>`).
    EconomyLog,
    /// Active script instances and contexts (`<scripts>`, `<script>`).
    Scripts,
    /// Mission Director cue state (`<md>`, `<missiondirector>`, `<cues>`).
    MissionDirector,
    /// AI Director script state (`<aiscripts>`, `<aidirector>`, `<ai>`).
    AiDirector,
}

impl TailSection {
    /// Map a top-level XML element tag name to its `TailSection`, or `None` for non-tail tags.
    pub fn from_tag(tag: &[u8]) -> Option<Self> {
        if eq_ascii_ci(tag, b"log") || eq_ascii_ci(tag, b"economylog") || eq_ascii_ci(tag, b"economy") {
            Some(Self::EconomyLog)
        } else if eq_ascii_ci(tag, b"scripts") || eq_ascii_ci(tag, b"script") {
            Some(Self::Scripts)
        } else if eq_ascii_ci(tag, b"md") || eq_ascii_ci(tag, b"missiondirector") || eq_ascii_ci(tag, b"cues")
        {
            Some(Self::MissionDirector)
        } else if eq_ascii_ci(tag, b"aiscripts") || eq_ascii_ci(tag, b"aidirector") || eq_ascii_ci(tag, b"ai")
        {
            Some(Self::AiDirector)
        } else {
            None
        }
    }

    /// Stable numeric discriminator used in canonical digests.
    pub const fn code(self) -> u8 {
        match self {
            Self::EconomyLog => 1,
            Self::Scripts => 2,
            Self::MissionDirector => 3,
            Self::AiDirector => 4,
        }
    }
}

/// One disjoint byte slice of a save XML tail assigned to a worker and ordered by `doc_order`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TailChunk {
    /// Strict 0-based canonical XML document order index.
    pub doc_order: u32,
    /// Deterministic worker index (`0..worker_count`).
    pub worker_id: u8,
    /// Tail section category of this slice.
    pub section: TailSection,
    /// Inclusive start byte offset in the decompressed XML buffer.
    pub byte_start: usize,
    /// Exclusive end byte offset in the decompressed XML buffer.
    pub byte_end: usize,
}

impl TailChunk {
    /// Construct an empty sentinel chunk for fixed-array initialization.
    const fn empty() -> Self {
        Self { doc_order: 0, worker_id: 0, section: TailSection::EconomyLog, byte_start: 0, byte_end: 0 }
    }

    /// Return the byte length of this chunk.
    pub const fn byte_len(&self) -> usize {
        self.byte_end.saturating_sub(self.byte_start)
    }
}

/// Deterministic partition plan over a save XML tail.
#[derive(Clone, Copy, Debug)]
pub struct TailPlan<const MAX_CHUNKS: usize> {
    /// Planned disjoint chunks in canonical document order.
    chunks: [TailChunk; MAX_CHUNKS],
    /// Number of populated chunks.
    len: usize,
    /// Effective clamped worker count (`1..=MAX_TAIL_WORKERS`).
    worker_count: usize,
    /// Total bytes covered by all planned tail chunks.
    total_bytes: usize,
    /// True if the input exceeded `MAX_CHUNKS` or contained unclosed tags (caller falls back serially).
    truncated: bool,
}

impl<const MAX_CHUNKS: usize> TailPlan<MAX_CHUNKS> {
    /// Return the planned chunks in strict canonical XML document order.
    pub fn chunks(&self) -> &[TailChunk] {
        &self.chunks[..self.len]
    }

    /// Return the effective worker count used to assign chunks.
    pub fn worker_count(&self) -> usize {
        self.worker_count
    }

    /// Return total bytes covered by planned tail chunks.
    pub fn total_bytes(&self) -> usize {
        self.total_bytes
    }

    /// Return true if planning hit capacity or malformed XML boundaries (fail-closed signal).
    pub fn is_truncated(&self) -> bool {
        self.truncated
    }
}

/// Output produced by parsing one `TailChunk` on any worker thread.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ParsedChunkResult {
    /// Canonical XML document order index copied from the input `TailChunk`.
    pub doc_order: u32,
    /// Worker index that processed this chunk (excluded from canonical digest).
    pub worker_id: u8,
    /// Section category copied from the input `TailChunk`.
    pub section: TailSection,
    /// Inclusive start offset of the parsed slice.
    pub byte_start: usize,
    /// Exclusive end offset of the parsed slice.
    pub byte_end: usize,
    /// Count of XML opening/self-closing elements scanned in the slice.
    pub element_count: u32,
    /// Order-sensitive content digest of the slice's raw bytes and element count.
    pub digest: u64,
}

impl ParsedChunkResult {
    /// Construct an empty sentinel result for fixed-array initialization.
    pub const fn empty() -> Self {
        Self {
            doc_order: 0,
            worker_id: 0,
            section: TailSection::EconomyLog,
            byte_start: 0,
            byte_end: 0,
            element_count: 0,
            digest: 0,
        }
    }
}

/// Summary produced after merging worker chunk results in canonical XML document order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MergedTailSummary {
    /// Total chunks merged in canonical order.
    pub chunk_count: u32,
    /// Total XML elements parsed across all merged chunks.
    pub total_elements: u64,
    /// Total tail bytes parsed across all merged chunks.
    pub total_bytes: usize,
    /// Canonical document-order FNV-1a digest (invariant to worker count and completion order).
    pub canonical_digest: u64,
    /// True if all `doc_order` indices were contiguous `0..chunk_count` with non-overlapping monotonic offsets.
    pub order_valid: bool,
}

/// Case-insensitive ASCII byte-slice equality.
fn eq_ascii_ci(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut i = 0;
    while i < a.len() {
        if !a[i].eq_ignore_ascii_case(&b[i]) {
            return false;
        }
        i += 1;
    }
    true
}

/// Skip an XML quoted attribute value starting at quote index `pos`; returns index after closing quote.
fn skip_quoted(xml: &[u8], mut pos: usize) -> Option<usize> {
    let quote = *xml.get(pos)?;
    pos += 1;
    while pos < xml.len() {
        if xml[pos] == quote {
            return Some(pos + 1);
        }
        pos += 1;
    }
    None
}

/// Advance past an XML comment (`<!-- ... -->`), CDATA (`<![CDATA[ ... ]]>`), or PI (`<? ... ?>`).
fn skip_markup_special(xml: &[u8], pos: usize) -> Option<usize> {
    let rest = xml.get(pos..)?;
    if rest.starts_with(b"<!--") {
        let mut i = pos + 4;
        while i + 2 < xml.len() {
            if xml[i] == b'-' && xml[i + 1] == b'-' && xml[i + 2] == b'>' {
                return Some(i + 3);
            }
            i += 1;
        }
        None
    } else if rest.starts_with(b"<![CDATA[") {
        let mut i = pos + 9;
        while i + 2 < xml.len() {
            if xml[i] == b']' && xml[i + 1] == b']' && xml[i + 2] == b'>' {
                return Some(i + 3);
            }
            i += 1;
        }
        None
    } else if rest.starts_with(b"<?") {
        let mut i = pos + 2;
        while i + 1 < xml.len() {
            if xml[i] == b'?' && xml[i + 1] == b'>' {
                return Some(i + 2);
            }
            i += 1;
        }
        None
    } else {
        None
    }
}

/// Find the end (`>`) of an XML tag starting at `<` while respecting quoted attributes.
/// Returns `(end_exclusive, is_self_closing)`.
fn scan_tag_end(xml: &[u8], start: usize) -> Option<(usize, bool)> {
    let mut i = start + 1;
    while i < xml.len() {
        match xml[i] {
            b'"' | b'\'' => {
                i = skip_quoted(xml, i)?;
            }
            b'>' => {
                let self_closing = i > start + 1 && xml[i - 1] == b'/';
                return Some((i + 1, self_closing));
            }
            _ => i += 1,
        }
    }
    None
}

/// Extract the ASCII tag name slice immediately after `<` or `</`.
fn extract_tag_name(xml: &[u8], name_start: usize) -> &[u8] {
    let mut end = name_start;
    while end < xml.len() {
        let b = xml[end];
        if b.is_ascii_alphanumeric() || b == b'_' || b == b'-' || b == b':' || b == b'.' {
            end += 1;
        } else {
            break;
        }
    }
    &xml[name_start..end]
}

/// Scan one complete XML element starting at `<` (`elem_start`); returns `(tag_name, elem_end_exclusive)`.
fn scan_complete_element(xml: &[u8], elem_start: usize) -> Option<(&[u8], usize)> {
    if xml.get(elem_start) != Some(&b'<') {
        return None;
    }
    let name = extract_tag_name(xml, elem_start + 1);
    if name.is_empty() {
        return None;
    }
    let (mut pos, self_closing) = scan_tag_end(xml, elem_start)?;
    if self_closing {
        return Some((name, pos));
    }
    let mut depth = 1u32;
    while pos < xml.len() {
        if xml[pos] != b'<' {
            pos += 1;
            continue;
        }
        if let Some(after) = skip_markup_special(xml, pos) {
            pos = after;
            continue;
        }
        if xml.get(pos + 1) == Some(&b'/') {
            let (after, _) = scan_tag_end(xml, pos)?;
            depth = depth.checked_sub(1)?;
            pos = after;
            if depth == 0 {
                return Some((name, pos));
            }
        } else {
            let (after, nested_self_closing) = scan_tag_end(xml, pos)?;
            if !nested_self_closing {
                depth = depth.checked_add(1)?;
            }
            pos = after;
        }
    }
    None
}

/// Partition an XML tail buffer (containing top-level tail sections or wrapped in `<savegame>`) into disjoint chunks.
/// Each matched `TailSection` gets a strict canonical `doc_order` and deterministic `worker_id`.
pub fn plan_tail_split<const MAX_CHUNKS: usize>(xml: &[u8], worker_count: usize) -> TailPlan<MAX_CHUNKS> {
    let workers = worker_count.clamp(1, MAX_TAIL_WORKERS);
    let mut plan = TailPlan {
        chunks: [TailChunk::empty(); MAX_CHUNKS],
        len: 0,
        worker_count: workers,
        total_bytes: 0,
        truncated: false,
    };

    let mut pos = 0usize;
    let mut worker_loads = [0usize; MAX_TAIL_WORKERS];

    while pos < xml.len() {
        if xml[pos] != b'<' {
            pos += 1;
            continue;
        }
        if let Some(after) = skip_markup_special(xml, pos) {
            pos = after;
            continue;
        }
        if xml.get(pos + 1) == Some(&b'/') {
            let Some((after, _)) = scan_tag_end(xml, pos) else {
                plan.truncated = true;
                break;
            };
            pos = after;
            continue;
        }
        let name = extract_tag_name(xml, pos + 1);
        if eq_ascii_ci(name, b"savegame") {
            let Some((after, self_closing)) = scan_tag_end(xml, pos) else {
                plan.truncated = true;
                break;
            };
            pos = after;
            if self_closing {
                break;
            }
            continue;
        }
        let Some((elem_name, elem_end)) = scan_complete_element(xml, pos) else {
            plan.truncated = true;
            break;
        };
        if let Some(section) = TailSection::from_tag(elem_name) {
            if plan.len >= MAX_CHUNKS {
                plan.truncated = true;
                break;
            }
            let mut chosen = 0usize;
            let mut best_load = worker_loads[0];
            let mut w = 1usize;
            while w < workers {
                if worker_loads[w] < best_load {
                    best_load = worker_loads[w];
                    chosen = w;
                }
                w += 1;
            }
            let slice_len = elem_end - pos;
            worker_loads[chosen] = worker_loads[chosen].saturating_add(slice_len);
            plan.chunks[plan.len] = TailChunk {
                doc_order: plan.len as u32,
                worker_id: chosen as u8,
                section,
                byte_start: pos,
                byte_end: elem_end,
            };
            plan.len += 1;
            plan.total_bytes = plan.total_bytes.saturating_add(slice_len);
        }
        pos = elem_end;
    }

    plan
}

/// Parse one disjoint `TailChunk` slice, counting XML elements and computing a deterministic content digest.
pub fn parse_chunk(xml: &[u8], chunk: TailChunk) -> ParsedChunkResult {
    let slice = xml.get(chunk.byte_start..chunk.byte_end).unwrap_or(&[]);
    let mut elements = 0u32;
    let mut pos = 0usize;
    while pos < slice.len() {
        if slice[pos] != b'<' {
            pos += 1;
            continue;
        }
        if let Some(after) = skip_markup_special(slice, pos) {
            pos = after;
            continue;
        }
        if slice.get(pos + 1) == Some(&b'/') {
            if let Some((after, _)) = scan_tag_end(slice, pos) {
                pos = after;
            } else {
                break;
            }
        } else if let Some((after, _)) = scan_tag_end(slice, pos) {
            elements = elements.saturating_add(1);
            pos = after;
        } else {
            break;
        }
    }

    let mut digest = FNV_OFFSET;
    digest = (digest ^ u64::from(chunk.section.code())).wrapping_mul(FNV_PRIME);
    for &b in slice {
        digest = (digest ^ u64::from(b)).wrapping_mul(FNV_PRIME);
    }
    for byte in elements.to_le_bytes() {
        digest = (digest ^ u64::from(byte)).wrapping_mul(FNV_PRIME);
    }

    ParsedChunkResult {
        doc_order: chunk.doc_order,
        worker_id: chunk.worker_id,
        section: chunk.section,
        byte_start: chunk.byte_start,
        byte_end: chunk.byte_end,
        element_count: elements,
        digest,
    }
}

/// Sort worker results in-place by `doc_order` and fold them into a canonical XML document-order digest.
/// Rejects gaps or overlapping byte ranges by setting `order_valid = false`.
pub fn merge_canonical(results: &mut [ParsedChunkResult]) -> MergedTailSummary {
    // Insertion sort: zero heap alloc, deterministic, fast for tail chunk counts.
    let mut i = 1usize;
    while i < results.len() {
        let key = results[i];
        let mut j = i;
        while j > 0 && results[j - 1].doc_order > key.doc_order {
            results[j] = results[j - 1];
            j -= 1;
        }
        results[j] = key;
        i += 1;
    }

    let mut canonical_digest = FNV_OFFSET;
    let mut total_elements = 0u64;
    let mut total_bytes = 0usize;
    let mut order_valid = true;
    let mut prev_end = 0usize;

    for (idx, item) in results.iter().enumerate() {
        if item.doc_order != idx as u32 || item.byte_start < prev_end || item.byte_end < item.byte_start {
            order_valid = false;
        }
        prev_end = item.byte_end;
        total_elements = total_elements.saturating_add(u64::from(item.element_count));
        total_bytes = total_bytes.saturating_add(item.byte_end.saturating_sub(item.byte_start));
        for word in [
            u64::from(item.doc_order),
            u64::from(item.section.code()),
            item.byte_start as u64,
            item.byte_end as u64,
            u64::from(item.element_count),
            item.digest,
        ] {
            for b in word.to_le_bytes() {
                canonical_digest = (canonical_digest ^ u64::from(b)).wrapping_mul(FNV_PRIME);
            }
        }
    }

    MergedTailSummary {
        chunk_count: results.len() as u32,
        total_elements,
        total_bytes,
        canonical_digest,
        order_valid,
    }
}
