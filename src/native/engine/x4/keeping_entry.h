/* An entry for an X4 call whose caller goes on using registers that a call may change, because X4's own function leaves
 * them alone. X4_KEEPING_ENTRY(entry, body): `entry` calls `body`, a function of register arguments alone, and gives every
 * register a call may change back as it was, except the answer in rax: no float answer. In Rust: x4::keeping_entry!. */
#ifndef X4_KEEPING_ENTRY_H
#define X4_KEEPING_ENTRY_H
#define X4_KEEPING_ENTRY(entry, body)                                                        \
    static void *const entry##_body[1] __attribute__((used)) = {(void *)body};               \
    __asm__(".text\n.p2align 4\n.def " #entry "; .scl 3; .type 32; .endef\n"                 \
            ".seh_proc " #entry "\n" #entry ":\n"                                            \
            " subq $0xb8,%rsp\n .seh_stackalloc 0xb8\n .seh_endprologue\n"                   \
            " movaps %xmm0,0x20(%rsp)\n movaps %xmm1,0x30(%rsp)\n movaps %xmm2,0x40(%rsp)\n" \
            " movaps %xmm3,0x50(%rsp)\n movaps %xmm4,0x60(%rsp)\n movaps %xmm5,0x70(%rsp)\n" \
            " movq %rcx,0x80(%rsp)\n movq %rdx,0x88(%rsp)\n movq %r8,0x90(%rsp)\n"           \
            " movq %r9,0x98(%rsp)\n movq %r10,0xa0(%rsp)\n movq %r11,0xa8(%rsp)\n"           \
            " call *" #entry "_body(%rip)\n"                                                 \
            " movaps 0x20(%rsp),%xmm0\n movaps 0x30(%rsp),%xmm1\n movaps 0x40(%rsp),%xmm2\n" \
            " movaps 0x50(%rsp),%xmm3\n movaps 0x60(%rsp),%xmm4\n movaps 0x70(%rsp),%xmm5\n" \
            " movq 0x80(%rsp),%rcx\n movq 0x88(%rsp),%rdx\n movq 0x90(%rsp),%r8\n"           \
            " movq 0x98(%rsp),%r9\n movq 0xa0(%rsp),%r10\n movq 0xa8(%rsp),%r11\n"           \
            " addq $0xb8,%rsp\n ret\n.seh_endproc\n");                                       \
    extern char entry[];
#endif /* X4_KEEPING_ENTRY_H */
