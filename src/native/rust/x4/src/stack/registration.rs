//! Add, replace and retire the permanent records that Windows returns to the guarded walk.
use core::ffi::{CStr, c_char};
use core::ptr;
use core::sync::atomic::Ordering;

use crate::sync;
use crate::thunk::registration::{Function, RtlAddFunctionTable};

use super::arena;
use super::runtime::{Entry, Runtime, x4uw_unwind_fast_new_epoch, x4uw_unwind_reach};

#[cfg(windows)]
unsafe extern "system" {
    /// Revoke a previously registered table before its code page goes away.
    fn RtlDeleteFunctionTable(function: *mut Function) -> u8;
}
#[cfg(not(windows))]
use crate::platform::win32::RtlDeleteFunctionTable;

/// The prepared metadata lives in the engine's private buffer until publish returns.
struct Request<'a> {
    image: *const u8,
    name: *const c_char,
    begin: *const u8,
    size: u32,
    site: u32,
    info: &'a [u8],
    root: u32,
}

/// An exact match returns immediately, without repeating lookup or the test notification.
enum Selection {
    Existing(*mut Entry),
    New(*mut Entry),
}

/// Keep the same critical section on every normal return, including refusal.
fn locked<T>(state: &Runtime, body: impl FnOnce() -> T) -> T {
    // SAFETY: the C gate permanently owns this initialized lock.
    unsafe { sync::AcquireSRWLockExclusive(state.lock) };
    let answer = body();
    // SAFETY: this thread has just acquired the same lock.
    unsafe { sync::ReleaseSRWLockExclusive(state.lock) };
    answer
}

/// Remove only an active record. Its memory stays in place for readers already crossing the stub.
fn retire(entry: *mut Entry) {
    // SAFETY: the registry lock protects the added flag and the function record is the first field.
    unsafe {
        if (*entry).added != 0 {
            RtlDeleteFunctionTable(entry.cast::<Function>());
            (*entry).added = 0;
            x4uw_unwind_fast_new_epoch();
        }
    }
}

/// Drop the entries beginning on a page before its owner frees it.
#[unsafe(no_mangle)]
extern "C" fn x4b5_page_free(state: &Runtime, page: *const u8, size: usize) {
    locked(state, || {
        let mut i = 0;
        while i < state.count.load(Ordering::Relaxed) {
            let entry = state.entries.wrapping_add(i as usize);
            // SAFETY: the published count covers this permanent entry and the lock prevents replacement.
            if unsafe {
                (*entry).added != 0 && (*entry).begin >= page && (*entry).begin < page.wrapping_add(size)
            } {
                retire(entry);
            }
            i += 1;
        }
    });
}

