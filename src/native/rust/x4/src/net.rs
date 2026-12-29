//! The few Windows network, clock and environment calls the net lane's Rust makes (Winsock 2, kernel32, bcrypt;
//! GetEnvironmentVariableA because os.rs lacks it), declared by hand: the
//! C unit's link already brings ws2_32 and kernel32. Written by the net lane (RESHAPE\CORE-REQUESTS.md "net:
//! x4::crypto and x4::net"). A socket is C's SOCKET value, passed through unchanged; answers are Winsock's own.

mod selftest;

/// C's `SOCKET` (an unsigned pointer-sized handle value).
pub type Socket = usize;

/// `FIONREAD` of winsock2.h: ioctlsocket's "bytes waiting to be read" request (`_IOR('f', 127, u_long)`).
pub const FIONREAD: i32 = 0x4004_667f;
/// `SOCKET_ERROR` of winsock2.h: a failed call's answer.
pub const SOCKET_ERROR: i32 = -1;
/// `WSA_IO_PENDING` of winsock2.h (`ERROR_IO_PENDING`): what Windows answers now and then for a `recv` whose time limit
/// (SO_RCVTIMEO) runs out in the very moment something arrives. A time-out, not a fault: on 24 Dec one such answer on the
/// gate's own local socket ended a player's session (why=socket recv_err=997).
pub const WSA_IO_PENDING: i32 = 997;
/// `WSAEINTR` of winsock2.h: an interrupted blocking call.
pub const WSAEINTR: i32 = 10004;
/// `WSAEWOULDBLOCK` of winsock2.h: a non-blocking call found nothing to do.
pub const WSAEWOULDBLOCK: i32 = 10035;
/// `WSAENOTSOCK` of winsock2.h: socket operation on a closed or invalid handle.
pub const WSAENOTSOCK: i32 = 10038;
/// `WSAEMSGSIZE` of winsock2.h: datagram larger than the receive buffer.
pub const WSAEMSGSIZE: i32 = 10040;
/// `WSAENETDOWN` of winsock2.h: transient network-down error (interface reset / roam).
pub const WSAENETDOWN: i32 = 10050;
/// `WSAENETUNREACH` of winsock2.h: transient network-unreachable ICMP answer.
pub const WSAENETUNREACH: i32 = 10051;
/// `WSAENETRESET` of winsock2.h: transient network drop or reset.
pub const WSAENETRESET: i32 = 10052;
/// `WSAECONNABORTED` of winsock2.h: transient local software-caused connection abort.
pub const WSAECONNABORTED: i32 = 10053;
/// `WSAECONNRESET` of winsock2.h: remote UDP port returned ICMP port unreachable.
pub const WSAECONNRESET: i32 = 10054;
/// `WSAENOBUFS` of winsock2.h: transient OS socket buffer exhaustion.
pub const WSAENOBUFS: i32 = 10055;
/// `WSAETIMEDOUT` of winsock2.h: a blocking call's time-out ran out.
pub const WSAETIMEDOUT: i32 = 10060;
/// `WSAECONNREFUSED` of winsock2.h: remote UDP port returned ICMP unreachable / refused.
pub const WSAECONNREFUSED: i32 = 10061;
/// `WSAEHOSTUNREACH` of winsock2.h: transient host-unreachable ICMP answer.
pub const WSAEHOSTUNREACH: i32 = 10065;
/// Consecutive recoverable UDP `recv` errors allowed before escalating to fatal `STOP_SOCKET`.
pub const RECV_TRANSIENT_LIMIT: u32 = 64;

/// Whether a UDP `recv` error is an expected idle / poll result (bounded by session timeout, not error streak).
pub const fn is_idle_recv_error(error: i32) -> bool {
    matches!(error, WSAETIMEDOUT | WSAEWOULDBLOCK | WSAEINTR)
}

/// Whether a UDP `recv` error is a recoverable OS/ICMP socket error that should retry up to `RECV_TRANSIENT_LIMIT`.
pub const fn is_recoverable_recv_error(error: i32) -> bool {
    matches!(
        error,
        WSA_IO_PENDING
            | WSAEMSGSIZE
            | WSAENETDOWN
            | WSAENETUNREACH
            | WSAENETRESET
            | WSAECONNABORTED
            | WSAECONNRESET
            | WSAENOBUFS
            | WSAECONNREFUSED
            | WSAEHOSTUNREACH
    )
}

