"""A player's bad line on 127.0.0.1: a TCP way to a server that carries so many bytes a second each way, is late, loses
packets, and is cut for some seconds. Nothing of the PC's own network is touched. Not a test module itself."""
import os
import random
import select
import socket
import threading
import time
from collections import deque

BLOCK = 16 * 1024
# What the sender's PC takes before the line has carried it. The launcher asks for a send buffer of 4 MiB: Windows gives it,
# Linux gives some 400 KB, so there the rest of it is here.
HELD = 256 * 1024 if os.name == 'nt' else 3600 * 1024


class Line:
    """with Line(port, up=bytes a second, down=.., delay=seconds one way, jitter=.., loss=0.05) as line: line.port is the way
    to `port`. cut(seconds, dead): nothing comes through for so long; dead: the connections of before never speak again (a
    router that got a new address), else they go on. carried: bytes that arrived, up and down. held: what it takes from a
    sender before the line has carried it."""

    def __init__(self, port, up=None, down=None, delay=0.0, jitter=0.0, loss=0.0, seed=1, held=HELD):
        self.to, self.rate, self.delay, self.jitter, self.loss = port, {'up': up, 'down': down}, delay, jitter, loss
        self.held = held
        self.carried, self.free, self.lock = {'up': 0, 'down': 0}, {'up': 0.0, 'down': 0.0}, threading.Lock()
        self.cut_until, self.dead_before, self.ended, self.random = 0.0, 0.0, threading.Event(), random.Random(seed)
        self.sockets, self.connections = [], 0
        self.listener = socket.socket()
        self.listener.setsockopt(socket.SOL_SOCKET, socket.SO_RCVBUF, 128 * 1024)
        self.listener.bind(('127.0.0.1', 0))
        self.listener.listen(64)
        self.port = self.listener.getsockname()[1]
        threading.Thread(target=self.accept, daemon=True).start()

    def __enter__(self):
        return self

    def __exit__(self, *exc):
        self.ended.set()
        for sock in [self.listener, *self.sockets]:
            try:
                sock.close()
            except OSError:
                pass

    def cut(self, seconds, dead=False):
        now = time.monotonic()
        with self.lock:
            self.cut_until = now + seconds
            if dead:
                self.dead_before = now

    def accept(self):
        while not self.ended.is_set():
            try:
                near, _ = self.listener.accept()
                far = socket.create_connection(('127.0.0.1', self.to))
            except OSError:
                return
            self.connections += 1
            self.sockets += [near, far]
            for way, a, b in (('up', near, far), ('down', far, near)):
                threading.Thread(target=self.carry, args=(way, a, b, time.monotonic()), daemon=True).start()

    def due(self, way, size, now):
        """When a block of `size` that is sent now arrives: behind what the line still carries, and late."""
        with self.lock:
            begin = max(now, self.free[way], self.cut_until)
            rate = self.rate[way]
            self.free[way] = begin + (size / rate if rate else 0.0)
            late = self.delay + self.jitter * self.random.random()
            if self.loss and self.random.random() < 1 - (1 - self.loss) ** (size / 1460):
                late += max(0.2, 2 * self.delay)   # a lost packet is sent once more after that long
            return self.free[way] + late

    def carry(self, way, a, b, born):
        waiting, held, ended, last = deque(), 0, False, 0.0
        while not self.ended.is_set():
            now = time.monotonic()
            if self.dead_before > born:   # held open, never heard of again
                time.sleep(0.05)
                continue
            while waiting and waiting[0][0] <= now and now >= self.cut_until:
                _, block = waiting.popleft()
                held -= len(block)
                try:
                    b.sendall(block)
                except OSError:
                    return self.close(a, b)
                self.carried[way] += len(block)
            if ended and not waiting:
                try:
                    b.shutdown(socket.SHUT_WR)
                except OSError:
                    pass
                return
            if ended or held >= self.held:
                time.sleep(0.002)
                continue
            try:
                ready = select.select([a], [], [], 0.002 if waiting else 0.02)[0]
                block = a.recv(BLOCK) if ready else None
            except (OSError, ValueError):
                return self.close(a, b)
            if block:
                last = max(last, self.due(way, len(block), time.monotonic()))   # in the order they were sent
                waiting.append((last, block))
                held += len(block)
            elif block == b'':
                ended = True

    @staticmethod
    def close(*sockets):
        for sock in sockets:
            try:
                sock.close()
            except OSError:
                pass
