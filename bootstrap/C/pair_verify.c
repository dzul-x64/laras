/* Strict pre-seed snapshot pair validator (R03).
 *
 * Compiles with the host C11 compiler only; never executes or trusts the
 * snapshot being checked. Validates pinned revision before opening the C
 * output, strict JSON structure with unique required keys and types, actual
 * input bytes/digests, combined input digest, and the exact C bytes that a
 * seed compiler would compile.
 *
 * Usage:
 *   pair_verify <pin.txt> <snapshot.c> <snapshot.meta.json> \
 *               <linux.laras> <main.laras>
 *
 * Prints "PAIR: PASS ..." or "PAIR: FAIL <reason>"; exit 0 or 1.
 */
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

/* --------------------------- SHA-256 ----------------------------------- */
typedef struct {
    uint32_t h[8];
    uint64_t total;
    uint8_t tail[64];
    size_t tail_len;
} sha256_ctx;

static const uint32_t K256[64] = {
    0x428a2f98u,0x71374491u,0xb5c0fbcfu,0xe9b5dba5u,0x3956c25bu,0x59f111f1u,0x923f82a4u,0xab1c5ed5u,
    0xd807aa98u,0x12835b01u,0x243185beu,0x550c7dc3u,0x72be5d74u,0x80deb1feu,0x9bdc06a7u,0xc19bf174u,
    0xe49b69c1u,0xefbe4786u,0x0fc19dc6u,0x240ca1ccu,0x2de92c6fu,0x4a7484aau,0x5cb0a9dcu,0x76f988dau,
    0x983e5152u,0xa831c66du,0xb00327c8u,0xbf597fc7u,0xc6e00bf3u,0xd5a79147u,0x06ca6351u,0x14292967u,
    0x27b70a85u,0x2e1b2138u,0x4d2c6dfcu,0x53380d13u,0x650a7354u,0x766a0abbu,0x81c2c92eu,0x92722c85u,
    0xa2bfe8a1u,0xa81a664bu,0xc24b8b70u,0xc76c51a3u,0xd192e819u,0xd6990624u,0xf40e3585u,0x106aa070u,
    0x19a4c116u,0x1e376c08u,0x2748774cu,0x34b0bcb5u,0x391c0cb3u,0x4ed8aa4au,0x5b9cca4fu,0x682e6ff3u,
    0x748f82eeu,0x78a5636fu,0x84c87814u,0x8cc70208u,0x90befffau,0xa4506cebu,0xbef9a3f7u,0xc67178f2u
};
static uint32_t rotr(uint32_t x, unsigned n) { return (x >> n) | (x << (32 - n)); }
static void sha_block(sha256_ctx *c, const uint8_t *p) {
    uint32_t w[64], a,b;
    for (int i = 0; i < 16; i++)
        w[i] = ((uint32_t)p[4*i]<<24)|((uint32_t)p[4*i+1]<<16)|((uint32_t)p[4*i+2]<<8)|p[4*i+3];
    for (int i = 16; i < 64; i++) {
        uint32_t s0 = rotr(w[i-15],7)^rotr(w[i-15],18)^(w[i-15]>>3);
        uint32_t s1 = rotr(w[i-2],17)^rotr(w[i-2],19)^(w[i-2]>>10);
        w[i] = w[i-16]+s0+w[i-7]+s1;
    }
    a=c->h[0]; b=c->h[1];
    uint32_t cc=c->h[2], dd=c->h[3], e=c->h[4], f=c->h[5], g=c->h[6], h=c->h[7];
    for (int i = 0; i < 64; i++) {
        uint32_t s1 = rotr(e,6)^rotr(e,11)^rotr(e,25);
        uint32_t ch = (e&f)^((~e)&g);
        uint32_t t1 = h+s1+ch+K256[i]+w[i];
        uint32_t s0 = rotr(a,2)^rotr(a,13)^rotr(a,22);
        uint32_t maj = (a&b)^(a&cc)^(b&cc);
        uint32_t t2 = s0+maj;
        h=g; g=f; f=e; e=dd+t1; dd=cc; cc=b; b=a; a=t1+t2;
    }
    c->h[0]+=a; c->h[1]+=b; c->h[2]+=cc; c->h[3]+=dd;
    c->h[4]+=e; c->h[5]+=f; c->h[6]+=g; c->h[7]+=h;
}
static void sha_init(sha256_ctx *c) {
    c->h[0]=0x6a09e667u; c->h[1]=0xbb67ae85u; c->h[2]=0x3c6ef372u; c->h[3]=0xa54ff53au;
    c->h[4]=0x510e527fu; c->h[5]=0x9b05688cu; c->h[6]=0x1f83d9abu; c->h[7]=0x5be0cd19u;
    c->total=0; c->tail_len=0;
}
static void sha_update(sha256_ctx *c, const uint8_t *p, size_t n) {
    c->total += (uint64_t)n;
    if (c->tail_len) {
        size_t take = 64 - c->tail_len;
        if (take > n) take = n;
        memcpy(c->tail + c->tail_len, p, take);
        c->tail_len += take; p += take; n -= take;
        if (c->tail_len == 64) { sha_block(c, c->tail); c->tail_len = 0; }
    }
    while (n >= 64) { sha_block(c, p); p += 64; n -= 64; }
    if (n) { memcpy(c->tail, p, n); c->tail_len = n; }
}
static void sha_final(sha256_ctx *c, uint8_t out[32]) {
    uint64_t bits = c->total * 8;
    uint8_t pad = 0x80;
    sha_update(c, &pad, 1);
    uint8_t zero = 0;
    while (c->tail_len != 56) sha_update(c, &zero, 1);
    uint8_t lenb[8];
    for (int i = 0; i < 8; i++) lenb[i] = (uint8_t)(bits >> (56 - 8*i));
    sha_update(c, lenb, 8);
    for (int i = 0; i < 8; i++) {
        out[4*i]   = (uint8_t)(c->h[i] >> 24);
        out[4*i+1] = (uint8_t)(c->h[i] >> 16);
        out[4*i+2] = (uint8_t)(c->h[i] >> 8);
        out[4*i+3] = (uint8_t)c->h[i];
    }
}
static void hex32(const uint8_t d[32], char out[65]) {
    static const char *hx = "0123456789abcdef";
    for (int i = 0; i < 32; i++) { out[2*i]=hx[d[i]>>4]; out[2*i+1]=hx[d[i]&15]; }
    out[64] = 0;
}
static uint8_t *read_file(const char *path, size_t *len) {
    FILE *f = fopen(path, "rb");
    if (!f) return NULL;
    size_t cap = 4096, n = 0;
    uint8_t *b = (uint8_t *)malloc(cap);
    if (!b) { fclose(f); return NULL; }
    for (;;) {
        if (n + 1 >= cap) { cap *= 2; uint8_t *nb = (uint8_t *)realloc(b, cap); if (!nb) { free(b); fclose(f); return NULL; } b = nb; }
        size_t k = fread(b + n, 1, cap - n - 1, f);
        n += k;
        if (k == 0) break;
    }
    b[n] = 0;
    fclose(f);
    *len = n;
    return b;
}
static int file_hash(const char *path, char hex[65], uint8_t raw[32], size_t *size) {
    size_t n;
    uint8_t *b = read_file(path, &n);
    if (!b) return 1;
    sha256_ctx s; sha_init(&s); sha_update(&s, b, n); sha_final(&s, raw);
    hex32(raw, hex);
    free(b);
    if (size) *size = n;
    return 0;
}

