#define _POSIX_C_SOURCE 200809L
#include <immintrin.h>
#include <pthread.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>

/* --------------------------------------------------------------------------
 * Pure scalar oracle (reference semantics for all SIMD & parallel backends)
 * -------------------------------------------------------------------------- */
static int scalar_vec_add_u64(const uint64_t *a, const uint64_t *b,
                              uint64_t *out, size_t n) {
    for (size_t i = 0; i < n; i++) {
        if (a[i] > UINT64_MAX - b[i]) return 1;
        out[i] = a[i] + b[i];
    }
    return 0;
}

static uint64_t scalar_dot_u64_wrap(const uint64_t *a, const uint64_t *b, size_t n) {
    uint64_t acc = 0;
    for (size_t i = 0; i < n; i++) acc += a[i] * b[i];
    return acc;
}

static double scalar_dot_f64(const double *a, const double *b, size_t n) {
    double acc = 0.0;
    for (size_t i = 0; i < n; i++) acc += a[i] * b[i];
    return acc;
}

static float scalar_dot_f32(const float *a, const float *b, size_t n) {
    float acc = 0.0f;
    for (size_t i = 0; i < n; i++) acc += a[i] * b[i];
    return acc;
}

/* --------------------------------------------------------------------------
 * SSE2 backend (128-bit: 2x u64 / 2x f64 / 4x f32)
 * -------------------------------------------------------------------------- */
__attribute__((target("sse2")))
static void sse2_vec_add_u64_wrap(const uint64_t *a, const uint64_t *b,
                                  uint64_t *out, size_t n) {
    size_t i = 0;
    for (; i + 2 <= n; i += 2) {
        __m128i va = _mm_loadu_si128((const __m128i *)(a + i));
        __m128i vb = _mm_loadu_si128((const __m128i *)(b + i));
        _mm_storeu_si128((__m128i *)(out + i), _mm_add_epi64(va, vb));
    }
    for (; i < n; i++) out[i] = a[i] + b[i];
}

__attribute__((target("sse2")))
static double sse2_dot_f64(const double *a, const double *b, size_t n) {
    __m128d vacc = _mm_setzero_pd();
    size_t i = 0;
    for (; i + 2 <= n; i += 2) {
        __m128d va = _mm_loadu_pd(a + i);
        __m128d vb = _mm_loadu_pd(b + i);
        vacc = _mm_add_pd(vacc, _mm_mul_pd(va, vb));
    }
    double tmp[2];
    _mm_storeu_pd(tmp, vacc);
    double acc = tmp[0] + tmp[1];
    for (; i < n; i++) acc += a[i] * b[i];
    return acc;
}

__attribute__((target("sse2")))
static float sse2_dot_f32(const float *a, const float *b, size_t n) {
    __m128 vacc = _mm_setzero_ps();
    size_t i = 0;
    for (; i + 4 <= n; i += 4) {
        __m128 va = _mm_loadu_ps(a + i);
        __m128 vb = _mm_loadu_ps(b + i);
        vacc = _mm_add_ps(vacc, _mm_mul_ps(va, vb));
    }
    float tmp[4];
    _mm_storeu_ps(tmp, vacc);
    float acc = tmp[0] + tmp[1] + tmp[2] + tmp[3];
    for (; i < n; i++) acc += a[i] * b[i];
    return acc;
}

/* --------------------------------------------------------------------------
 * AVX2 + FMA backend (256-bit: 4x u64 / 4x f64 / 8x f32)
 * -------------------------------------------------------------------------- */
__attribute__((target("avx2,fma")))
static void avx2_vec_add_u64_wrap(const uint64_t *a, const uint64_t *b,
                                  uint64_t *out, size_t n) {
    size_t i = 0;
    for (; i + 4 <= n; i += 4) {
        __m256i va = _mm256_loadu_si256((const __m256i *)(a + i));
        __m256i vb = _mm256_loadu_si256((const __m256i *)(b + i));
        _mm256_storeu_si256((__m256i *)(out + i), _mm256_add_epi64(va, vb));
    }
    for (; i < n; i++) out[i] = a[i] + b[i];
}