impl Request<'_> {
    /// The identity includes the exact bytes, but not the diagnostic name or the original operation list.
    fn matches(&self, entry: *mut Entry) -> bool {
        // SAFETY: under the registry lock a live info pointer covers the published length.
        unsafe {
            (*entry).begin == self.begin
                && (*entry).size == self.size
                && (*entry).site == self.site
                && (*entry).image == self.image
                && (*entry).added != 0
                && (*entry).info_size as usize == self.info.len()
                && core::slice::from_raw_parts((*entry).info, self.info.len()) == self.info
        }
    }

    /// Prefer the same inactive address, then an inactive uncrossed record, then extend the used prefix.
    fn select(&self, state: &Runtime) -> Result<Selection, &'static CStr> {
        let used = state.count.load(Ordering::Relaxed);
        let mut same = None;
        for i in 0..used {
            let entry = state.entries.wrapping_add(i as usize);
            if self.matches(entry) {
                return Ok(Selection::Existing(entry));
            }
            // SAFETY: all indices below used name permanent entries. No entry is borrowed across retirement.
            unsafe {
                if (*entry).added != 0
                    && (*entry).begin < self.begin.wrapping_add(self.size as usize)
                    && self.begin < (*entry).begin.wrapping_add((*entry).size as usize)
                {
                    retire(entry);
                }
                if same.is_none() && (*entry).added == 0 && (*entry).begin == self.begin {
                    same = Some(entry);
                }
            }
        }
        if let Some(entry) = same {
            return Ok(Selection::New(entry));
        }
        for i in 0..used {
            let entry = state.entries.wrapping_add(i as usize);
            // SAFETY: as above, crossed is the interlocked counter shared with concurrent walks.
            if unsafe { (*entry).added == 0 && (*entry).crossed.load(Ordering::Relaxed) == 0 } {
                return Ok(Selection::New(entry));
            }
        }
        if used >= 1024 {
            return Err(c"entries");
        }
        let entry = state.entries.wrapping_add(used as usize);
        state.count.swap(used + 1, Ordering::SeqCst);
        Ok(Selection::New(entry))
    }

    /// Preserve an existing allocation when it is large enough, still reachable, and at or above the new start (or the
    /// same start's): from below, the record's range would cover every stub in between under Wine.
    fn metadata(&self, state: &Runtime, entry: *mut Entry) -> Option<*mut u8> {
        // SAFETY: only the locked writer replaces this permanent record's info fields.
        let (at, size, begin) = unsafe { ((*entry).info, (*entry).info_size, (*entry).begin) };
        let above = at.cast_const() >= self.begin || begin == self.begin;
        if !at.is_null()
            && size as usize >= self.info.len()
            && above
            && x4uw_unwind_reach(at, self.begin) != 0
        {
            return Some(at);
        }
        arena::room(state, self.begin, self.info.len() as u32)
    }

    /// Set the base to the lower of code and metadata and publish only after Windows accepts the record.
    fn install(&self, state: &Runtime) -> Result<Selection, &'static CStr> {
        let selection = self.select(state)?;
        let Selection::New(entry) = selection else {
            return Ok(selection);
        };
        let at = self.metadata(state, entry).ok_or(c"arena")?;
        // SAFETY: the reserved range is large enough and disjoint from the engine's private buffer.
        unsafe { ptr::copy_nonoverlapping(self.info.as_ptr(), at, self.info.len()) };
        let low = (at as usize).min(self.begin as usize);
        let end = (self.begin as usize).wrapping_add(self.size as usize);
        let high = (at as usize).wrapping_add(self.info.len()).max(end);
        if high.wrapping_sub(low) >= 0xffff_0000 {
            return Err(c"reach");
        }
        // SAFETY: the lock reserves this inactive entry, kept for the lifetime of every registration.
        unsafe {
            (*entry).base = low as u64;
            (*entry).name = self.name;
            (*entry).begin = self.begin;
            (*entry).size = self.size;
            (*entry).site = self.site;
            (*entry).root = self.root;
            (*entry).image = self.image;
            (*entry).info = at;
            (*entry).info_size = self.info.len() as u32;
            (*entry).function = Function {
                begin: (self.begin as usize - low) as u32,
                end: end.wrapping_sub(low) as u32,
                data: (at as usize - low) as u32,
            };
            (*entry).crossed.swap(0, Ordering::SeqCst);
            (*entry).odd.swap(0, Ordering::SeqCst);
            if RtlAddFunctionTable(entry.cast::<Function>(), 1, (*entry).base) == 0 {
                return Err(c"add");
            }
            (*entry).added = 1;
        }
        x4uw_unwind_fast_new_epoch();
        Ok(selection)
    }

    /// A failed post-registration lookup revokes this entry, unlike a permanent thunk registration.
    fn publish(
        &self,
        state: &Runtime,
        ops: *const u8,
        count: u32,
        table: i32,
    ) -> Result<*mut Entry, &'static CStr> {
        let entry = match locked(state, || self.install(state))? {
            Selection::Existing(entry) => return Ok(entry),
            Selection::New(entry) => entry,
        };
        let covers = |pc| {
            let mut found = 0;
            super::windows_lookup(pc, &mut found) == entry.cast()
                // SAFETY: permanent storage, read the base after each lookup just as the C check does.
                && unsafe { found == (&raw const (*entry).base).read_volatile() }
        };
        let start = self.begin as u64;
        if !covers(start) || !covers(start.wrapping_add(self.size.into()).wrapping_sub(1)) {
            locked(state, || retire(entry));
            return Err(c"lookup");
        }
        // SAFETY: the C hook variable is permanent. Tests install it before any callbacks are possible.
        if let Some(added) = unsafe { state.hook.read() } {
            added(entry, ops, count, i32::from(table > 0));
        }
        Ok(entry)
    }
}

/// A failure reason becomes visible after releasing the lock, even if a count was already extended.
#[unsafe(no_mangle)]
extern "C" fn x4b5_publish(
    state: &Runtime,
    image: *const u8,
    name: *const c_char,
    begin: *const u8,
    size: u32,
    site: u32,
    ops: *const u8,
    count: u32,
    info: *const u8,
    info_size: u32,
    root: u32,
    table: i32,
) -> *mut Entry {
    // SAFETY: the engine supplies its complete private metadata buffer for the duration of publication.
    let info = unsafe { core::slice::from_raw_parts(info, info_size as usize) };
    let request = Request { image, name, begin, size, site, info, root };
    request.publish(state, ops, count, table).unwrap_or_else(|why| {
        // SAFETY: the C diagnostic pointer receives a permanent NUL-terminated string.
        unsafe { state.why.write(why.as_ptr()) };
        ptr::null_mut()
    })
}
