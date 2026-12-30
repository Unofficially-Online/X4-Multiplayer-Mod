/* x4::net (the net lane's Windows calls in the Rust core) in the gate's own test build
 * (build_native_gate.py --test --rust): the Rust calls answer as the same Windows calls made from C, on
 * a loopback UDP socket with datagrams waiting and none, and on a closed socket; the clock lies between
 * two C readings; the constants are winsock2.h's; a Rust UDP socket against a C one (bind, names, sendto,
 * recvfrom, the wait on two sockets, close); an environment variable. Loopback only. */
#include "core/gate.c"
#ifdef NDEBUG
#undef NDEBUG
#endif
#include <assert.h>
#include "core/net/tests/test_udp_ready.h"

/* ---- The Rust side (src/native/rust/x4/src/net/selftest.rs) ---- */

uint64_t x4_test_net_tick(void);
int x4_test_net_queued(SOCKET s, u_long *queued);
int x4_test_net_error(void);
int x4_test_net_constant(int which);
int x4_test_net_send(SOCKET s, const char *data, size_t capacity, int length);
int x4_test_net_recv(SOCKET s, char *buffer, size_t capacity, int length);
int x4_test_net_random(unsigned char *out, size_t n);
unsigned x4_test_net_rng_flag(void);
SOCKET x4_test_net_open(void);
int x4_test_net_bind(SOCKET s, const struct sockaddr_in *at);
int x4_test_net_names(int peer, SOCKET s, struct sockaddr_in *at, int *n);
int x4_test_net_send_to(SOCKET s, const char *data, size_t capacity, int length,
                        const struct sockaddr_in *to);
int x4_test_net_recv_from(SOCKET s, char *buffer, size_t capacity, int length, struct sockaddr_in *from,
                          int *n);
int x4_test_net_close(SOCKET s);
int x4_test_net_wait(int top, SOCKET a, SOCKET b, long seconds, long microseconds);
unsigned x4_test_net_env(const char *name, char *out, unsigned size);
void x4_test_net_address(unsigned ip, unsigned short port, struct sockaddr_in *out);

/* C's FIONREAD answer and count, and Rust's, on `s`, read until two C readings agree (datagrams
 * arrive on their own time). */
static void test_xn_compare(SOCKET s, u_long *count) {
    u_long c_before = 0, c_after = 0, rs = 0x5a5a5a5a;
    int c_answer = 0, rs_answer = 0;
    for (int round = 0; round < 50; round++) {
        c_answer = ioctlsocket(s, FIONREAD, &c_before);
        rs_answer = x4_test_net_queued(s, &rs);
        int c_again = ioctlsocket(s, FIONREAD, &c_after);
        if (c_answer == c_again && c_before == c_after) {
            break;
        }
        Sleep(20);
    }
    assert(c_answer == 0 && rs_answer == 0);
    assert(rs == c_before && c_before == c_after);
    *count = rs;
}

static void test_xn_sockets(void) {
    WSADATA wsa;
    assert(WSAStartup(MAKEWORD(2, 2), &wsa) == 0);
    SOCKET s = socket(AF_INET, SOCK_DGRAM, IPPROTO_UDP);
    assert(s != INVALID_SOCKET);
    struct sockaddr_in at = {0};
    at.sin_family = AF_INET;
    at.sin_addr.s_addr = htonl(INADDR_LOOPBACK);
    assert(bind(s, (struct sockaddr *)&at, sizeof at) == 0);
    int at_n = sizeof at;
    assert(getsockname(s, (struct sockaddr *)&at, &at_n) == 0);
    u_long count = 1;
    test_xn_compare(s, &count);
    assert(count == 0);
    assert(test_udp_ready(s, s, &at));
    static const int sizes[] = {10, 200, 1, 1400};
    char data[1400];
    memset(data, 'x', sizeof data);
    for (int i = 0; i < 4; i++) {
        assert(sendto(s, data, sizes[i], 0, (struct sockaddr *)&at, sizeof at) == sizes[i]);
    }
    int seen = 0;
    for (int i = 0; i < 5; i++) {
        test_xn_compare(s, &count);
        if (count) {
            seen++;
            char in[1500];
            assert(recv(s, in, sizeof in, 0) > 0);
        }
    }
    assert(seen == 4);
    test_xn_compare(s, &count);
    assert(count == 0);
    /* a closed socket: both answer SOCKET_ERROR; Rust's last error is C's */
    closesocket(s);
    u_long c_count = 77, rs_count = 77;
    assert(ioctlsocket(s, FIONREAD, &c_count) == SOCKET_ERROR);
    int c_error = WSAGetLastError();
    WSASetLastError(0);
    assert(x4_test_net_queued(s, &rs_count) == SOCKET_ERROR);
    assert(WSAGetLastError() == c_error && x4_test_net_error() == c_error && c_error == WSAENOTSOCK);
    assert(rs_count == c_count);
    WSASetLastError(WSAEWOULDBLOCK);
    assert(x4_test_net_error() == WSAEWOULDBLOCK);
    WSACleanup();
    printf("x4 net: FIONREAD and the last Winsock error answer as C's (loopback datagrams %d, none, closed "
           "socket)\n",
           seen);
}