__attribute__((target("avx2,fma")))
static double avx2_dot_f64(const double *a, const double *b, size_t n) {
    __m256d vacc = _mm256_setzero_pd();
    size_t i = 0;
    for (; i + 4 <= n; i += 4) {
        __m256d va = _mm256_loadu_pd(a + i);
        __m256d vb = _mm256_loadu_pd(b + i);
        vacc = _mm256_fmadd_pd(va, vb, vacc);
    }
    double tmp[4];
    _mm256_storeu_pd(tmp, vacc);
    double acc = tmp[0] + tmp[1] + tmp[2] + tmp[3];
    for (; i < n; i++) acc += a[i] * b[i];
    return acc;
}

__attribute__((target("avx2,fma")))
static float avx2_dot_f32(const float *a, const float *b, size_t n) {
    __m256 vacc = _mm256_setzero_ps();
    size_t i = 0;
    for (; i + 8 <= n; i += 8) {
        __m256 va = _mm256_loadu_ps(a + i);
        __m256 vb = _mm256_loadu_ps(b + i);
        vacc = _mm256_fmadd_ps(va, vb, vacc);
    }
    float tmp[8];
    _mm256_storeu_ps(tmp, vacc);
    float acc = 0.0f;
    for (int k = 0; k < 8; k++) acc += tmp[k];
    for (; i < n; i++) acc += a[i] * b[i];
    return acc;
}

/* --------------------------------------------------------------------------
 * AVX-512F backend (512-bit: 8x u64 / 8x f64 / 16x f32)
 * -------------------------------------------------------------------------- */
__attribute__((target("avx512f")))
static void avx512_vec_add_u64_wrap(const uint64_t *a, const uint64_t *b,
                                    uint64_t *out, size_t n) {
    size_t i = 0;
    for (; i + 8 <= n; i += 8) {
        __m512i va = _mm512_loadu_si512((const __m512i *)(a + i));
        __m512i vb = _mm512_loadu_si512((const __m512i *)(b + i));
        _mm512_storeu_si512((__m512i *)(out + i), _mm512_add_epi64(va, vb));
    }
    for (; i < n; i++) out[i] = a[i] + b[i];
}

__attribute__((target("avx512f")))
static double avx512_dot_f64(const double *a, const double *b, size_t n) {
    __m512d vacc = _mm512_setzero_pd();
    size_t i = 0;
    for (; i + 8 <= n; i += 8) {
        __m512d va = _mm512_loadu_pd(a + i);
        __m512d vb = _mm512_loadu_pd(b + i);
        vacc = _mm512_fmadd_pd(va, vb, vacc);
    }
    double acc = _mm512_reduce_add_pd(vacc);
    for (; i < n; i++) acc += a[i] * b[i];
    return acc;
}

__attribute__((target("avx512f")))
static float avx512_dot_f32(const float *a, const float *b, size_t n) {
    __m512 vacc = _mm512_setzero_ps();
    size_t i = 0;
    for (; i + 16 <= n; i += 16) {
        __m512 va = _mm512_loadu_ps(a + i);
        __m512 vb = _mm512_loadu_ps(b + i);
        vacc = _mm512_fmadd_ps(va, vb, vacc);
    }
    float acc = _mm512_reduce_add_ps(vacc);
    for (; i < n; i++) acc += a[i] * b[i];
    return acc;
}

/* --------------------------------------------------------------------------
 * Runtime dispatcher selecting the widest supported hardware/emulated ISA
 * -------------------------------------------------------------------------- */
typedef enum {
    ISA_SCALAR = 0,
    ISA_SSE2 = 1,
    ISA_AVX2 = 2,
    ISA_AVX512F = 3
} simd_isa_t;

static simd_isa_t detect_isa(void) {
    __builtin_cpu_init();
    if (__builtin_cpu_supports("avx512f")) return ISA_AVX512F;
    if (__builtin_cpu_supports("avx2") && __builtin_cpu_supports("fma")) return ISA_AVX2;
    if (__builtin_cpu_supports("sse2")) return ISA_SSE2;
    return ISA_SCALAR;
}

static const char *isa_name(simd_isa_t isa) {
    switch (isa) {
        case ISA_AVX512F: return "avx512f";
        case ISA_AVX2:    return "avx2+fma";
        case ISA_SSE2:    return "sse2";
        default:          return "scalar";
    }
}

static double dispatch_dot_f64(simd_isa_t isa, const double *a, const double *b, size_t n) {
    switch (isa) {
        case ISA_AVX512F: return avx512_dot_f64(a, b, n);
        case ISA_AVX2:    return avx2_dot_f64(a, b, n);
        case ISA_SSE2:    return sse2_dot_f64(a, b, n);
        default:          return scalar_dot_f64(a, b, n);
    }
}

