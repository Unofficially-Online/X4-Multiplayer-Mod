/* What must hold before a save of ours takes several threads: X4's save is the one that was read, and X4
 * starts our writer job (writer_job.h) in place of its own for the length of the save. */
#pragma once

#define SVL_JOB_AT 0x123fd26u /* lea rax: the writer job's entry, where X4 starts the job */
#define SVL_JOB_THUNK 3632u

/* X4 starts our job in place of its own. 1: it does. */
static int32_t svl_job_original, svl_job_patched;
static unsigned char svl_job_taken;
static int svl_job_take(void) {
    static const unsigned char lea[3] = {0x48, 0x8d, 0x05};
    unsigned char code[7];
    if (svl_job_taken) {
        return 1;
    }
    if (!thunk || !thunk_slot_ready(SVL_JOB_THUNK) || !read_local(X4P(SVL_JOB_AT), code, sizeof(code)) ||
        memcmp(code, lea, sizeof(lea))) {
        return 0;
    }
    memcpy(&svl_job_original, code + sizeof(lea), 4);
    const uintptr_t next = (uintptr_t)(X4P(SVL_JOB_AT)) + sizeof(code);
    const intptr_t distance = (intptr_t)(thunk + SVL_JOB_THUNK) - (intptr_t)next;
    if (next + (uintptr_t)(intptr_t)svl_job_original != (uintptr_t)(X4P(SVL_X4_WRITER_JOB)) ||
        distance < INT32_MIN || distance > INT32_MAX) {
        return 0;
    }
    svl_job_patched = (int32_t)distance;
    /* the number stands one byte behind the place it is given */
    svl_job_taken = join_precise_rel(SVL_JOB_AT + 2u, svl_job_original, svl_job_patched, 1) != 0;
    return svl_job_taken;
}
static void svl_job_give(void) {
    if (svl_job_taken && join_precise_rel(SVL_JOB_AT + 2u, svl_job_patched, svl_job_original, 1)) {
        svl_job_taken = 0;
    }
}
/* Every function of X4's that we call, or whose inside we count on, holds the bytes that were read. */
static int svl_x4_holds(void) {
    static const x4_function *const needs[] = {
            &x4_fn_game_class_save,
            &x4_fn_save_writer_write_universe,
            &x4_fn_save_writer_write_object,
            &x4_fn_save_writer_write_children,
            &x4_fn_save_writer_write_waiting_ships,
            &x4_fn_save_writer_release_waiting_ships,
            &x4_fn_save_writer_write_element,
            &x4_fn_save_writer_create_element_writer,
            &x4_fn_save_writer_destroy_element_writer,
            &x4_fn_save_writer_open_element_writer,
            &x4_fn_save_writer_create_output_buffer,
            &x4_fn_save_writer_create_text_writer,
            &x4_fn_save_writer_flush_output_buffer,
            &x4_fn_save_writer_open_output,
            &x4_fn_save_writer_run_writer_job,
            &x4_fn_save_writer_open_job_file,
            &x4_fn_save_writer_close_job_file,
            &x4_fn_save_writer_write_text,
            &x4_fn_save_writer_end_text,
            &x4_fn_save_writer_write_packed,
            &x4_fn_save_writer_sign_piece,
            &x4_fn_save_writer_clear_script_values,
            &x4_fn_save_writer_remove_file,
    };
    static unsigned char copy[8192];
    return x4_require(needs, (unsigned)(sizeof(needs) / sizeof(*needs)), copy, sizeof(copy));
}
static int svl_x4_known(void) {
    static int known; /* 1 yes, -1 no; asked once, before anything of the save is taken */
    if (!known) {
        known = svl_x4_holds() ? 1 : -1;
        if (known < 0) {
            static const char row[] = "[X4LAN] NATIVE_GATE SAVE_LANES_OFF: X4's save holds other bytes\r\n";
            crash_note_write(row, (int)sizeof(row) - 1);
        }
    }
    return known > 0;
}
