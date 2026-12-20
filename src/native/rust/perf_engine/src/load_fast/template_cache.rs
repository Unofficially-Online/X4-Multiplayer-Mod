//! Cross-load immutable component-template and macro registry (`TemplateCache`).
//! Keyed by `(asset_path_hash, extension_manifest_digest)` with fail-closed invalidation on manifest change.

/// Default slot count for production template/macro caches (power of two; holds up to 12,288 entries).
pub const DEFAULT_TEMPLATE_SLOTS: usize = 16_384;

/// FNV-1a 64-bit offset basis for manifest and key hashing.
const FNV_OFFSET: u64 = 14_695_981_039_346_656_037;
/// FNV-1a 64-bit prime for manifest and key hashing.
const FNV_PRIME: u64 = 1_099_511_628_211;
/// Domain tag ensuring even a vanilla zero-extension manifest hashes to a deterministic non-zero digest.
const MANIFEST_DOMAIN: &[u8] = b"x4mp-ext-manifest-v1";

/// Distinguishes parsed component templates from macro definitions inside the cache.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TemplateKind {
    /// Immutable component XML template.
    Component,
    /// Immutable macro XML definition.
    Macro,
}

/// Lookup key binding an asset path hash to the active extension manifest digest.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct TemplateKey {
    /// Normalized asset path hash (`0` is reserved for empty slots).
    pub asset_path_hash: u64,
    /// Extension manifest and active save-mod list digest (`0` marks an uninitialized/invalid manifest).
    pub manifest_digest: u64,
}

/// Cached immutable handle and content digest for one parsed template or macro.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TemplateEntry {
    /// Key identifying the asset and manifest generation.
    pub key: TemplateKey,
    /// Whether this entry holds a component template or a macro definition.
    pub kind: TemplateKind,
    /// Opaque arena handle or index referring to the retained parsed tree.
    pub handle_id: u64,
    /// Canonical preorder digest of the retained parsed tree for verify-mode checks.
    pub payload_digest: u64,
    /// Parsed XML node count recorded at cold insert.
    pub node_count: u32,
    /// Serialized tree size in bytes recorded at cold insert.
    pub byte_len: u32,
    /// Load epoch when this entry was inserted.
    pub epoch: u32,
    /// True when this slot holds a live entry.
    pub occupied: bool,
}

impl TemplateEntry {
    /// Construct an empty unoccupied slot.
    const fn empty() -> Self {
        Self {
            key: TemplateKey { asset_path_hash: 0, manifest_digest: 0 },
            kind: TemplateKind::Component,
            handle_id: 0,
            payload_digest: 0,
            node_count: 0,
            byte_len: 0,
            epoch: 0,
            occupied: false,
        }
    }
}

/// Telemetry counters reported by `TemplateCache`.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct TemplateCacheStats {
    /// Live cached component templates in the active generation.
    pub cached_templates: u64,
    /// Live cached macro definitions in the active generation.
    pub cached_macros: u64,
    /// Warm-load cache hits avoiding XML re-parse and node construction.
    pub warm_hits: u64,
    /// Cold-load insertions stored for future loads in the same process.
    pub cold_inserts: u64,
    /// Whole-cache invalidations triggered by manifest or save-mod digest changes.
    pub invalidations: u64,
    /// Verify-mode mismatches between cached digests and fresh parses (must stay 0).
    pub v_mismatches: u64,
    /// Monotonic load generation counter.
    pub generation: u32,
}

/// Fold one byte slice into an FNV-1a accumulator.
fn fnv_fold(mut hash: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        hash = (hash ^ u64::from(b)).wrapping_mul(FNV_PRIME);
    }
    hash
}

/// Compute a deterministic, order-sensitive manifest digest over active extensions and save mods.
/// Always returns a non-zero digest (including for vanilla zero-extension sessions).
pub fn manifest_digest_from_mods(mod_entries: &[&[u8]]) -> u64 {
    let mut hash = fnv_fold(FNV_OFFSET, MANIFEST_DOMAIN);
    for entry in mod_entries {
        hash = fnv_fold(hash, &(entry.len() as u64).to_le_bytes());
        for &b in *entry {
            let lower = if b.is_ascii_uppercase() { b + 32 } else { b };
            hash = (hash ^ u64::from(lower)).wrapping_mul(FNV_PRIME);
        }
        hash = (hash ^ 0xff).wrapping_mul(FNV_PRIME);
    }
    if hash == 0 { 1 } else { hash }
}