/* --------------------------- strict JSON -------------------------------- */
typedef enum { J_STR, J_NUM, J_OBJ, J_ARR } jtype;
typedef struct jnode jnode;
struct jnode {
    jtype t;
    char *s;
    uint64_t num;
    char **keys;
    jnode **vals;
    size_t n;
};
static const char *jerr = NULL;
typedef struct { const char *s; size_t n, p; } jparse;
static void jws(jparse *j) { while (j->p < j->n && (j->s[j->p]==' '||j->s[j->p]=='\n'||j->s[j->p]=='\r'||j->s[j->p]=='\t')) j->p++; }
static jnode *jvalue(jparse *j);
static char *jstring(jparse *j) {
    if (j->p >= j->n || j->s[j->p] != '"') { jerr="expected string"; return NULL; }
    j->p++;
    size_t cap = 32, n = 0;
    char *out = (char *)malloc(cap);
    if (!out) { jerr="out of memory"; return NULL; }
    while (j->p < j->n) {
        unsigned char c = (unsigned char)j->s[j->p++];
        if (c == '"') { out[n]=0; return out; }
        if (c < 0x20) { free(out); jerr="unescaped control char"; return NULL; }
        if (c == '\\') {
            if (j->p >= j->n) { free(out); jerr="truncated escape"; return NULL; }
            unsigned char e = (unsigned char)j->s[j->p++];
            char v;
            switch (e) {
                case '"': v='"'; break; case '\\': v='\\'; break; case '/': v='/'; break;
                case 'b': v='\b'; break; case 'f': v='\f'; break; case 'n': v='\n'; break;
                case 'r': v='\r'; break; case 't': v='\t'; break;
                case 'u': {
                    unsigned cp = 0;
                    for (int i=0;i<4;i++) {
                        if (j->p>=j->n) { free(out); jerr="truncated unicode escape"; return NULL; }
                        char h=j->s[j->p++]; cp <<= 4;
                        if (h>='0'&&h<='9') cp |= (unsigned)(h-'0');
                        else if (h>='a'&&h<='f') cp |= (unsigned)(h-'a'+10);
                        else if (h>='A'&&h<='F') cp |= (unsigned)(h-'A'+10);
                        else { free(out); jerr="bad unicode escape"; return NULL; }
                    }
                    if (cp > 0x7f) { free(out); jerr="non-ascii string"; return NULL; }
                    v=(char)cp; break;
                }
                default: free(out); jerr="bad escape"; return NULL;
            }
            c = (unsigned char)v;
        }
        if (n + 2 > cap) { cap *= 2; char *no = (char *)realloc(out, cap); if (!no) { free(out); jerr="out of memory"; return NULL; } out = no; }
        out[n++] = (char)c;
    }
    free(out); jerr="unterminated string"; return NULL;
}
static jnode *jnew(jtype t) {
    jnode *x = (jnode *)calloc(1, sizeof(jnode));
    if (!x) jerr="out of memory";
    if (x) x->t = t;
    return x;
}
static jnode *jvalue(jparse *j) {
    jws(j);
    if (j->p >= j->n) { jerr="truncated JSON"; return NULL; }
    char c = j->s[j->p];
    jnode *x = NULL;
    if (c == '"') {
        x = jnew(J_STR); if (!x) return NULL;
        x->s = jstring(j); if (!x->s) return NULL;
        return x;
    }
    if (c == '{' || c == '[') {
        int obj = (c == '{');
        x = jnew(obj ? J_OBJ : J_ARR); if (!x) return NULL;
        j->p++;
        jws(j);
        if ((obj && j->p<j->n && j->s[j->p]=='}') || (!obj && j->p<j->n && j->s[j->p]==']')) { j->p++; return x; }
        for (;;) {
            char *key = NULL;
            if (obj) {
                jws(j);
                key = jstring(j); if (!key) return NULL;
                for (size_t i = 0; i < x->n; i++) {
                    if (strcmp(x->keys[i], key) == 0) { free(key); jerr="duplicate key"; return NULL; }
                }
                jws(j);
                if (j->p >= j->n || j->s[j->p] != ':') { free(key); jerr="expected colon"; return NULL; }
                j->p++;
            }
            jnode *v = jvalue(j);
            if (!v) { free(key); return NULL; }
            x->keys = (char **)realloc(x->keys, (x->n+1)*sizeof(char *));
            x->vals = (jnode **)realloc(x->vals, (x->n+1)*sizeof(jnode *));
            if (!x->keys || !x->vals) { free(key); jerr="out of memory"; return NULL; }
            x->keys[x->n] = key; x->vals[x->n] = v; x->n++;
            jws(j);
            if (j->p >= j->n) { jerr="truncated container"; return NULL; }
            char end = obj ? '}' : ']';
            if (j->s[j->p] == end) { j->p++; return x; }
            if (j->s[j->p] != ',') { jerr="expected comma or end"; return NULL; }
            j->p++;
        }
    }
    if (c >= '0' && c <= '9') {
        x = jnew(J_NUM); if (!x) return NULL;
        uint64_t v = 0;
        size_t start = j->p;
        while (j->p < j->n && j->s[j->p] >= '0' && j->s[j->p] <= '9') {
            unsigned d = (unsigned)(j->s[j->p] - '0');
            if (v > (UINT64_MAX - d) / 10) { jerr="integer overflow"; return NULL; }
            v = v * 10 + d; j->p++;
        }
        if (j->p == start || (j->p - start > 1 && j->s[start] == '0')) { jerr="bad integer"; return NULL; }
        if (j->p < j->n && (j->s[j->p]=='.'||j->s[j->p]=='e'||j->s[j->p]=='E')) { jerr="float not allowed"; return NULL; }
        x->num = v;
        return x;
    }
    jerr="unexpected JSON token";
    return NULL;
}
static void jfree(jnode *x) {
    if (!x) return;
    if (x->t == J_STR) free(x->s);
    for (size_t i = 0; i < x->n; i++) { free(x->keys[i]); jfree(x->vals[i]); }
    free(x->keys); free(x->vals); free(x);
}
static jnode *jget(jnode *o, const char *k) {
    if (!o || o->t != J_OBJ) return NULL;
    for (size_t i = 0; i < o->n; i++) if (strcmp(o->keys[i], k) == 0) return o->vals[i];
    return NULL;
}
static const char *jstr(jnode *o, const char *k) {
    jnode *v = jget(o, k);
    return (v && v->t == J_STR) ? v->s : NULL;
}
static int key_set(jnode *o, const char *const *want, size_t n) {
    if (!o || o->t != J_OBJ || o->n != n) return 0;
    for (size_t i = 0; i < n; i++) if (!jget(o, want[i])) return 0;
    return 1;
}
static int valid_revision(const char *r) {
    size_t n = strlen(r);
    if (n == 0 || n > 200) return 0;
    for (size_t i = 0; i < n; i++) {
        unsigned char c = (unsigned char)r[i];
        int al = (c>='A'&&c<='Z')||(c>='a'&&c<='z');
        int di = (c>='0'&&c<='9');
        if (i == 0 && !al && !di) return 0;
        if (!al && !di && c!='.' && c!='_' && c!='-' && c!='+' && c!='/') return 0;
    }
    return 1;
}

