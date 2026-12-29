# Quit shapes: history

The module: `src/native/rust/engine/session/quit_shapes.rs`. Newest last.

## 27 Dec: X4 crashed while it closed

A player's X4 ended with an access violation (writing `0xd8`) about a minute after the last game of 0.29.5, when X4
was closed at the start menu. The thread was X4's own that loads files, in `0xc85f0`: a collision shape it had read
goes into the cache of the physics, and the lock for that lies in what the physics share (`[0x6cf1510] + 0xd0`).

READ in X4 9.00, the same in 634655: the shutdown `0x1226980` clears `g_MoveWorker` first (`0x1226a29`), ends five
other threads, gives back scripts, logbook and more, then the physics' shared part (`0x1227454`, the pointer cleared
behind it), and tells the loading thread to end only after that (`0x12275a4`, the wait for it follows). A collision file
that thread is at in between finds no lock, or one given back. `0xc8a30`, the meshes, is the same. Nothing of ours
stood in the call chain, and we ask for no such file behind a game: X4 can do this without us. In the players'
reports of 0.29.4 and 0.29.5 it was one end among a hundred.

Now both functions answer "not loaded" once `g_MoveWorker` is cleared: X4's way for a broken file, which it throws
away without a word to the physics. Whoever waits for such a file is woken as ever and finds none. The two
entries are data in X4's tables, so no code of X4's is changed. They stand again after X4's own bytes were put back at
the start menu (`gate.unhook`), where that crash was, and a later session's copy of the library finds and leaves them.

The test (`X4MP_QUIT_SHAPES_TEST=1`) keeps the loading thread at its lock from the shutdown's begin until the physics
are gone, with up to 64 collision files to load; with `X4MP_QUIT_SHAPES=0` that is the crash above, on purpose.