/// Combine key fields and kind into a 64-bit table slot probe index.
fn slot_hash(asset_path_hash: u64, manifest_digest: u64, kind: TemplateKind) -> u64 {
    let tag = match kind {
        TemplateKind::Component => 1u64,
        TemplateKind::Macro => 2u64,
    };
    let mut h = fnv_fold(FNV_OFFSET, &asset_path_hash.to_le_bytes());
    h = fnv_fold(h, &manifest_digest.to_le_bytes());
    fnv_fold(h, &tag.to_le_bytes())
}

/// Fixed-capacity cross-load cache of immutable component templates and macros (`SLOTS > 0`).
pub struct TemplateCache<const SLOTS: usize> {
    /// Open-addressed entry array.
    entries: [TemplateEntry; SLOTS],
    /// Currently valid extension/save-mod manifest digest (`0` when uninitialized or invalidated).
    active_manifest_digest: u64,
    /// Total occupied slots across both components and macros.
    len: usize,
    /// True if capacity was exceeded; forces fail-closed invalidation on the next load.
    overflowed: bool,
    /// Count of cached component templates currently retained.
    cached_templates: u64,
    /// Count of cached macros currently retained.
    cached_macros: u64,
    /// Cumulative warm cache hits across loads.
    warm_hits: u64,
    /// Cumulative cold cache insertions.
    cold_inserts: u64,
    /// Cumulative fail-closed cache invalidations.
    invalidations: u64,
    /// Cumulative verify-mode digest/node-count mismatches.
    v_mismatches: u64,
    /// Current load generation counter.
    generation: u32,
}

impl<const SLOTS: usize> TemplateCache<SLOTS> {
    /// Create an empty `TemplateCache` ready for the first load generation.
    pub const fn new() -> Self {
        Self {
            entries: [TemplateEntry::empty(); SLOTS],
            active_manifest_digest: 0,
            len: 0,
            overflowed: false,
            cached_templates: 0,
            cached_macros: 0,
            warm_hits: 0,
            cold_inserts: 0,
            invalidations: 0,
            v_mismatches: 0,
            generation: 0,
        }
    }

    /// Maximum safe occupancy keeping linear probe lengths bounded (75% of `SLOTS`).
    const fn max_entries() -> usize {
        if SLOTS == 0 {
            0
        } else {
            let cap = (SLOTS * 3) / 4;
            if cap == 0 { 1 } else { cap }
        }
    }

    /// Clear all retained entries while preserving cumulative hit/invalidation telemetry.
    fn clear_entries(&mut self) {
        let mut i = 0;
        while i < SLOTS {
            self.entries[i] = TemplateEntry::empty();
            i += 1;
        }
        self.len = 0;
        self.overflowed = false;
        self.cached_templates = 0;
        self.cached_macros = 0;
    }

    /// Explicitly invalidate the cache (fail-closed) and reset the active manifest digest.
    pub fn invalidate(&mut self) {
        let had_state = self.len > 0 || self.active_manifest_digest != 0;
        self.clear_entries();
        self.active_manifest_digest = 0;
        if had_state {
            self.invalidations = self.invalidations.saturating_add(1);
        }
    }

    /// Start a load with `manifest_digest`; returns true if existing entries are retained for warm reuse.
    /// Automatically invalidates and returns false if the manifest digest is 0, changed, or overflowed.
    pub fn begin_load(&mut self, manifest_digest: u64) -> bool {
        self.generation = self.generation.saturating_add(1);
        if manifest_digest == 0 {
            self.invalidate();
            return false;
        }
        if self.active_manifest_digest == 0 {
            self.active_manifest_digest = manifest_digest;
            return false;
        }
        if self.active_manifest_digest != manifest_digest || self.overflowed || self.v_mismatches > 0 {
            self.clear_entries();
            self.invalidations = self.invalidations.saturating_add(1);
            self.active_manifest_digest = manifest_digest;
            return false;
        }
        true
    }

    /// Look up a cached template or macro by `(asset_path_hash, manifest_digest, kind)`.
    /// Fails closed (returns `None`) if `manifest_digest` does not match the active generation.
    pub fn lookup(
        &mut self,
        asset_path_hash: u64,
        manifest_digest: u64,
        kind: TemplateKind,
    ) -> Option<TemplateEntry> {
        if SLOTS == 0
            || asset_path_hash == 0
            || manifest_digest == 0
            || manifest_digest != self.active_manifest_digest
        {
            return None;
        }
        let start = (slot_hash(asset_path_hash, manifest_digest, kind) as usize) % SLOTS;
        let mut step = 0;
        while step < SLOTS {
            let pos = (start + step) % SLOTS;
            let entry = self.entries[pos];
            if !entry.occupied {
                return None;
            }
            if entry.key.asset_path_hash == asset_path_hash
                && entry.key.manifest_digest == manifest_digest
                && entry.kind == kind
            {
                self.warm_hits = self.warm_hits.saturating_add(1);
                return Some(entry);
            }
            step += 1;
        }
        None
    }

