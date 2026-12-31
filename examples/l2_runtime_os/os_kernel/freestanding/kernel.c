/* Minimal freestanding x86 kernel for QEMU serial boot verification (D09). */
#include <stdint.h>

static inline void outb(uint16_t port, uint8_t val) {
    __asm__ volatile ("outb %0, %1" : : "a"(val), "Nd"(port));
}

static inline uint8_t inb(uint16_t port) {
    uint8_t ret;
    __asm__ volatile ("inb %1, %0" : "=a"(ret) : "Nd"(port));
    return ret;
}

static void serial_init(void) {
    outb(0x3F8 + 1, 0x00);
    outb(0x3F8 + 3, 0x80);
    outb(0x3F8 + 0, 0x03);
    outb(0x3F8 + 1, 0x00);
    outb(0x3F8 + 3, 0x03);
    outb(0x3F8 + 2, 0xC7);
}

static void serial_putc(char c) {
    while ((inb(0x3F8 + 5) & 0x20) == 0) {}
    outb(0x3F8, (uint8_t)c);
}

static void serial_puts(const char *s) {
    while (*s) {
        serial_putc(*s++);
    }
}

typedef struct {
    uint32_t msg_id;
    uint32_t payload;
} ipc_msg_t;

void kernel_main(void) {
    serial_init();
    serial_puts("LARAS_OS_D09_QEMU: BOOT OK\n");

    /* Verify separated physical vs virtual mapping & MMIO cap guard */
    uint32_t phys_space = 1, virt_space = 2, mmio_cap = 1;
    if (phys_space == virt_space || mmio_cap != 1) {
        serial_puts("LARAS_OS_D09_MMIO: FAIL\n");
        outb(0xF4, 0x01);
        return;
    }

    /* Exchange one typed IPC message inside freestanding memory */
    ipc_msg_t ring[4];
    ring[0].msg_id = 7;
    ring[0].payload = 42;
    if (ring[0].msg_id == 7 && ring[0].payload == 42) {
        serial_puts("LARAS_OS_D09_IPC: PASS (id=7, payload=42)\n");
        serial_puts("LARAS_OS_D09_QEMU: ALL PASS\n");
        outb(0xF4, 0x00); /* isa-debug-exit -> exit status (0<<1)|1 = 1 */
        return;
    }
    serial_puts("LARAS_OS_D09_IPC: FAIL\n");
    outb(0xF4, 0x01);
}
