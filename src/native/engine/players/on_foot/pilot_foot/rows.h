/* Pilot foot, part: diagnostic rows. */

/* ---- Diagnostic rows ---- */

/* Read only, with the PILOT_INPUTS row while slot 1 is off its seat or its context is on: foot_bank,
 * foot_fpc, foot_parent and foot_locals. Two clients must print the same bank and controller blocks; a
 * local value that differs names an input of the walk. */
static int pfoot_hex(char *out, size_t cap, const unsigned char *p, unsigned n) {
    static const char digits[] = "0123456789abcdef";
    if (cap < 2u * n + 1u) {
        return 0;
    }
    for (unsigned i = 0; i < n; i++) {
        out[2 * i] = digits[p[i] >> 4];
        out[2 * i + 1] = digits[p[i] & 15];
    }
    out[2 * n] = 0;
    return (int)(2 * n);
}
/* A range's mouse sensitivity slot (`node + 0x20`) in X4's ordered map in the input object, as d7ed80 reads it. */
static float *pfoot_sensitivity_slot(unsigned char *input, int range) {
    unsigned char *header = input + 0x6380, *node = NULL, *found = header;
    if (!read_local(header + 8, &node, 8)) {
        return NULL;
    }
    for (unsigned steps = 0; node && steps < 64; steps++) {
        int key = 0;
        if (!read_local(node + 0x1c, &key, 4)) {
            return NULL;
        }
        unsigned char *next = NULL;
        if (key < range) {
            if (!read_local(node + 0x10, &next, 8)) {
                return NULL;
            }
        } else {
            found = node;
            if (!read_local(node + 8, &next, 8)) {
                return NULL;
            }
        }
        node = next;
    }
    int key = 0;
    if (found != header && read_local(found + 0x1c, &key, 4) && key == range) {
        return (float *)(found + 0x20);
    }
    return NULL;
}
static int pfoot_sensitivity(unsigned char *input, int range, float *value) {
    float *slot = pfoot_sensitivity_slot(input, range);
    return slot != NULL && read_local(slot, value, 4);
}
static int pfoot_fp_sens_saved[2];
static float pfoot_fp_sens_orig[2];
static void pfoot_hold_fp_sensitivities(void) {
    static const int ranges[2] = {0xd, 0xe};
    unsigned char *input = pfoot_input();
    if (!input) {
        return;
    }
    for (unsigned i = 0; i < 2; i++) {
        float *slot = pfoot_sensitivity_slot(input, ranges[i]);
        float val = 0.0f;
        if (!slot || !read_local(slot, &val, 4)) {
            continue;
        }
        if (memcmp(&val, &(float){1.0f}, 4) != 0) {
            if (!pfoot_fp_sens_saved[i]) {
                pfoot_fp_sens_orig[i] = val;
                pfoot_fp_sens_saved[i] = 1;
            }
            *slot = 1.0f;
        }
    }
}
static void pfoot_restore_fp_sensitivities(void) {
    static const int ranges[2] = {0xd, 0xe};
    unsigned char *input = pfoot_input();
    for (unsigned i = 0; i < 2; i++) {
        if (!pfoot_fp_sens_saved[i]) {
            continue;
        }
        pfoot_fp_sens_saved[i] = 0;
        if (input) {
            float *slot = pfoot_sensitivity_slot(input, ranges[i]);
            if (slot) {
                *slot = pfoot_fp_sens_orig[i];
            }
        }
    }
}
static int pfoot_diag(char *out, size_t cap) {
    if (!pnat_base || cap < 1024) {
        return 0;
    }
    unsigned char bank[PFOOT_BANK_SIZE];
    if (!read_local(X4B(pnat_base, PFOOT_BANK), bank, sizeof(bank))) {
        return 0;
    }
    memset(bank + (PFOOT_COUNTER - PFOOT_BANK), 0, 4);
    bank[PFOOT_FP_REQUESTED - PFOOT_BANK] = 0;
    status_row row = status_continue(out, cap);
    status_key(&row, "foot_bank");
    status_counted(&row, pfoot_hex(status_at(&row), status_room(&row), bank, sizeof(bank)));
    unsigned char *universe = NULL, *player = NULL, *fpc = NULL, *parent = NULL;
    void *vtable = NULL;
    int have = read_local(X4B(pnat_base, 0x3d198f8u), &universe, 8) && universe &&
               read_local(universe + 0x230, &player, 8) && player;
    if (have && read_local(player + 0x200, &fpc, 8) && fpc && read_local(fpc, &vtable, 8) &&
        vtable == (void *)(X4B(pnat_base, PFOOT_FPC_VTABLE))) {
        unsigned char a[0x40], b[0x60], c[0xa0], d = 0;
        if (read_local(fpc + 0x20, a, sizeof(a)) && read_local(fpc + 0x80, b, sizeof(b)) &&
            read_local(fpc + 0x100, c, sizeof(c)) && read_local(fpc + 0x2e0, &d, 1)) {
            status_key(&row, "foot_fpc");
            status_counted(&row, pfoot_hex(status_at(&row), status_room(&row), a, sizeof(a)));
            status_append_char(&row, '/');
            status_counted(&row, pfoot_hex(status_at(&row), status_room(&row), b, sizeof(b)));
            status_append_char(&row, '/');
            status_counted(&row, pfoot_hex(status_at(&row), status_room(&row), c, sizeof(c)));
            status_append_text(&row, "/");
            status_append_hex_digits(&row, d, 2);
        } else {
            status_text(&row, "foot_fpc", "unreadable");
        }
    } else {
        status_text(&row, "foot_fpc", "-");
    }
    uint64_t parent_id = 0;
    unsigned klass = WORLD_KEY_NONE;
    uint64_t key = 0;
    if (have && read_local(player + 0x70, &parent, 8) && parent && read_local(parent + 8, &parent_id, 8)) {
        key = world_identity_key(parent_id, &klass);
    }
    status_key(&row, "foot_parent");
    status_append_hex64(&row, key);
    status_append_text(&row, "/");
    status_append_uint(&row, klass);
    unsigned char *camera = NULL, *manager = NULL, *cut = NULL, *input = pfoot_input(), *device = NULL,
                  *flagp = NULL, *holder = NULL, *inner = NULL;
    uint32_t mode = 0, view = 0;
    unsigned char dev_on = 0, flag = 0, inner_flag = 0;
    float yaw = 0, pitch = 0;
    int ext_ok = universe && read_local(universe + 0x3d0, &camera, 8) && camera &&
                 read_local(camera + 0x868, &mode, 4);
    int cut_ok = read_local(X4B(pnat_base, 0x3d19900u), &manager, 8);
    if (cut_ok && manager) {
        cut_ok = read_local(manager + 0xb0, &cut, 8);
    }
    int dev_ok = input && read_local(input + 0x9053, &dev_on, 1) && read_local(input + 0x64a0, &device, 8);
    int flag_ok =
            read_local(X4B(pnat_base, 0x6cf1578u), &flagp, 8) && (!flagp || read_local(flagp, &flag, 1));
    int inner_ok = !x4_builds[x4_build].steam ||
                   (read_local(X4B(pnat_base, 0x6cf1568u), &holder, 8) &&
                    (!holder || (read_local(holder + 8, &inner, 8) &&
                                 (!inner || read_local(inner + 0x197, &inner_flag, 1)))));
    int view_ok = read_local(X4B(pnat_base, 0x38f4ee0u), &view, 4);
    char sy[24] = "-", sp[24] = "-";
    if (input && pfoot_sensitivity(input, 0xd, &yaw)) {
        snprintf(sy, sizeof(sy), "%.9g", yaw);
    }
    if (input && pfoot_sensitivity(input, 0xe, &pitch)) {
        snprintf(sp, sizeof(sp), "%.9g", pitch);
    }
    status_key(&row, "foot_locals");
    status_append_text(&row, "ext:");
    status_append_text(&row, ext_ok ? (mode ? "1" : "0") : "?");
    status_append_text(&row, "/cut:");
    status_append_text(&row, cut_ok ? (cut ? "1" : "0") : "?");
    status_append_text(&row, "/dev:");
    if (dev_ok && flag_ok && inner_ok) {
        status_append_int(&row, dev_on != 0);
        status_append_text(&row, ",");
        status_append_int(&row, device != NULL);
        status_append_text(&row, ",");
        status_append_int(&row, flagp ? flag != 0 : 0);
        status_append_text(&row, ",");
        status_append_int(&row, inner ? inner_flag != 0 : 0);
    } else {
        status_append_text(&row, "?");
    }
    status_append_text(&row, "/sens:");
    status_append_text(&row, sy);
    status_append_text(&row, ",");
    status_append_text(&row, sp);
    status_append_text(&row, "/view:");
    status_append_text(&row, view_ok ? (view ? "1" : "0") : "?");
    return status_end(&row);
}