static float dispatch_dot_f32(simd_isa_t isa, const float *a, const float *b, size_t n) {
    switch (isa) {
        case ISA_AVX512F: return avx512_dot_f32(a, b, n);
        case ISA_AVX2:    return avx2_dot_f32(a, b, n);
        case ISA_SSE2:    return sse2_dot_f32(a, b, n);
        default:          return scalar_dot_f32(a, b, n);
    }
}

/* --------------------------------------------------------------------------
 * Multi-threaded parallel reducer (pthreads + widest SIMD kernel per chunk)
 * -------------------------------------------------------------------------- */
typedef struct {
    simd_isa_t isa;
    const double *a;
    const double *b;
    size_t start;
    size_t end;
    double partial;
} dot_task_t;

static void *dot_worker(void *arg) {
    dot_task_t *t = (dot_task_t *)arg;
    t->partial = dispatch_dot_f64(t->isa, t->a + t->start, t->b + t->start,
                                  t->end - t->start);
    return NULL;
}

static double parallel_dot_f64(simd_isa_t isa, const double *a, const double *b,
                               size_t n, int threads) {
    if (threads <= 1 || n < 1024) {
        return dispatch_dot_f64(isa, a, b, n);
    }
    if (threads > 32) threads = 32;
    pthread_t th[32];
    dot_task_t tasks[32];
    size_t chunk = (n + (size_t)threads - 1) / (size_t)threads;
    int launched = 0;
    for (int t = 0; t < threads; t++) {
        size_t s = (size_t)t * chunk;
        if (s >= n) break;
        size_t e = s + chunk;
        if (e > n) e = n;
        tasks[t].isa = isa;
        tasks[t].a = a;
        tasks[t].b = b;
        tasks[t].start = s;
        tasks[t].end = e;
        tasks[t].partial = 0.0;
        if (pthread_create(&th[t], NULL, dot_worker, &tasks[t]) != 0) {
            fprintf(stderr, "FAIL: pthread_create(%d)\n", t);
            exit(4);
        }
        launched++;
    }
    double total = 0.0;
    for (int t = 0; t < launched; t++) {
        pthread_join(th[t], NULL);
        total += tasks[t].partial;
    }
    return total;
}

static double now_ms(void) {
    struct timespec ts;
    clock_gettime(CLOCK_MONOTONIC, &ts);
    return (double)ts.tv_sec * 1000.0 + (double)ts.tv_nsec / 1e6;
}

static int nearly_eq_f64(double x, double y, double rel_tol) {
    double diff = x - y;
    if (diff < 0.0) diff = -diff;
    double scale = (x < 0.0 ? -x : x) + (y < 0.0 ? -y : y) + 1.0;
    return diff <= rel_tol * scale;
}

