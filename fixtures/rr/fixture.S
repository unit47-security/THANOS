# Original THANOS Linux x86-64 program. Equivalent to thanos_rr::fixture_elf.
.global _start
.section .text
_start:
    sub $8, %rsp
    movb $0x41, (%rsp)
    mov $1, %eax
    mov $1, %edi
    mov %rsp, %rsi
    mov $1, %edx
    syscall
    movb $0x42, (%rsp)
    mov $1, %eax
    syscall
    movb $10, (%rsp)
    mov $1, %eax
    syscall
    xor %edi, %edi
    mov $60, %eax
    syscall