static void test_xn_clock_and_constants(void) {
    for (int i = 0; i < 1000; i++) {
        ULONGLONG before = GetTickCount64();
        uint64_t rs = x4_test_net_tick();
        ULONGLONG after = GetTickCount64();
        assert(before <= rs && rs <= after);
    }
    assert(x4_test_net_constant(0) == (int)FIONREAD);
    assert(x4_test_net_constant(1) == SOCKET_ERROR);
    assert(x4_test_net_constant(2) == WSAEWOULDBLOCK);
    assert(x4_test_net_constant(3) == WSAETIMEDOUT);
    printf("x4 net: the clock lies between two C readings; FIONREAD, SOCKET_ERROR, WSAEWOULDBLOCK, "
           "WSAETIMEDOUT "
           "are winsock2.h's\n");
}

/* Two loopback UDP sockets connected to each other. */
static void test_xn_pair(SOCKET *a, SOCKET *b) {
    struct sockaddr_in at[2];
    SOCKET s[2];
    for (int i = 0; i < 2; i++) {
        s[i] = socket(AF_INET, SOCK_DGRAM, IPPROTO_UDP);
        assert(s[i] != INVALID_SOCKET);
        memset(&at[i], 0, sizeof at[i]);
        at[i].sin_family = AF_INET;
        at[i].sin_addr.s_addr = htonl(INADDR_LOOPBACK);
        assert(bind(s[i], (struct sockaddr *)&at[i], sizeof at[i]) == 0);
        int n = sizeof at[i];
        assert(getsockname(s[i], (struct sockaddr *)&at[i], &n) == 0);
    }
    assert(connect(s[0], (struct sockaddr *)&at[1], sizeof at[1]) == 0);
    assert(connect(s[1], (struct sockaddr *)&at[0], sizeof at[0]) == 0);
    *a = s[0];
    *b = s[1];
}

/* A datagram cut by a small capacity: both answer SOCKET_ERROR with WSAEMSGSIZE and the same first bytes. */
static void test_xn_cut(SOCKET a, SOCKET b, const char *data) {
    char c_in[16], rs_in[16];
    memset(c_in, 0, sizeof c_in);
    memset(rs_in, 0, sizeof rs_in);
    assert(send(a, data, 100, 0) == 100 && send(a, data, 100, 0) == 100);
    assert(recv(b, c_in, 10, 0) == SOCKET_ERROR);
    int c_error = WSAGetLastError();
    assert(x4_test_net_recv(b, rs_in, sizeof rs_in, 10) == SOCKET_ERROR);
    assert(x4_test_net_error() == c_error && c_error == WSAEMSGSIZE);
    assert(!memcmp(c_in, rs_in, sizeof c_in));
}

