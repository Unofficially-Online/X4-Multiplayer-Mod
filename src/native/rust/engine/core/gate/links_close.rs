//! The relay link's end: the peer links closed, then the relay's socket, taken once by an exchange (any thread may
//! close; only the one that took it closes the socket and ends Winsock). The socket and the Windows calls stay C's
//! (a test program puts its own closesocket / WSACleanup around the unit).
use super::c_api;
use super::types::INVALID_SOCKET;

/// C's close_connection: the peer links, then the relay's socket once.
pub fn close_connection() {
    c_api::peer_close_c();
    let owned = c_api::connection_take_c();
    if owned != INVALID_SOCKET {
        x4::ahead::settle(x4::ahead::SENDS); // it may send with this socket still (core/net/bulk_lane.h)
        c_api::socket_close_c(owned);
        c_api::sockets_cleanup_c();
    }
}