int main(int argc, char **argv) {
    size_t n = 100003; /* intentionally non-multiple of 2, 4, 8, 16 */
    int threads = 4;
    if (argc > 1) n = (size_t)strtoull(argv[1], NULL, 10);
    if (argc > 2) threads = atoi(argv[2]);

    simd_isa_t isa = detect_isa();
    printf("SIMD_ISA: %s (threads=%d, n=%zu)\n", isa_name(isa), threads, n);

    uint64_t *au = aligned_alloc(64, ((n * sizeof(uint64_t) + 63) / 64) * 64);
    uint64_t *bu = aligned_alloc(64, ((n * sizeof(uint64_t) + 63) / 64) * 64);
    uint64_t *ref_u = aligned_alloc(64, ((n * sizeof(uint64_t) + 63) / 64) * 64);
    uint64_t *got_u = aligned_alloc(64, ((n * sizeof(uint64_t) + 63) / 64) * 64);
    double *ad = aligned_alloc(64, ((n * sizeof(double) + 63) / 64) * 64);
    double *bd = aligned_alloc(64, ((n * sizeof(double) + 63) / 64) * 64);
    float *af = aligned_alloc(64, ((n * sizeof(float) + 63) / 64) * 64);
    float *bf = aligned_alloc(64, ((n * sizeof(float) + 63) / 64) * 64);
    if (!au || !bu || !ref_u || !got_u || !ad || !bd || !af || !bf) return 2;

    for (size_t i = 0; i < n; i++) {
        au[i] = (uint64_t)(i + 1);
        bu[i] = (uint64_t)((i % 97) * 3 + 10);
        ad[i] = (double)((int)(i % 101) - 50) * 0.25;
        bd[i] = (double)((int)(i % 67) - 33) * 0.5;
        af[i] = (float)ad[i];
        bf[i] = (float)bd[i];
    }

    int failures = 0;

    /* 1. Checked scalar overflow contract */
    uint64_t ov_a[4] = {1, 2, 3, UINT64_MAX};
    uint64_t ov_b[4] = {10, 20, 30, 1};
    uint64_t ov_o[4] = {0, 0, 0, 0};
    if (scalar_vec_add_u64(ov_a, ov_b, ov_o, 4) != 1) {
        fprintf(stderr, "FAIL: overflow not rejected\n");
        failures++;
    }
    if (scalar_vec_add_u64(au, bu, ref_u, n) != 0) {
        fprintf(stderr, "FAIL: unexpected overflow on safe input\n");
        failures++;
    }

    /* 2. Exact u64 vector add parity across every supported ISA */
    if (isa >= ISA_SSE2) {
        sse2_vec_add_u64_wrap(au, bu, got_u, n);
        if (memcmp(ref_u, got_u, n * sizeof(uint64_t)) != 0) {
            fprintf(stderr, "FAIL: sse2 vec_add_u64 mismatch\n");
            failures++;
        }
    }
    if (isa >= ISA_AVX2) {
        avx2_vec_add_u64_wrap(au, bu, got_u, n);
        if (memcmp(ref_u, got_u, n * sizeof(uint64_t)) != 0) {
            fprintf(stderr, "FAIL: avx2 vec_add_u64 mismatch\n");
            failures++;
        }
    }
    if (isa >= ISA_AVX512F) {
        avx512_vec_add_u64_wrap(au, bu, got_u, n);
        if (memcmp(ref_u, got_u, n * sizeof(uint64_t)) != 0) {
            fprintf(stderr, "FAIL: avx512f vec_add_u64 mismatch\n");
            failures++;
        }
    }

    /* 3. f64 / f32 dot product parity + timing */
    double t0 = now_ms();
    double ref_d = scalar_dot_f64(ad, bd, n);
    double t_scalar = now_ms() - t0;

    t0 = now_ms();
    double got_d = dispatch_dot_f64(isa, ad, bd, n);
    double t_simd = now_ms() - t0;

    t0 = now_ms();
    double par_d = parallel_dot_f64(isa, ad, bd, n, threads);
    double t_par = now_ms() - t0;

    float ref_f = scalar_dot_f32(af, bf, n);
    float got_f = dispatch_dot_f32(isa, af, bf, n);

    if (!nearly_eq_f64(ref_d, got_d, 1e-11)) {
        fprintf(stderr, "FAIL: f64 simd mismatch ref=%.15g got=%.15g\n", ref_d, got_d);
        failures++;
    }
    if (!nearly_eq_f64(ref_d, par_d, 1e-11)) {
        fprintf(stderr, "FAIL: f64 parallel mismatch ref=%.15g par=%.15g\n", ref_d, par_d);
        failures++;
    }
    if (!nearly_eq_f64((double)ref_f, (double)got_f, 1e-4)) {
        fprintf(stderr, "FAIL: f32 simd mismatch ref=%.9g got=%.9g\n", ref_f, got_f);
        failures++;
    }

    /* 4. Match pure Laras simd.laras vec4_dot_u64 oracle ([1,2,3,4].[10,20,30,40] == 300) */
    uint64_t la[4] = {1, 2, 3, 4};
    uint64_t lb[4] = {10, 20, 30, 40};
    if (scalar_dot_u64_wrap(la, lb, 4) != 300) {
        fprintf(stderr, "FAIL: vec4_dot_u64 oracle != 300\n");
        failures++;
    }

    printf("DOT_F64: ref=%.6f simd=%.6f par=%.6f (scalar=%.3fms simd=%.3fms par=%.3fms)\n",
           ref_d, got_d, par_d, t_scalar, t_simd, t_par);
    printf("SIMD_PARALLEL_VERIFY: %s (failures=%d)\n",
           failures == 0 ? "PASS" : "FAIL", failures);

    free(au); free(bu); free(ref_u); free(got_u);
    free(ad); free(bd); free(af); free(bf);
    return failures == 0 ? 0 : 1;
}