static void test_xn_transfer(void) {
    WSADATA wsa;
    assert(WSAStartup(MAKEWORD(2, 2), &wsa) == 0);
    SOCKET a, b;
    test_xn_pair(&a, &b);
    char data[1400], in[1500];
    for (int i = 0; i < (int)sizeof data; i++) {
        data[i] = (char)(i * 7 + 3);
    }
    static const int sizes[] = {1, 300, 1400};
    for (int i = 0; i < 3; i++) {
        assert(x4_test_net_send(a, data, sizeof data, sizes[i]) == sizes[i]);
        assert(recv(b, in, sizeof in, 0) == sizes[i] && !memcmp(in, data, (size_t)sizes[i]));
        assert(send(a, data, sizes[i], 0) == sizes[i]);
        memset(in, 0, sizeof in);
        assert(x4_test_net_recv(b, in, sizeof in, (int)sizeof in) == sizes[i]);
        assert(!memcmp(in, data, (size_t)sizes[i]));
    }
    test_xn_cut(a, b, data);
    closesocket(a);
    closesocket(b);
    assert(send(a, data, 10, 0) == SOCKET_ERROR);
    int c_error = WSAGetLastError();
    assert(x4_test_net_send(a, data, sizeof data, 10) == SOCKET_ERROR && x4_test_net_error() == c_error);
    assert(recv(b, in, 10, 0) == SOCKET_ERROR);
    c_error = WSAGetLastError();
    assert(x4_test_net_recv(b, in, sizeof in, 10) == SOCKET_ERROR && x4_test_net_error() == c_error);
    assert(c_error == WSAENOTSOCK);
    WSACleanup();
    printf("x4 net: send and recv move the same bytes as C's both ways (1, 300, 1400 bytes), a cut datagram "
           "and a closed socket answer as C's\n");
}

static void test_xn_random(void) {
    unsigned char one[64], two[64], none[1] = {0x5a};
    assert(x4_test_net_rng_flag() == BCRYPT_USE_SYSTEM_PREFERRED_RNG);
    assert(x4_test_net_random(one, sizeof one) == 0 && x4_test_net_random(two, sizeof two) == 0);
    int zeros = 0;
    for (size_t i = 0; i < sizeof one; i++) {
        zeros += !one[i];
    }
    assert(zeros < 16 && memcmp(one, two, sizeof one));
    NTSTATUS c_status = BCryptGenRandom(NULL, none, 0, BCRYPT_USE_SYSTEM_PREFERRED_RNG);
    assert(x4_test_net_random(none, 0) == c_status && none[0] == 0x5a);
    printf("x4 net: BCryptGenRandom with the system generator: 64 fresh bytes twice, "
           "an empty request as C's\n");
}

/* C's select over a and b (FD_SET order a, b) with a time-out of ms. */
static int test_xn_select(SOCKET a, SOCKET b, long ms) {
    fd_set set;
    FD_ZERO(&set);
    FD_SET(a, &set);
    FD_SET(b, &set);
    struct timeval wait = {ms / 1000, ms % 1000 * 1000};
    SOCKET top = a > b ? a : b;
    return select((int)(top + 1), &set, NULL, NULL, &wait);
}

/* A Rust-opened socket and a C one bound to loopback; their names read both ways. */
static void test_xn_bound(SOCKET *a, SOCKET *b, struct sockaddr_in *at_a, struct sockaddr_in *at_b) {
    struct sockaddr_in c_at = {0}, rs_at;
    c_at.sin_family = AF_INET;
    c_at.sin_addr.s_addr = htonl(INADDR_LOOPBACK);
    x4_test_net_address(INADDR_LOOPBACK, 0, &rs_at);
    assert(sizeof rs_at == 16 && !memcmp(&rs_at, &c_at, sizeof c_at));
    *a = x4_test_net_open();
    *b = socket(AF_INET, SOCK_DGRAM, IPPROTO_UDP);
    assert(*a != INVALID_SOCKET && *b != INVALID_SOCKET);
    assert(x4_test_net_bind(*a, &rs_at) == 0 && bind(*b, (struct sockaddr *)&c_at, sizeof c_at) == 0);
    int na = sizeof *at_a, nb = sizeof *at_b, nc = sizeof c_at;
    assert(x4_test_net_names(0, *a, at_a, &na) == 0 && getsockname(*b, (struct sockaddr *)at_b, &nb) == 0);
    assert(getsockname(*a, (struct sockaddr *)&c_at, &nc) == 0 && !memcmp(&c_at, at_a, sizeof c_at) &&
           na == nc);
    assert(at_a->sin_port && at_b->sin_port);
}

