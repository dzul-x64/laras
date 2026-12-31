/* Minimal Multiboot1 header + stack + entry for x86 freestanding QEMU boot (D09). */
.section .multiboot
.align 4
.long 0x1BADB002              /* magic */
.long 0x00000000              /* flags */
.long -(0x1BADB002 + 0x0)     /* checksum */

.section .bss
.align 16
stack_bottom:
    .skip 16384
stack_top:

.section .text
.global _start
.extern kernel_main

_start:
    mov $stack_top, %esp
    call kernel_main
.hang:
    cli
    hlt
    jmp .hang