/// Whether a UDP `recv` error is transient and non-fatal on a single datagram.
pub const fn is_transient_recv_error(error: i32) -> bool {
    is_idle_recv_error(error) || is_recoverable_recv_error(error)
}

/// Short diagnostic label for a fatal UDP `recv` error code.
pub const fn recv_error_label(error: i32) -> &'static core::ffi::CStr {
    match error {
        WSA_IO_PENDING => c"socket_iopending",
        WSAEMSGSIZE => c"socket_msgsize",
        WSAENETDOWN => c"socket_netdown",
        WSAENETUNREACH => c"socket_netunreach",
        WSAENETRESET => c"socket_netreset",
        WSAECONNABORTED => c"socket_connaborted",
        WSAECONNRESET => c"socket_connreset",
        WSAENOBUFS => c"socket_nobufs",
        WSAECONNREFUSED => c"socket_connrefused",
        WSAEHOSTUNREACH => c"socket_hostunreach",
        WSAENOTSOCK => c"socket_notsock",
        0 => c"socket_zero",
        _ => c"socket",
    }
}

/// `BCRYPT_USE_SYSTEM_PREFERRED_RNG` of bcrypt.h: BCryptGenRandom with the system's generator (no handle).
pub const BCRYPT_USE_SYSTEM_PREFERRED_RNG: u32 = 0x0000_0002;

/// `INVALID_SOCKET` of winsock2.h: no socket.
pub const INVALID_SOCKET: Socket = usize::MAX;
/// `AF_INET` of winsock2.h: IPv4.
pub const AF_INET: u16 = 2;
/// `SOCK_DGRAM` of winsock2.h: datagrams.
pub const SOCK_DGRAM: i32 = 2;
/// `IPPROTO_UDP` of winsock2.h: UDP.
pub const IPPROTO_UDP: i32 = 17;
/// `INADDR_LOOPBACK` of winsock2.h, host byte order: 127.0.0.1.
pub const INADDR_LOOPBACK: u32 = 0x7f00_0001;
/// `INADDR_ANY` of winsock2.h: every local address.
pub const INADDR_ANY: u32 = 0;
/// `SOL_SOCKET` of winsock2.h: options of the socket itself.
const SOL_SOCKET: i32 = 0xffff;
/// `SO_RCVTIMEO` of winsock2.h: how long a blocking receive waits, a DWORD of milliseconds.
const SO_RCVTIMEO: i32 = 0x1006;
/// `SIO_UDP_CONNRESET` of mstcpip.h: whether a refused port at the other end fails the next receive.
const SIO_UDP_CONNRESET: u32 = 0x9800_000c;
/// `FD_SETSIZE` of winsock2.h: sockets an fd_set holds.
pub const FD_SETSIZE: usize = 64;

/// C's `struct sockaddr_in` (16 bytes) as Winsock stores it: the port and the address in network byte order.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SocketAddress {
    /// sin_family (AF_INET).
    pub family: u16,
    /// sin_port, network byte order.
    pub port: u16,
    /// sin_addr.s_addr, network byte order.
    pub address: u32,
    /// sin_zero.
    pub zero: [u8; 8],
}

impl SocketAddress {
    /// All zero (C's memset).
    pub const ZERO: SocketAddress = SocketAddress { family: 0, port: 0, address: 0, zero: [0; 8] };

    /// An AF_INET address from a host-order IPv4 address and port (C's htonl / htons), the rest zero.
    pub const fn ipv4(ip: u32, port: u16) -> SocketAddress {
        SocketAddress { family: AF_INET, port: port.to_be(), address: ip.to_be(), zero: [0; 8] }
    }

    /// The IPv4 address in host byte order (C's ntohl).
    pub const fn ip(&self) -> u32 {
        u32::from_be(self.address)
    }

    /// The port in host byte order (C's ntohs).
    pub const fn port_number(&self) -> u16 {
        u16::from_be(self.port)
    }
}

/// C's `struct timeval` of winsock2.h (two longs).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct TimeValue {
    /// tv_sec.
    pub seconds: i32,
    /// tv_usec.
    pub microseconds: i32,
}

/// C's `fd_set` of winsock2.h: a count and up to FD_SETSIZE sockets.
#[repr(C)]
struct FdSet {
    /// fd_count.
    count: u32,
    /// fd_array.
    sockets: [Socket; FD_SETSIZE],
}

