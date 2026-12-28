/* Explicit platform host-operation ABI for the Laras CLI, REPL, and LSP (ops 401..419).
 *
 * Pure OS glue only: implemented in compiler/laras_cli/laras_host.c and linked
 * explicitly as a separate C translation unit.
 */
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