/* --------------------------- pin file ---------------------------------- */
typedef struct {
    char schema[128], revision[256], profile[128], digest[65];
    char out_sha[65], out_bytes[32];
    char input_path[4][128], input_sha[4][65];
    int ninput;
} pin;
static int load_pin(const char *path, pin *p) {
    size_t n;
    char *b = (char *)read_file(path, &n);
    if (!b) return 1;
    memset(p, 0, sizeof(*p));
    for (char *line = strtok(b, "\r\n"); line; line = strtok(NULL, "\r\n")) {
        char *eq = strchr(line, '=');
        if (!eq) { free(b); return 1; }
        *eq = 0;
        const char *k = line, *v = eq + 1;
        if (!strcmp(k,"schema")) snprintf(p->schema,sizeof p->schema,"%s",v);
        else if (!strcmp(k,"source_revision")) snprintf(p->revision,sizeof p->revision,"%s",v);
        else if (!strcmp(k,"profile")) snprintf(p->profile,sizeof p->profile,"%s",v);
        else if (!strcmp(k,"input_digest")) snprintf(p->digest,sizeof p->digest,"%s",v);
        else if (!strcmp(k,"output_sha256")) snprintf(p->out_sha,sizeof p->out_sha,"%s",v);
        else if (!strcmp(k,"output_bytes")) snprintf(p->out_bytes,sizeof p->out_bytes,"%s",v);
        else if (!strncmp(k,"input",5) && p->ninput < 4) {
            int idx = -1;
            if (k[5] >= '0' && k[5] <= '3' && k[6] == '_') idx = k[5]-'0';
            if (idx < 0) { free(b); return 1; }
            if (!strcmp(k+7,"path")) snprintf(p->input_path[idx],sizeof p->input_path[0],"%s",v);
            else if (!strcmp(k+7,"sha256")) snprintf(p->input_sha[idx],sizeof p->input_sha[0],"%s",v);
            else { free(b); return 1; }
        } else { free(b); return 1; }
    }
    free(b);
    if (!p->schema[0] || !valid_revision(p->revision) || strlen(p->digest)!=64 ||
        strlen(p->out_sha)!=64 || !p->out_bytes[0]) return 1;
    p->ninput = 0;
    for (int i = 0; i < 4; i++) {
        if (p->input_path[i][0] || p->input_sha[i][0]) {
            if (!p->input_path[i][0] || strlen(p->input_sha[i])!=64) return 1;
            p->ninput++;
        }
    }
    return 0;
}

