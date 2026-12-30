/* Host operations for the CLI, REPL and language server. Keep the ABI in sync with the caller. */
#ifndef LARAS_HOST_H
#define LARAS_HOST_H

#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

uint64_t l_host_op(uint64_t n, uint64_t a1, uint64_t a2, uint64_t a3);

#ifdef __cplusplus
}
#endif

#endif /* LARAS_HOST_H */