#[cfg(windows)]
unsafe extern "system" {
    fn GetTickCount64() -> u64;
    fn ioctlsocket(socket: Socket, command: i32, argument: *mut u32) -> i32;
    fn WSAGetLastError() -> i32;
    fn send(socket: Socket, data: *const u8, length: i32, flags: i32) -> i32;
    fn recv(socket: Socket, buffer: *mut u8, length: i32, flags: i32) -> i32;
    fn BCryptGenRandom(algorithm: *mut core::ffi::c_void, buffer: *mut u8, length: u32, flags: u32) -> i32;
    fn socket(family: i32, kind: i32, protocol: i32) -> Socket;
    fn bind(socket: Socket, address: *const SocketAddress, length: i32) -> i32;
    fn getpeername(socket: Socket, address: *mut SocketAddress, length: *mut i32) -> i32;
    fn getsockname(socket: Socket, address: *mut SocketAddress, length: *mut i32) -> i32;
    fn sendto(
        socket: Socket,
        data: *const u8,
        length: i32,
        flags: i32,
        to: *const SocketAddress,
        size: i32,
    ) -> i32;
    fn recvfrom(
        socket: Socket,
        buffer: *mut u8,
        length: i32,
        flags: i32,
        from: *mut SocketAddress,
        size: *mut i32,
    ) -> i32;
    fn closesocket(socket: Socket) -> i32;
    fn connect(socket: Socket, address: *const SocketAddress, length: i32) -> i32;
    fn setsockopt(socket: Socket, level: i32, name: i32, value: *const u32, length: i32) -> i32;
    fn WSAIoctl(
        socket: Socket,
        code: u32,
        input: *const i32,
        input_bytes: u32,
        output: *mut core::ffi::c_void,
        output_bytes: u32,
        returned: *mut u32,
        overlapped: *mut core::ffi::c_void,
        completion: *mut core::ffi::c_void,
    ) -> i32;
    fn select(
        top: i32,
        readable: *mut FdSet,
        writable: *mut FdSet,
        failed: *mut FdSet,
        wait: *const TimeValue,
    ) -> i32;
    fn GetEnvironmentVariableA(name: *const core::ffi::c_char, out: *mut u8, size: u32) -> u32;
    fn SetEnvironmentVariableA(name: *const core::ffi::c_char, value: *const core::ffi::c_char) -> i32;
}
#[cfg(not(windows))]
use crate::platform::win32::{
    BCryptGenRandom, GetEnvironmentVariableA, GetTickCount64, WSAGetLastError, WSAIoctl, bind, closesocket,
    connect, getpeername, getsockname, ioctlsocket, recv, recvfrom, select, send, sendto, setsockopt, socket,
};

/// sizeof(struct sockaddr_in).
const ADDRESS_BYTES: i32 = core::mem::size_of::<SocketAddress>() as i32;

/// GetTickCount64: milliseconds since Windows started.
#[inline]
pub fn tick_count_ms() -> u64 {
    // SAFETY: no arguments.
    unsafe { GetTickCount64() }
}

/// `ioctlsocket(socket, FIONREAD, queued)`: 0 with the bytes waiting in `queued`, or SOCKET_ERROR (then
/// `last_error` says why and `queued` is as Winsock left it).
#[inline]
pub fn bytes_queued(socket: Socket, queued: &mut u32) -> i32 {
    // SAFETY: Winsock checks the socket value; it writes one u_long through the exclusive reference.
    unsafe { ioctlsocket(socket, FIONREAD, queued) }
}

/// WSAGetLastError: this thread's last Winsock error.
#[inline]
pub fn last_error() -> i32 {
    // SAFETY: no arguments.
    unsafe { WSAGetLastError() }
}

/// `send(socket, data, length, 0)` (C passes its size_t length cast to int: `length` is that int, at most
/// `data.len()` when positive): the bytes sent, or SOCKET_ERROR (then `last_error` says why).
#[inline]
pub fn send_bytes(socket: Socket, data: &[u8], length: i32) -> i32 {
    assert!(
        usize::try_from(length).map_or(true, |n| n <= data.len()),
        "x4::net::send_bytes: length past the data"
    );
    // SAFETY: Winsock reads at most `length` bytes of `data` (checked above; a negative length reads nothing).
    unsafe { send(socket, data.as_ptr(), length, 0) }
}