static void test_xn_datagrams(void) {
    WSADATA wsa;
    assert(WSAStartup(MAKEWORD(2, 2), &wsa) == 0);
    SOCKET a, b;
    struct sockaddr_in at_a, at_b, from;
    test_xn_bound(&a, &b, &at_a, &at_b);
    SOCKET top = a > b ? a : b;
    assert(test_xn_select(a, b, 0) == 0 && x4_test_net_wait((int)(top + 1), a, b, 0, 0) == 0);
    char data[1400], in[1500];
    for (int i = 0; i < (int)sizeof data; i++) {
        data[i] = (char)(i * 5 + 1);
    }
    assert(x4_test_net_send_to(a, data, sizeof data, 700, &at_b) == 700);
    assert(x4_test_net_wait((int)(top + 1), a, b, 1, 0) == 1 && test_xn_select(a, b, 0) == 1);
    int n = sizeof from;
    assert(recvfrom(b, in, sizeof in, 0, (struct sockaddr *)&from, &n) == 700 && !memcmp(in, data, 700));
    assert(!memcmp(&from, &at_a, sizeof from));
    assert(sendto(b, data, 300, 0, (struct sockaddr *)&at_a, sizeof at_a) == 300);
    memset(&from, 0, sizeof from);
    memset(in, 0, sizeof in);
    n = sizeof from;
    assert(x4_test_net_recv_from(a, in, sizeof in, (int)sizeof in, &from, &n) == 300 &&
           !memcmp(in, data, 300));
    assert(!memcmp(&from, &at_b, sizeof from) && n == (int)sizeof from);
    assert(x4_test_net_wait((int)(top + 1), a, a, 0, 20000) == 0); /* a given twice: FD_SET keeps one */
    int c_peer = sizeof from, rs_peer = sizeof from;
    assert(getpeername(a, (struct sockaddr *)&from, &c_peer) == SOCKET_ERROR);
    int c_error = WSAGetLastError();
    assert(x4_test_net_names(1, a, &from, &rs_peer) == SOCKET_ERROR && x4_test_net_error() == c_error);
    assert(x4_test_net_close(a) == 0 && closesocket(b) == 0);
    assert(x4_test_net_close(a) == SOCKET_ERROR && x4_test_net_error() == WSAENOTSOCK);
    WSACleanup();
    printf("x4 net: a Rust UDP socket binds, names itself, sends to and receives from a C one with "
           "the sender's address; the wait on two sockets and the closes answer as C's\n");
}

static void test_xn_connected_names(void) {
    WSADATA wsa;
    assert(WSAStartup(MAKEWORD(2, 2), &wsa) == 0);
    SOCKET a, b;
    test_xn_pair(&a, &b);
    struct sockaddr_in c_at, rs_at;
    int c_n = sizeof c_at, rs_n = sizeof rs_at;
    memset(&rs_at, 0x5a, sizeof rs_at);
    assert(getpeername(a, (struct sockaddr *)&c_at, &c_n) == 0);
    assert(x4_test_net_names(1, a, &rs_at, &rs_n) == 0 && !memcmp(&c_at, &rs_at, sizeof c_at) && c_n == rs_n);
    closesocket(a);
    closesocket(b);
    WSACleanup();
    printf("x4 net: the connected peer's name is C's\n");
}

static void test_xn_environment(void) {
    char c_out[64], rs_out[64], small[4];
    assert(SetEnvironmentVariableA("X4_TEST_NET_VALUE", "value123"));
    DWORD c = GetEnvironmentVariableA("X4_TEST_NET_VALUE", c_out, sizeof c_out);
    assert(x4_test_net_env("X4_TEST_NET_VALUE", rs_out, sizeof rs_out) == c && c == 8 &&
           !strcmp(c_out, rs_out));
    assert(x4_test_net_env("X4_TEST_NET_VALUE", small, sizeof small) ==
           GetEnvironmentVariableA("X4_TEST_NET_VALUE", small, sizeof small));
    assert(SetEnvironmentVariableA("X4_TEST_NET_VALUE", NULL));
    SetLastError(0);
    assert(x4_test_net_env("X4_TEST_NET_VALUE", rs_out, sizeof rs_out) == 0);
    assert(GetLastError() == ERROR_ENVVAR_NOT_FOUND);
    printf("x4 net: an environment variable set, too long for the buffer and unset reads as C's\n");
}

int main(void) {
    test_xn_clock_and_constants();
    test_xn_sockets();
    test_xn_transfer();
    test_xn_random();
    test_xn_datagrams();
    test_xn_connected_names();
    test_xn_environment();
    printf("x4 net tests PASS\n");
    return 0;
}
