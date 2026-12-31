/* Minimal Multiboot1 -> 64-bit long mode boot stub for the native Laras kernel.
 * Contains zero C kernel logic: only mode switch, COM1 serial output, isa-debug-exit,
 * and invocation of the raw x86-64 binary emitted by `laras-native ... freestanding-x64`.
 */

.section .multiboot
.align 4
.long 0x1BADB002
.long 0x00000000
.long -(0x1BADB002 + 0x00000000)

.section .bss
.align 4096
pml4_table:
    .skip 4096
pdpt_table:
    .skip 4096
pd_table:
    .skip 4096

.align 16
stack_bottom:
    .skip 16384
stack_top:

.section .rodata
.align 8
gdt64:
    .quad 0x0000000000000000          /* null */
    .quad 0x00AF9A000000FFFF          /* 64-bit code (sel 0x08) */
    .quad 0x00CF92000000FFFF          /* data (sel 0x10) */
gdt64_end:

gdt64_ptr:
    .word gdt64_end - gdt64 - 1
    .long gdt64

msg_banner:
    .asciz "LARAS_FREESTANDING_X64: BOOT64 OK\n"
msg_pass:
    .asciz "LARAS_NATIVE_KERNEL: PASS rc=0 (modes 0..5 verified)\n"
msg_fail:
    .asciz "LARAS_NATIVE_KERNEL: FAIL\n"

.section .text
.code32
.global _start
_start:
    cli
    mov $stack_top, %esp

    /* Clear page tables (3 * 4096 = 12288 bytes = 3072 dwords) */
    mov $pml4_table, %edi
    xor %eax, %eax
    mov $3072, %ecx
    rep stosl

    /* Identity-map first 1 GiB using 512 x 2 MiB huge pages */
    mov $pdpt_table, %eax
    or $0x03, %eax
    mov %eax, pml4_table

    mov $pd_table, %eax
    or $0x03, %eax
    mov %eax, pdpt_table

    mov $0, %ecx
.map_pd:
    mov %ecx, %eax
    shl $21, %eax
    or $0x83, %eax                    /* Present | RW | PS (2 MiB) */
    mov %eax, pd_table(,%ecx,8)
    movl $0, pd_table+4(,%ecx,8)
    inc %ecx
    cmp $512, %ecx
    jl .map_pd

    /* Enable PAE */
    mov %cr4, %eax
    or $(1 << 5), %eax
    mov %eax, %cr4

    /* Load PML4 */
    mov $pml4_table, %eax
    mov %eax, %cr3

    /* Enable Long Mode (EFER.LME) */
    mov $0xC0000080, %ecx
    rdmsr
    or $(1 << 8), %eax
    wrmsr

    /* Enable paging */
    mov %cr0, %eax
    or $(1 << 31), %eax
    mov %eax, %cr0

    /* Load 64-bit GDT and far jump to 64-bit code */
    lgdt gdt64_ptr
    ljmp $0x08, $long_mode_start

.code64
long_mode_start:
    mov $0x10, %ax
    mov %ax, %ds
    mov %ax, %es
    mov %ax, %ss
    mov %ax, %fs
    mov %ax, %gs

    mov $stack_top, %rsp
    and $-16, %rsp

    call serial_init

    lea msg_banner(%rip), %rsi
    call serial_puts

    call laras_kernel_main
    test %rax, %rax
    jnz .fail

    lea msg_pass(%rip), %rsi
    call serial_puts

    /* isa-debug-exit: write 0x00 -> QEMU exits with (0 << 1) | 1 = 1 */
    mov $0xF4, %dx
    mov $0x00, %al
    out %al, %dx
    jmp .hang

.fail:
    lea msg_fail(%rip), %rsi
    call serial_puts

    /* isa-debug-exit: write 0x01 -> QEMU exits with (1 << 1) | 1 = 3 */
    mov $0xF4, %dx
    mov $0x01, %al
    out %al, %dx

.hang:
    cli
    hlt
    jmp .hang

serial_init:
    mov $0x3F9, %dx
    mov $0x00, %al
    out %al, %dx
    mov $0x3FB, %dx
    mov $0x80, %al
    out %al, %dx
    mov $0x3F8, %dx
    mov $0x03, %al
    out %al, %dx
    mov $0x3F9, %dx
    mov $0x00, %al
    out %al, %dx
    mov $0x3FB, %dx
    mov $0x03, %al
    out %al, %dx
    mov $0x3FA, %dx
    mov $0xC7, %al
    out %al, %dx
    mov $0x3FC, %dx
    mov $0x0B, %al
    out %al, %dx
    ret

serial_puts:
    push %rbx
    mov %rsi, %rbx
.sp_loop:
    movzbl (%rbx), %eax
    test %al, %al
    jz .sp_done
    mov %al, %cl
.sp_wait:
    mov $0x3FD, %dx
    in %dx, %al
    test $0x20, %al
    jz .sp_wait
    mov $0x3F8, %dx
    mov %cl, %al
    out %al, %dx
    inc %rbx
    jmp .sp_loop
.sp_done:
    pop %rbx
    ret

.align 16
.global laras_kernel_main
laras_kernel_main:
    .incbin "kernel.bin"