/// `recv(socket, buffer, capacity, 0)` (C's int capacity, at most `buffer.len()` when positive): the bytes
/// received, 0 at an orderly close, or SOCKET_ERROR (then `last_error` says why; a datagram larger than `capacity`
/// is cut and answered SOCKET_ERROR with WSAEMSGSIZE, as Winsock does).
#[inline]
pub fn recv_bytes(socket: Socket, buffer: &mut [u8], capacity: i32) -> i32 {
    assert!(
        usize::try_from(capacity).map_or(true, |n| n <= buffer.len()),
        "x4::net::recv_bytes: capacity past the buffer"
    );
    // SAFETY: Winsock writes at most `capacity` bytes into `buffer` (checked above; a negative capacity writes none).
    unsafe { recv(socket, buffer.as_mut_ptr(), capacity, 0) }
}

/// `BCryptGenRandom(NULL, out, length, BCRYPT_USE_SYSTEM_PREFERRED_RNG)` over all of `out` (C's ULONG length: at
/// most 4 GiB, the caller refuses more): the NTSTATUS (>= 0 success).
#[inline]
pub fn random_bytes(out: &mut [u8]) -> i32 {
    let length = u32::try_from(out.len()).expect("x4::net::random_bytes: over 4 GiB");
    // SAFETY: the system generator fills exactly `length` bytes of `out`; no algorithm handle with this flag.
    unsafe {
        BCryptGenRandom(core::ptr::null_mut(), out.as_mut_ptr(), length, BCRYPT_USE_SYSTEM_PREFERRED_RNG)
    }
}

/// `socket(AF_INET, SOCK_DGRAM, IPPROTO_UDP)`: a new UDP socket, or INVALID_SOCKET (then `last_error` says why).
#[inline]
pub fn open_udp() -> Socket {
    // SAFETY: no pointers.
    unsafe { socket(i32::from(AF_INET), SOCK_DGRAM, IPPROTO_UDP) }
}

/// A new UDP socket that speaks to `to` alone, whose blocking receive ends after `receive_ms`; a refused port at the
/// other end is no error of its receives (SIO_UDP_CONNRESET off). INVALID_SOCKET when any of it failed.
pub fn open_udp_to(to: &SocketAddress, receive_ms: u32) -> Socket {
    let new = open_udp();
    if new == INVALID_SOCKET {
        return new;
    }
    let (off, mut returned) = (0i32, 0u32);
    let none = core::ptr::null_mut();
    // SAFETY: Winsock reads the 4-byte flag and timeout and the 16-byte address through the references during the calls.
    let is_ready = unsafe {
        WSAIoctl(new, SIO_UDP_CONNRESET, &off, 4, none, 0, &mut returned, none, none);
        setsockopt(new, SOL_SOCKET, SO_RCVTIMEO, &receive_ms, 4) == 0 && connect(new, to, ADDRESS_BYTES) == 0
    };
    if is_ready {
        new
    } else {
        close(new);
        INVALID_SOCKET
    }
}

/// `bind(socket, address, sizeof(struct sockaddr_in))`: 0, or SOCKET_ERROR.
#[inline]
pub fn bind_to(socket: Socket, address: &SocketAddress) -> i32 {
    // SAFETY: Winsock reads the 16-byte address through the reference.
    unsafe { bind(socket, address, ADDRESS_BYTES) }
}

/// `getpeername(socket, address, length)`: 0 with the connected peer's address, or SOCKET_ERROR.
#[inline]
pub fn peer_address(socket: Socket, address: &mut SocketAddress, length: &mut i32) -> i32 {
    assert!(*length <= ADDRESS_BYTES, "x4::net::peer_address: length past the address");
    // SAFETY: Winsock writes at most `*length` (<= 16) bytes into the address and the length back.
    unsafe { getpeername(socket, address, length) }
}

/// `getsockname(socket, address, length)`: 0 with the socket's own address, or SOCKET_ERROR.
#[inline]
pub fn local_address(socket: Socket, address: &mut SocketAddress, length: &mut i32) -> i32 {
    assert!(*length <= ADDRESS_BYTES, "x4::net::local_address: length past the address");
    // SAFETY: Winsock writes at most `*length` (<= 16) bytes into the address and the length back.
    unsafe { getsockname(socket, address, length) }
}

