//! The fixture uses the connected socket directly, with the C receive seam left intact for tests.
use x4::crypto::Sha256Algorithm;
use x4::net::{self, SOCKET_ERROR, WSA_IO_PENDING, WSAETIMEDOUT, WSAEWOULDBLOCK};

use super::c_api as c;

/// Open a fresh provider and one-shot hash, releasing both on every path after creation.
pub fn digest(data: Option<&[u8]>, publish: impl FnOnce(&[u8; 32])) -> bool {
    let Some(provider) = Sha256Algorithm::open() else {
        return false;
    };
    let ok = provider.create_hash_once().is_some_and(|hash| {
        let mut raw = [0; 32];
        let ok = data.is_some_and(|bytes| hash.update(bytes)) && hash.finish(&mut raw);
        if ok {
            publish(&raw);
        }
        hash.destroy();
        ok
    });
    provider.close();
    ok
}

/// A full socket queue defers this exact packet to the next retransmission.
pub fn sent(count: i32, length: i32) -> bool {
    count == length || (count == SOCKET_ERROR && net::last_error() == WSAEWOULDBLOCK)
}

/// A timeout and a nonblocking receive both let the wait poll its guards again.
pub fn receive(tick: Option<u32>) -> Result<Option<i32>, ()> {
    let mut reply = [0; 256];
    let count = c::receive(&mut reply);
    if count == SOCKET_ERROR {
        return match net::last_error() {
            WSA_IO_PENDING | WSAETIMEDOUT | WSAEWOULDBLOCK => Ok(None),
            _ => Err(()),
        };
    }
    let current = tick.unwrap_or_else(|| c::completed() as u32);
    Ok(Some(c::reply(&reply, count as usize, current, tick.is_none())))
}
