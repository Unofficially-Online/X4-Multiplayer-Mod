/* For the places where X4 keeps something in a register across a call of ours. */
#ifndef X4_TEST_KEEPS_H
#define X4_TEST_KEEPS_H
#define TEST_KEEPS 18u /* words: rcx, rdx, r8 to r11, then xmm0 to xmm5 */
/* Calls `stub` with `rsi` in rsi. The registers go in from `regs`, and what is in them afterwards goes back there. */
__asm__(".text\n.p2align 4\n.def test_keeps_drive; .scl 3; .type 32; .endef\n"
        ".seh_proc test_keeps_drive\ntest_keeps_drive:\n"
        " pushq %rsi\n .seh_pushreg %rsi\n pushq %rbx\n .seh_pushreg %rbx\n"
        " subq $0x28,%rsp\n .seh_stackalloc 0x28\n .seh_endprologue\n"
        " movq %rcx,%rax\n movq %rdx,%rsi\n movq %r8,%rbx\n"
        " movq (%rbx),%rcx\n movq 0x8(%rbx),%rdx\n movq 0x10(%rbx),%r8\n"
        " movq 0x18(%rbx),%r9\n movq 0x20(%rbx),%r10\n movq 0x28(%rbx),%r11\n"
        " movups 0x30(%rbx),%xmm0\n movups 0x40(%rbx),%xmm1\n movups 0x50(%rbx),%xmm2\n"
        " movups 0x60(%rbx),%xmm3\n movups 0x70(%rbx),%xmm4\n movups 0x80(%rbx),%xmm5\n"
        " call *%rax\n"
        " movq %rcx,(%rbx)\n movq %rdx,0x8(%rbx)\n movq %r8,0x10(%rbx)\n"
        " movq %r9,0x18(%rbx)\n movq %r10,0x20(%rbx)\n movq %r11,0x28(%rbx)\n"
        " movups %xmm0,0x30(%rbx)\n movups %xmm1,0x40(%rbx)\n movups %xmm2,0x50(%rbx)\n"
        " movups %xmm3,0x60(%rbx)\n movups %xmm4,0x70(%rbx)\n movups %xmm5,0x80(%rbx)\n"
        " addq $0x28,%rsp\n popq %rbx\n popq %rsi\n ret\n.seh_endproc\n");
uint64_t test_keeps_drive(const void *stub, const void *rsi, uint64_t regs[TEST_KEEPS]);
/* A number of its own for each register. */
static void test_keeps_fill(uint64_t regs[TEST_KEEPS]) {
    for (unsigned i = 0; i < TEST_KEEPS; i++) {
        regs[i] = 0x1111222233334444ull * (i + 1u);
    }
}
/* `stub`, called with `first` and `second`, answers `answer` and leaves all registers but rax as they were. */
static void test_keeps_all(const void *stub, const void *first, const void *second, uint64_t answer) {
    uint64_t given[TEST_KEEPS], left[TEST_KEEPS];
    test_keeps_fill(given);
    given[0] = (uintptr_t)first;
    given[1] = (uintptr_t)second;
    memcpy(left, given, sizeof(left));
    assert(test_keeps_drive(stub, NULL, left) == answer && !memcmp(left, given, sizeof(left)));
}
#endif /* X4_TEST_KEEPS_H */