/// `sendto(socket, data, length, 0, to, sizeof(struct sockaddr_in))` (C's int length, at most `data.len()` when
/// positive): the bytes sent, or SOCKET_ERROR.
#[inline]
pub fn send_to(socket: Socket, data: &[u8], length: i32, to: &SocketAddress) -> i32 {
    assert!(
        usize::try_from(length).map_or(true, |n| n <= data.len()),
        "x4::net::send_to: length past the data"
    );
    // SAFETY: Winsock reads at most `length` bytes of `data` (checked above) and the 16-byte address.
    unsafe { sendto(socket, data.as_ptr(), length, 0, to, ADDRESS_BYTES) }
}

/// `recvfrom(socket, buffer, capacity, 0, from, from_length)` (C's int capacity, at most `buffer.len()` when
/// positive): the bytes received with the sender's address, or SOCKET_ERROR.
#[inline]
pub fn recv_from(
    socket: Socket,
    buffer: &mut [u8],
    capacity: i32,
    from: &mut SocketAddress,
    from_length: &mut i32,
) -> i32 {
    assert!(
        usize::try_from(capacity).map_or(true, |n| n <= buffer.len()),
        "x4::net::recv_from: capacity past the buffer"
    );
    assert!(*from_length <= ADDRESS_BYTES, "x4::net::recv_from: length past the address");
    // SAFETY: Winsock writes at most `capacity` bytes into `buffer` and at most `*from_length` (<= 16) into `from`.
    unsafe { recvfrom(socket, buffer.as_mut_ptr(), capacity, 0, from, from_length) }
}

/// `closesocket(socket)`: 0, or SOCKET_ERROR.
#[inline]
pub fn close(socket: Socket) -> i32 {
    // SAFETY: no pointers; Winsock checks the socket value.
    unsafe { closesocket(socket) }
}

/// `select(top, &readable, NULL, NULL, &wait)` over `sockets` added in order by FD_SET (a socket already in the
/// set or past FD_SETSIZE is skipped, as the macro does): the sockets readable, 0 on time-out, or SOCKET_ERROR.
pub fn wait_readable(top: i32, sockets: &[Socket], wait: &TimeValue) -> i32 {
    let mut set = FdSet { count: 0, sockets: [0; FD_SETSIZE] };
    for &s in sockets {
        let held = &set.sockets[..set.count as usize];
        if !held.contains(&s) && (set.count as usize) < FD_SETSIZE {
            set.sockets[set.count as usize] = s;
            set.count += 1;
        }
    }
    // SAFETY: Winsock reads and rewrites the set and reads the time value; the other sets are NULL.
    unsafe { select(top, &mut set, core::ptr::null_mut(), core::ptr::null_mut(), wait) }
}

/// `GetEnvironmentVariableA(name, out, out.len())`: the value's length without its 0 when it fit, the size
/// needed when it did not, 0 when unset (then `os::last_error` says ERROR_ENVVAR_NOT_FOUND).
pub fn environment_variable(name: &core::ffi::CStr, out: &mut [u8]) -> u32 {
    let size = u32::try_from(out.len()).expect("x4::net::environment_variable: over 4 GiB");
    // SAFETY: Windows reads the 0-terminated name and writes at most `size` bytes into `out`.
    unsafe { GetEnvironmentVariableA(name.as_ptr(), out.as_mut_ptr(), size) }
}

/// `SetEnvironmentVariableA(name, value)` for this process, None: the variable is removed; false when the system
/// refuses (Windows also when there was none to remove).
#[cfg(windows)]
pub fn set_environment_variable(name: &core::ffi::CStr, value: Option<&core::ffi::CStr>) -> bool {
    let value = value.map_or(core::ptr::null(), core::ffi::CStr::as_ptr);
    // SAFETY: Windows reads the 0-terminated texts; a NULL value removes the variable.
    unsafe { SetEnvironmentVariableA(name.as_ptr(), value) != 0 }
}
/// The same by setenv and unsetenv.
#[cfg(not(windows))]
pub fn set_environment_variable(name: &core::ffi::CStr, value: Option<&core::ffi::CStr>) -> bool {
    use crate::platform::libc::{setenv, unsetenv};
    // SAFETY: the C library reads the 0-terminated texts and copies them.
    unsafe {
        match value {
            Some(value) => setenv(name.as_ptr(), value.as_ptr(), 1) == 0,
            None => unsetenv(name.as_ptr()) == 0,
        }
    }
}