static const char *basename_of(const char *path) {
    const char *b = path;
    for (const char *p = path; *p; p++) if (*p=='/'||*p=='\\') b = p+1;
    return b;
}
static int fail(const char *reason) {
    printf("PAIR: FAIL %s\n", reason);
    return 1;
}

int main(int argc, char **argv) {
    if (argc != 6) return fail("usage: pair_verify <pin> <c> <meta> <sysroot> <app>");
    pin pn;
    if (load_pin(argv[1], &pn)) return fail("invalid pin file");
    size_t mn = 0;
    char *mtext = (char *)read_file(argv[3], &mn);
    if (!mtext) return fail("metadata unreadable");
    jparse jp = { mtext, mn, 0 };
    jnode *root = jvalue(&jp);
    if (!root) { free(mtext); return fail(jerr ? jerr : "invalid JSON"); }
    jws(&jp);
    if (jp.p != jp.n) { jfree(root); free(mtext); return fail("trailing JSON data"); }
    const char *fmt = jstr(root, "format");
    if (!fmt && strcmp(pn.schema, "laras-c-snapshot/1") == 0) fmt = jstr(root, "schema");
    if (!fmt || strcmp(fmt, pn.schema) != 0) {
        jfree(root); free(mtext); return fail("schema/format mismatch");
    }
    const char *rev = jstr(root, "source_revision");
    if (!rev || !valid_revision(rev)) {
        jfree(root); free(mtext); return fail("invalid or missing source_revision");
    }
    if (strcmp(rev, pn.revision) != 0) {
        jfree(root); free(mtext); return fail("source_revision differs from pinned revision");
    }
    /* Revision authority is established before opening the C output. */
    char sys_hex[65], app_hex[65], c_hex[65];
    uint8_t sys_raw[32], app_raw[32], c_raw[32];
    size_t sys_size = 0, app_size = 0, c_size = 0;
    if (file_hash(argv[4], sys_hex, sys_raw, &sys_size)) { jfree(root); free(mtext); return fail("sysroot input unreadable"); }
    if (file_hash(argv[5], app_hex, app_raw, &app_size)) { jfree(root); free(mtext); return fail("app input unreadable"); }
    if (strcmp(pn.schema, "laras-snapshot-meta/2") == 0) {
        sha256_ctx dc; sha_init(&dc);
        sha_update(&dc, sys_raw, 32); sha_update(&dc, app_raw, 32); sha_update(&dc, (const uint8_t*)rev, strlen(rev));
        uint8_t dig[32]; char dig_hex[65]; sha_final(&dc, dig); hex32(dig, dig_hex);
        const char *mdig = jstr(root, "input_digest");
        if (!mdig || strcmp(mdig, dig_hex) != 0 || strcmp(mdig, pn.digest) != 0) {
            jfree(root); free(mtext); return fail("input_digest mismatch");
        }
    } else {
        const char *mdig = jstr(root, "input_digest");
        if (!mdig || strcmp(mdig, pn.digest) != 0) {
            jfree(root); free(mtext); return fail("input_digest mismatch");
        }
    }
    if (file_hash(argv[2], c_hex, c_raw, &c_size)) { jfree(root); free(mtext); return fail("snapshot unreadable"); }
    if (strcmp(c_hex, pn.out_sha) != 0) { jfree(root); free(mtext); return fail("snapshot C differs from pinned release bytes"); }
    char exp_bytes[32]; snprintf(exp_bytes, sizeof exp_bytes, "%zu", c_size);
    if (strcmp(exp_bytes, pn.out_bytes) != 0) { jfree(root); free(mtext); return fail("snapshot C size differs from pinned release"); }

    if (strcmp(pn.schema, "laras-snapshot-meta/2") == 0) {
        static const char *const top[] = {"format","generator","source_revision","profile","target",
                                          "sysroot","adaptor","inputs","input_digest","output"};
        static const char *const inkey[] = {"role","path","bytes","sha256"};
        static const char *const outkey[] = {"path","bytes","sha256"};
        if (!key_set(root, top, 10)) { jfree(root); free(mtext); return fail("unexpected top-level keys"); }
        if (strcmp(jstr(root,"generator"),"laras-emit-c-e1") != 0 ||
            strcmp(jstr(root,"profile"), pn.profile) != 0 ||
            strcmp(jstr(root,"target"),"host-conditional-linux-windows-x86-64") != 0 ||
            strcmp(jstr(root,"sysroot"),"compiler/sysroot/linux") != 0 ||
            strcmp(jstr(root,"adaptor"),"host-conditional") != 0) {
            jfree(root); free(mtext); return fail("generator/profile/target/sysroot/adaptor mismatch");
        }
        jnode *ins = jget(root, "inputs");
        if (!ins || ins->t != J_ARR || ins->n != 2) { jfree(root); free(mtext); return fail("inputs list invalid"); }
        const char *want_role[2] = {"sysroot-linux","app"};
        const char *want_path[2] = {"@linux/linux.laras","src/app/main.laras"};
        const char *want_hex[2] = {sys_hex, app_hex};
        size_t want_size[2] = {sys_size, app_size};
        for (int i = 0; i < 2; i++) {
            jnode *e = ins->vals[i];
            if (!key_set(e, inkey, 4) || strcmp(jstr(e,"role"),want_role[i]) != 0 ||
                strcmp(jstr(e,"path"),want_path[i]) != 0) {
                jfree(root); free(mtext); return fail("input role/path mismatch");
            }
            jnode *bn = jget(e, "bytes");
            char nb[32]; snprintf(nb, sizeof nb, "%zu", want_size[i]);
            if (!bn || bn->t != J_NUM || bn->num != want_size[i] || strcmp(jstr(e,"sha256"),want_hex[i]) != 0) {
                jfree(root); free(mtext); return fail("input bytes/sha256 mismatch");
            }
        }
        jnode *out = jget(root, "output");
        if (!out || !key_set(out, outkey, 3) || strcmp(jstr(out,"path"),basename_of(argv[2])) != 0) {
            jfree(root); free(mtext); return fail("output object invalid");
        }
        jnode *ob = jget(out, "bytes");
        if (!ob || ob->t != J_NUM || ob->num != c_size || strcmp(jstr(out,"sha256"),c_hex) != 0) {
            jfree(root); free(mtext); return fail("output bytes/sha256 mismatch");
        }
    } else if (strcmp(pn.schema, "laras-c-snapshot/1") == 0) {
        static const char *const top[] = {"schema","generator","source_revision","entry","profile","target",
                                          "os","abi","input_digest","inputs","c_assumptions"};
        static const char *const inkey[] = {"path","sha256"};
        static const char *const ca[] = {"standard","compilers","int_bits","long_bits","pointer_bits",
                                         "endianness","int128","inline_asm"};
        if (!key_set(root, top, 11) || strcmp(jstr(root,"schema"),"laras-c-snapshot/1") != 0 ||
            strcmp(jstr(root,"generator"),"laras emit-c v0.13") != 0 ||
            strcmp(jstr(root,"profile"), pn.profile) != 0 ||
            strcmp(jstr(root,"target"),"baseline64") != 0 ||
            strcmp(jstr(root,"os"),"linux") != 0 || strcmp(jstr(root,"abi"),"sysv64") != 0 ||
            !jstr(root,"entry") || !jstr(root,"entry")[0] ||
            !key_set(jget(root,"c_assumptions"), ca, 8)) {
            jfree(root); free(mtext); return fail("legacy schema structure mismatch");
        }
        jnode *ins = jget(root, "inputs");
        if (!ins || ins->t != J_ARR || (size_t)ins->n != (size_t)pn.ninput) {
            jfree(root); free(mtext); return fail("legacy inputs list mismatch");
        }
        for (int i = 0; i < pn.ninput; i++) {
            jnode *e = ins->vals[i];
            if (!key_set(e, inkey, 2) || strcmp(jstr(e,"path"),pn.input_path[i]) != 0 ||
                strcmp(jstr(e,"sha256"),pn.input_sha[i]) != 0) {
                jfree(root); free(mtext); return fail("legacy input path/sha256 mismatch");
            }
        }
    } else {
        jfree(root); free(mtext); return fail("unsupported schema");
    }
    printf("PAIR: PASS schema=%s revision=%s c_sha256=%s c_bytes=%s\n", pn.schema, rev, c_hex, exp_bytes);
    jfree(root);
    free(mtext);
    return 0;
}