    /// Insert a newly parsed template or macro into the active generation; returns false on refusal/overflow.
    #[allow(clippy::too_many_arguments)]
    pub fn insert(
        &mut self,
        asset_path_hash: u64,
        manifest_digest: u64,
        kind: TemplateKind,
        handle_id: u64,
        payload_digest: u64,
        node_count: u32,
        byte_len: u32,
    ) -> bool {
        if SLOTS == 0 || asset_path_hash == 0 || manifest_digest == 0 {
            return false;
        }
        if self.active_manifest_digest == 0 {
            self.active_manifest_digest = manifest_digest;
            if self.generation == 0 {
                self.generation = 1;
            }
        } else if self.active_manifest_digest != manifest_digest {
            // Fail closed: caller attempted insert under a mismatched manifest without begin_load.
            self.invalidate();
            return false;
        }

        let start = (slot_hash(asset_path_hash, manifest_digest, kind) as usize) % SLOTS;
        let mut step = 0;
        while step < SLOTS {
            let pos = (start + step) % SLOTS;
            let slot = self.entries[pos];
            if !slot.occupied {
                if self.len >= Self::max_entries() {
                    self.overflowed = true;
                    return false;
                }
                self.entries[pos] = TemplateEntry {
                    key: TemplateKey { asset_path_hash, manifest_digest },
                    kind,
                    handle_id,
                    payload_digest,
                    node_count,
                    byte_len,
                    epoch: self.generation,
                    occupied: true,
                };
                self.len += 1;
                self.cold_inserts = self.cold_inserts.saturating_add(1);
                match kind {
                    TemplateKind::Component => {
                        self.cached_templates = self.cached_templates.saturating_add(1);
                    }
                    TemplateKind::Macro => {
                        self.cached_macros = self.cached_macros.saturating_add(1);
                    }
                }
                return true;
            }
            if slot.key.asset_path_hash == asset_path_hash
                && slot.key.manifest_digest == manifest_digest
                && slot.kind == kind
            {
                self.entries[pos].handle_id = handle_id;
                self.entries[pos].payload_digest = payload_digest;
                self.entries[pos].node_count = node_count;
                self.entries[pos].byte_len = byte_len;
                self.entries[pos].epoch = self.generation;
                return true;
            }
            step += 1;
        }
        self.overflowed = true;
        false
    }

    /// Compare a retained entry against a fresh parse in verify mode; increments `v_mismatches` on divergence.
    pub fn verify_entry(
        &mut self,
        asset_path_hash: u64,
        manifest_digest: u64,
        kind: TemplateKind,
        fresh_payload_digest: u64,
        fresh_node_count: u32,
    ) -> bool {
        if SLOTS == 0
            || asset_path_hash == 0
            || manifest_digest == 0
            || manifest_digest != self.active_manifest_digest
        {
            return true;
        }
        let start = (slot_hash(asset_path_hash, manifest_digest, kind) as usize) % SLOTS;
        let mut step = 0;
        while step < SLOTS {
            let pos = (start + step) % SLOTS;
            let entry = self.entries[pos];
            if !entry.occupied {
                return true;
            }
            if entry.key.asset_path_hash == asset_path_hash
                && entry.key.manifest_digest == manifest_digest
                && entry.kind == kind
            {
                if entry.payload_digest != fresh_payload_digest || entry.node_count != fresh_node_count {
                    self.v_mismatches = self.v_mismatches.saturating_add(1);
                    return false;
                }
                return true;
            }
            step += 1;
        }
        true
    }

    /// Return the currently active manifest digest (`0` when uninitialized or invalidated).
    pub fn active_manifest_digest(&self) -> u64 {
        self.active_manifest_digest
    }

    /// Return total live cached entries across component templates and macros.
    pub fn len(&self) -> usize {
        self.len
    }

    /// Return true when no templates or macros are currently retained.
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Snapshot current template/macro cache telemetry counters.
    pub fn stats(&self) -> TemplateCacheStats {
        TemplateCacheStats {
            cached_templates: self.cached_templates,
            cached_macros: self.cached_macros,
            warm_hits: self.warm_hits,
            cold_inserts: self.cold_inserts,
            invalidations: self.invalidations,
            v_mismatches: self.v_mismatches,
            generation: self.generation,
        }
    }
}

impl<const SLOTS: usize> Default for TemplateCache<SLOTS> {
    /// Construct an empty `TemplateCache`.
    fn default() -> Self {
        Self::new()
    }
}
