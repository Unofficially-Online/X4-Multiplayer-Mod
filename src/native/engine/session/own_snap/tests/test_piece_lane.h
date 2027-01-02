#ifdef X4_RUST_BRIDGE
/* A sector owner's pieces over the lane (session/own_snap/piece_lane.h), with test_bulk_lane.h's words of the relay: a long
 * one goes in parts and is told only when every PC has all of them; one that is not here is not waited for; what a player
 * does goes first; a session begins with none. */
static void tpl_ok(const unsigned char id[BLANE_ID]) {
    char text[160], hex[2 * BLANE_ID + 1];
    blane_hex(id, BLANE_ID, hex);
    snprintf(text, sizeof(text), "NGBLOK|1|%s|1|%s", TBL_TOKEN, hex);
    assert(tbl_say(text) == 1);
}
/* What fills the line: the records every PC has since a second, by the time of the answer; not what the relay knew already,
 * not a change of base, not twice. With an answer after 800 ms that is what came; after 200 ms a quarter of it. */
static void tpl_fills(const unsigned char *piece) {
    const ULONGLONG before = blane.now_ms;
    const unsigned answer = blane.answer;
    blane.now_ms = 1000000;
    blane.answer = 800;
    memset(blane.took, 0, sizeof(blane.took));
    assert(own_snap_lane_fills() == 0);
    unsigned char id[4][BLANE_ID];
    for (unsigned i = 0; i < 4; i++) {
        assert(blane_put_behind(piece + 1 + i, 40000u, id[i]) != 0);
        blane_find(id[i])->next = i == 1 ? 0u : blane_find(id[i])->chunks;
    }
    blane_find(id[2])->based = 1;
    tpl_ok(id[0]);
    tpl_ok(id[0]);
    tpl_ok(id[1]);
    tpl_ok(id[2]);
    assert(own_snap_lane_fills() == 40000);
    blane.now_ms += 900;
    tpl_ok(id[3]);
    assert(own_snap_lane_fills() == 80000);
    blane.answer = 200;
    assert(own_snap_lane_fills() == 20000);
    blane.answer = 0; /* the relay has not said */
    assert(own_snap_lane_fills() == 0);
    blane.answer = 800;
    blane.now_ms += 99;
    assert(own_snap_lane_fills() == 80000);
    blane.now_ms += 1;
    assert(own_snap_lane_fills() == 40000);
    blane.now_ms += 900;
    assert(own_snap_lane_fills() == 0);
    for (unsigned i = 0; i < 4; i++) {
        blane_free(blane_find(id[i]));
    }
    blane.now_ms = before;
    blane.answer = answer;
}
static void test_piece_lane(void) {
    static unsigned char piece[OWN_SNAP_PART + 700u], back[sizeof(piece)];
    char saved_secret[sizeof(secret)];
    memcpy(saved_secret, secret, sizeof(secret));
    const unsigned saved_slot = stats.slot;
    strcpy(secret, TBL_TOKEN);
    stats.slot = 1;
    tbl_clear();
    for (unsigned i = 0; i < sizeof(piece); i++) {
        piece[i] = (unsigned char)(i * 7u + (i >> 9));
    }
    assert(own_snap_pieces_at("lane"));
    assert(own_snap_lane_on_way() == -1 && !own_snap_lane_send(1, 1, piece, 5)); /* the lane is not on yet */
    assert(tbl_say("NGBLON|1|" TBL_TOKEN "|1") == 1 && own_snap_lane_on_way() == 0);
    tpl_fills(piece);
    assert(own_snap_lane_send(1, 2, piece, sizeof(piece)));
    assert(own_snap_lane_on_way() == (int64_t)sizeof(piece) && !own_snap_lane_held(2) && own_snap_lane_held(3) == -1);
    tpl_ok(own_snap_way[0].id[1]);
    assert(!own_snap_lane_held(2));
    /* the lane drops the part every PC has: it stays noted */
    unsigned char kept[BLANE_ID];
    blane_record *part = blane_find(own_snap_way[0].id[1]);
    assert(part && part->order);
    unsigned char *whole = malloc(part->length);
    const unsigned whole_length = part->length;
    assert(whole);
    memcpy(whole, part->bytes, whole_length);
    memcpy(kept, part->id, BLANE_ID);
    blane_free(part);
    assert(!blane_ok(kept) && !own_snap_lane_held(2));
    tpl_ok(own_snap_way[0].id[0]);
    assert(own_snap_lane_held(2) == 1 && own_snap_lane_find(1, 2, back, sizeof(back)) == -2);
    unsigned char again[BLANE_ID];
    assert(blane_put_behind(whole, whole_length, again) == 1 && !memcmp(again, kept, BLANE_ID));
    tpl_ok(kept);
    free(whole);
    assert(own_snap_lane_held(2) == 1 && own_snap_lane_on_way() == 0);
    assert(own_snap_lane_find(1, 2, back, sizeof(back) - 1u) == -2);
    assert(own_snap_lane_find(1, 2, back, sizeof(back)) == (int64_t)sizeof(back) && !memcmp(back, piece, sizeof(back)));
    assert(own_snap_lane_find(2, 2, back, sizeof(back)) == -2);
    /* another player's with the same number */
    unsigned char other[sizeof(own_snap_part) + 3], name[BLANE_ID];
    char id[2 * BLANE_ID + 1];
    own_snap_part head = {{'X', '4', 'P', 'C'}, 2, 2, 0, 1};
    memcpy(other, &head, sizeof(head));
    memcpy(other + sizeof(head), "abc", 3);
    tbl_name(other, sizeof(other), name, id);
    tbl_feed(other, sizeof(other), id, 2);
    assert(own_snap_lane_find(2, 2, back, sizeof(back)) == 3 && !memcmp(back, "abc", 3));
    /* half of the places full: none is begun; what a player does goes before them all, then a short one, which came last */
    for (uint64_t number = 3; number < 3u + OWN_SNAP_WAY / 2u; number++) {
        assert(own_snap_lane_on_way() >= 0 &&
               own_snap_lane_send(1, number, piece, OWN_SNAP_SHORT + (size_t)number));
    }
    assert(own_snap_lane_on_way() == -1 && own_snap_lane_held(2) == 1);
    /* two players leave room for as many again; from five on each has fewer */
    assert(own_snap_way_from == 3u && own_snap_way_most() == OWN_SNAP_WAY / 2u);
    own_snap_way_is_from(0);
    for (uint32_t slot = 3; slot <= 8; slot++) {
        own_snap_way_is_from(slot);
    }
    assert(own_snap_way_from == 0xffu && own_snap_way_most() == 64u);
    own_snap_way_from = 3u;
    const unsigned char eight[8] = {1, 2, 3, 4, 5, 6, 7, 8};
    assert(blane_put(eight, sizeof(eight), name) == 1 && blane_next(NULL, NULL) == blane_find(name));
    assert(own_snap_lane_send(1, 99, piece, OWN_SNAP_SHORT));
    /* a record is found where it was put, and also when another of the same guess came later */
    blane_record *const mine = blane_find(name);
    assert(mine && *blane_hint_of(name) == mine - blane.records);
    *blane_hint_of(name) = BLANE_RECORDS - 1u;
    assert(blane_find(name) == mine);
    const blane_record *next = blane_next(blane_find(name), NULL);
    own_snap_part first;
    assert(next && own_snap_part_of(next, &first) && first.number == 99);
    next = blane_next(next, NULL);
    assert(next && own_snap_part_of(next, &first) && first.number == 3);
    assert(own_snap_pieces_at("lane") && own_snap_lane_on_way() == 0 && own_snap_lane_held(2) == -1);
    assert(!own_snap_way_from && own_snap_way_most() == OWN_SNAP_WAY / 2u);
    assert(own_snap_lane_find(1, 2, back, sizeof(back)) == -2 && blane_next(NULL, NULL) == blane_find(name));
    tbl_clear();
    memcpy(secret, saved_secret, sizeof(secret));
    stats.slot = saved_slot;
    puts("NATIVE_GATE UNIT piece lane: parts, held by all, never waited for, behind a player's records, short ones before long ones PASS");
}
#endif
