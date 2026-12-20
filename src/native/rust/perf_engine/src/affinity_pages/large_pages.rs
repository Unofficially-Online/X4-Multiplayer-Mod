//! 2 MB (`MEM_LARGE_PAGES`) sizing, alignment, budget accounting, and automatic 4 KB fallback planner.
//! Pure `#![no_std]` logic with zero OS calls; the caller passes whether `SeLockMemoryPrivilege` is available.

/// Standard Windows 4 KB page granularity used for graceful fallback allocations.
pub const SMALL_PAGE_BYTES: usize = 4096;
/// Standard x86-64 2 MB large-page granularity (`MEM_LARGE_PAGES`).
pub const LARGE_PAGE_BYTES: usize = 2 * 1024 * 1024;

/// Round `bytes` up to a multiple of power-of-two `page_bytes`; returns `None` on invalid granularity or overflow.
pub const fn align_up(bytes: usize, page_bytes: usize) -> Option<usize> {
    if page_bytes == 0 || !page_bytes.is_power_of_two() {
        return None;
    }
    let mask = page_bytes - 1;
    match bytes.checked_add(mask) {
        Some(v) => Some(v & !mask),
        None => None,
    }
}

/// Round `bytes` up to the next 2 MB large-page boundary.
pub const fn round_up_large(bytes: usize) -> Option<usize> {
    align_up(bytes, LARGE_PAGE_BYTES)
}

/// Round `bytes` up to the next 4 KB small-page boundary.
pub const fn round_up_small(bytes: usize) -> Option<usize> {
    align_up(bytes, SMALL_PAGE_BYTES)
}

/// One named store region requesting optional 2 MB large-page backing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RegionRequest {
    /// Static telemetry tag for the region (e.g. `"sim_store"`, `"search_index"`).
    pub name: &'static str,
    /// Unrounded logical byte size needed by the region.
    pub base_bytes: usize,
    /// Whether this region requests 2 MB large pages when privilege and budget allow.
    pub prefer_large_pages: bool,
}

/// Planned page-aligned allocation sizing for one `RegionRequest`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RegionAlloc {
    /// Original unrounded logical byte size requested.
    pub base_bytes: usize,
    /// Allocation size rounded up to 2 MB (large pages) or 4 KB (fallback).
    pub rounded_bytes: usize,
    /// Number of large pages reserved (`0` when backed by 4 KB pages or empty).
    pub large_page_count: usize,
    /// True when 2 MB large-page backing was granted; false when fallen back to 4 KB pages.
    pub used_large_pages: bool,
}

/// Budget and accounting state for 2 MB large-page requests with graceful 4 KB fallback.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LargePageBudget {
    /// True when `SeLockMemoryPrivilege` is active and large-page allocations may be granted.
    privilege_available: bool,
    /// Hardware large-page granularity in bytes (defaults to `LARGE_PAGE_BYTES`, 2 MB).
    page_bytes: usize,
    /// Maximum total large-page bytes permitted under this budget.
    max_large_bytes: usize,
    /// Total large-page bytes granted so far.
    granted_large_bytes: usize,
    /// Total regions that requested large-page backing (`lp_requested`).
    lp_requested: u64,
    /// Total regions granted large-page backing (`lp_granted`).
    lp_granted: u64,
    /// Total regions that fell back to 4 KB pages (`lp_fallback`).
    lp_fallback: u64,
}

impl LargePageBudget {
    /// Create a 2 MB large-page budget given privilege status and a maximum large-page byte cap.
    pub const fn new(privilege_available: bool, max_large_bytes: usize) -> Self {
        Self::with_granularity(privilege_available, max_large_bytes, LARGE_PAGE_BYTES)
    }

    /// Create a budget with an explicit large-page granularity; invalid granularity fails closed to 4 KB fallback.
    pub const fn with_granularity(
        privilege_available: bool,
        max_large_bytes: usize,
        page_bytes: usize,
    ) -> Self {
        let valid = page_bytes >= SMALL_PAGE_BYTES && page_bytes.is_power_of_two();
        Self {
            privilege_available: privilege_available && valid,
            page_bytes: if valid { page_bytes } else { LARGE_PAGE_BYTES },
            max_large_bytes,
            granted_large_bytes: 0,
            lp_requested: 0,
            lp_granted: 0,
            lp_fallback: 0,
        }
    }

    /// Plan one region's rounded size and backing mode, updating `lp_requested`, `lp_granted`, and `lp_fallback`.
    pub fn plan(&mut self, req: RegionRequest) -> RegionAlloc {
        if req.base_bytes == 0 {
            return RegionAlloc {
                base_bytes: 0,
                rounded_bytes: 0,
                large_page_count: 0,
                used_large_pages: false,
            };
        }
        if !req.prefer_large_pages {
            return small_fallback(req.base_bytes);
        }
        self.lp_requested = self.lp_requested.saturating_add(1);
        if self.privilege_available
            && let Some(rounded) = align_up(req.base_bytes, self.page_bytes)
            && let Some(new_total) = self.granted_large_bytes.checked_add(rounded)
            && new_total <= self.max_large_bytes
        {
            self.granted_large_bytes = new_total;
            self.lp_granted = self.lp_granted.saturating_add(1);
            return RegionAlloc {
                base_bytes: req.base_bytes,
                rounded_bytes: rounded,
                large_page_count: rounded / self.page_bytes,
                used_large_pages: true,
            };
        }
        self.lp_fallback = self.lp_fallback.saturating_add(1);
        small_fallback(req.base_bytes)
    }

    /// Downgrade a previously granted large-page plan to 4 KB after a runtime OS allocation failure.
    pub fn record_runtime_fallback(&mut self, alloc: RegionAlloc) -> RegionAlloc {
        if !alloc.used_large_pages {
            return alloc;
        }
        self.granted_large_bytes = self.granted_large_bytes.saturating_sub(alloc.rounded_bytes);
        self.lp_granted = self.lp_granted.saturating_sub(1);
        self.lp_fallback = self.lp_fallback.saturating_add(1);
        small_fallback(alloc.base_bytes)
    }

    /// True when `SeLockMemoryPrivilege` and granularity checks permit large-page grants.
    pub const fn privilege_available(&self) -> bool {
        self.privilege_available
    }

    /// Configured large-page granularity in bytes.
    pub const fn page_bytes(&self) -> usize {
        self.page_bytes
    }

    /// Configured maximum total large-page bytes.
    pub const fn max_large_bytes(&self) -> usize {
        self.max_large_bytes
    }

    /// Total large-page bytes granted so far.
    pub const fn granted_large_bytes(&self) -> usize {
        self.granted_large_bytes
    }

    /// Remaining large-page bytes available before falling back to 4 KB pages.
    pub const fn remaining_large_bytes(&self) -> usize {
        self.max_large_bytes.saturating_sub(self.granted_large_bytes)
    }

    /// Count of regions that requested large-page backing.
    pub const fn lp_requested(&self) -> u64 {
        self.lp_requested
    }

    /// Count of regions granted large-page backing.
    pub const fn lp_granted(&self) -> u64 {
        self.lp_granted
    }

    /// Count of regions that fell back to 4 KB pages.
    pub const fn lp_fallback(&self) -> u64 {
        self.lp_fallback
    }
}

/// Build a 4 KB page-rounded fallback `RegionAlloc` for `base_bytes`.
const fn small_fallback(base_bytes: usize) -> RegionAlloc {
    let rounded_bytes = match round_up_small(base_bytes) {
        Some(v) => v,
        None => base_bytes,
    };
    RegionAlloc { base_bytes, rounded_bytes, large_page_count: 0, used_large_pages: false }
}
