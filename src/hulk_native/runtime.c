// The runtime of the native backends (ARM64 and x86-64), linked with the
// assembly the compiler generates. It is the same design as the MIPS runtime
// (src/hulk_mips/runtime.s), with 64-bit words in one register.
//
// Words are NaN-boxed: a Number is an IEEE double; the high 16 bits 0xFFF9
// mark a Boolean, 0xFFFA a pointer and 0xFFFB null.
//
// The numbers and the math must give the same bits as the other backends:
// the algorithms are those of src/hulk_backend/math.rs, operation by
// operation, and this file is compiled with -ffp-contract=off so the C
// compiler never fuses a multiplication and an addition.

#include <math.h>
#include <setjmp.h>
#include <stdarg.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>

typedef uint64_t Word;

#define TAG_SHIFT 48
#define BOOLEAN_TAG 0xFFF9ULL
#define POINTER_TAG 0xFFFAULL
#define NULL_TAG 0xFFFBULL
#define NULL_WORD (NULL_TAG << TAG_SHIFT)
#define CANONICAL_NAN 0x7FF8000000000000ULL
#define ADDRESS_MASK 0x0000FFFFFFFFFFFFULL

#define KIND_OBJECT 0
#define KIND_FUNCTION 1
#define KIND_STRING 2
#define KIND_VECTOR 3

#define MAX_DEPTH 10000

// A type descriptor, as the generated code emits it.
typedef struct Type {
    const char *name;
    uint64_t kind;
    uint64_t attributes;
    const int64_t *conforms;
    uint64_t id;
    void *vtable[];
} Type;

typedef struct Object {
    Type *type;
    Word attributes[];
} Object;

typedef struct String {
    Type *type;
    uint64_t length;
    char bytes[];
} String;

typedef struct Vector {
    Type *type;
    uint64_t length;
    uint64_t capacity;
    int64_t cursor;
    Word *items;
} Vector;

// Defined by the generated code.
extern Type ht_Number, ht_Boolean, ht_String, ht_Object;
extern const char *rt_method_names[];
extern uint64_t rt_heap_size, rt_gc_stress;
extern Word h__Sentry(void);
// Calls a HULK function with one argument, with the HULK convention.
extern Word rt_call1(void *code, Word argument);

// Read and written by the generated code.
uint64_t rt_span[2];
uint64_t rt_depth;
uint64_t rt_gc_pending;

static uint64_t rand_seed;
static char *stack_base;

// ---------------------------------------------------------------- words

static Word number_word(double n) {
    Word w;
    if (n != n) {
        return CANONICAL_NAN;
    }
    memcpy(&w, &n, sizeof w);
    return w;
}

static double word_number(Word w) {
    double n;
    memcpy(&n, &w, sizeof n);
    return n;
}

static uint64_t tag(Word w) { return w >> TAG_SHIFT; }
static int is_number(Word w) { return tag(w) < BOOLEAN_TAG || tag(w) > NULL_TAG; }
static int is_boolean(Word w) { return tag(w) == BOOLEAN_TAG; }
static int is_pointer(Word w) { return tag(w) == POINTER_TAG; }
static int is_null(Word w) { return w == NULL_WORD; }
static Word boolean_word(int b) { return (BOOLEAN_TAG << TAG_SHIFT) | (b ? 1 : 0); }
static Word pointer_word(void *p) { return (POINTER_TAG << TAG_SHIFT) | (uint64_t)p; }
static void *word_pointer(Word w) { return (void *)(w & ADDRESS_MASK); }

static Type *type_of(Word w) {
    if (is_boolean(w)) return &ht_Boolean;
    if (is_null(w)) return &ht_Object;
    if (is_pointer(w)) return *(Type **)word_pointer(w);
    return &ht_Number;
}

static uint64_t kind_of(Word w) { return is_pointer(w) ? type_of(w)->kind : KIND_OBJECT; }

// ---------------------------------------------------------------- errors

// The source of the program, when the executable was built with
// `hulk build`: errors are then shown with their line and column. Without it
// (when a backend runs the program), they are marked for the backend.
extern const char *rt_source;

// Reports a runtime error at the span of the instruction that failed and
// ends the program.
static void fail(const char *format, ...) __attribute__((noreturn, format(printf, 1, 2)));

static void fail(const char *format, ...) {
    char message[512];
    va_list args;
    va_start(args, format);
    vsnprintf(message, sizeof message, format, args);
    va_end(args);

    fflush(stdout);
    if (rt_source) {
        // Lines and columns count characters, like the compiler.
        uint64_t line = 1, column = 1;
        for (uint64_t i = 0; rt_source[i] && i < rt_span[0]; i++) {
            if (rt_source[i] == '\n') {
                line++;
                column = 1;
            } else if (((uint8_t)rt_source[i] & 0xC0) != 0x80) {
                column++;
            }
        }
        fprintf(stderr, "Runtime error at line %llu, column %llu: %s\n", (unsigned long long)line,
                (unsigned long long)column, message);
    } else {
        printf("@@HULK_ERROR@@ %llu %llu %s\n", (unsigned long long)rt_span[0],
               (unsigned long long)rt_span[1], message);
        fflush(stdout);
    }
    exit(1);
}

static void error(const char *message) { fail("%s", message); }

static const char *type_name(Word w) {
    if (is_null(w)) return "Null";
    return type_of(w)->name;
}

static void null_error(void) { error("Cannot use the value of a loop with no iterations"); }

void rt_stack_overflow(void) { error("Stack overflow"); }

void rt_not_number(Word w) {
    if (is_null(w)) null_error();
    fail("Expected Number, got %s", type_name(w));
}

void rt_not_boolean(Word w) {
    if (is_null(w)) null_error();
    fail("Expected Boolean, got %s", type_name(w));
}

// ---------------------------------------------------------------- memory
//
// Mark-sweep, like the MIPS runtime: an arena of blocks with an 8-byte
// aligned header [size | flags] before each object and a bitmap of where
// blocks start. Allocating only asks for a collection; it happens at the
// next safepoint of the generated code. The roots are the 8-aligned words of
// the stack with the pointer tag that point to a block in use, and the
// explicit roots of the runtime.

#define FLAG_FREE 1ULL
#define FLAG_MARKED 2ULL
#define FLAG_RAW 4ULL
#define HEADER 16

typedef struct Block {
    uint64_t size;
    uint64_t flags;
} Block;

static char *heap_start, *heap_top, *heap_end;
static uint8_t *bitmap;
static Block *free_list;
static uint64_t allocated, threshold, min_threshold;

// Pointers the runtime needs across a call to HULK code, which may collect.
static Word roots[256];
static int root_count;

static void push_root(Word w) {
    if (root_count == 256) error("Too many runtime roots");
    roots[root_count++] = w;
}

static void pop_roots(int n) { root_count -= n; }

static void bitmap_set(char *block, int on) {
    uint64_t i = (uint64_t)(block - heap_start) / 8;
    if (on) bitmap[i / 8] |= (uint8_t)(1u << (i % 8));
    else bitmap[i / 8] &= (uint8_t)~(1u << (i % 8));
}

static int bitmap_get(char *block) {
    uint64_t i = (uint64_t)(block - heap_start) / 8;
    return (bitmap[i / 8] >> (i % 8)) & 1;
}

static Block *free_next(Block *b) { return *(Block **)((char *)b + HEADER); }
static void set_free_next(Block *b, Block *next) { *(Block **)((char *)b + HEADER) = next; }

static void *allocate(uint64_t bytes, uint64_t flags) {
    uint64_t size = ((bytes + 7) & ~7ULL) + HEADER;
    allocated += size;
    if (rt_gc_stress || allocated >= threshold) rt_gc_pending = 1;

    // First fit in the free list, splitting the block if enough is left.
    Block **link = &free_list;
    for (Block *b = free_list; b; link = (Block **)((char *)b + HEADER), b = free_next(b)) {
        if (b->size < size) continue;
        Block *next = free_next(b);
        if (b->size - size >= HEADER + 8) {
            Block *rest = (Block *)((char *)b + size);
            rest->size = b->size - size;
            rest->flags = FLAG_FREE;
            set_free_next(rest, next);
            bitmap_set((char *)rest, 1);
            *link = rest;
            b->size = size;
        } else {
            *link = next;
        }
        b->flags = flags;
        return (char *)b + HEADER;
    }

    if (heap_top + size > heap_end) error("Out of memory");
    Block *b = (Block *)heap_top;
    heap_top += size;
    b->size = size;
    b->flags = flags;
    bitmap_set((char *)b, 1);
    return (char *)b + HEADER;
}

// The block of the object an address points to, if it is one in use.
static Block *object_block(uint64_t address) {
    char *p = (char *)address;
    if (p < heap_start + HEADER || p >= heap_top || (address & 7) != 0) return NULL;
    Block *b = (Block *)(p - HEADER);
    if (!bitmap_get((char *)b)) return NULL;
    if (b->flags & (FLAG_FREE | FLAG_RAW)) return NULL;
    return b;
}

static uint64_t *mark_stack;
static uint64_t mark_count, mark_capacity;

static void mark_push(uint64_t address) {
    if (mark_count == mark_capacity) {
        mark_capacity = mark_capacity ? mark_capacity * 2 : 1024;
        mark_stack = realloc(mark_stack, mark_capacity * sizeof *mark_stack);
    }
    mark_stack[mark_count++] = address;
}

static void mark_word(Word w) {
    if (is_pointer(w)) mark_push((uint64_t)word_pointer(w));
}

static void mark(void) {
    while (mark_count) {
        uint64_t address = mark_stack[--mark_count];
        Block *b = object_block(address);
        if (!b || (b->flags & FLAG_MARKED)) continue;
        b->flags |= FLAG_MARKED;

        Type *type = *(Type **)address;
        if (type->kind == KIND_STRING) continue;
        if (type->kind == KIND_VECTOR) {
            Vector *v = (Vector *)address;
            ((Block *)((char *)v->items - HEADER))->flags |= FLAG_MARKED;
            for (uint64_t i = 0; i < v->length; i++) mark_word(v->items[i]);
            continue;
        }
        Object *o = (Object *)address;
        for (uint64_t i = 0; i < type->attributes; i++) mark_word(o->attributes[i]);
    }
}

static void sweep(void) {
    uint64_t live = 0;
    Block *run = NULL;
    free_list = NULL;

    for (char *p = heap_start; p < heap_top;) {
        Block *b = (Block *)p;
        uint64_t size = b->size;
        if (!(b->flags & FLAG_FREE) && (b->flags & FLAG_MARKED)) {
            b->flags &= ~FLAG_MARKED;
            live += size;
            run = NULL;
        } else {
            // In stress mode the freed memory is poisoned, so a pointer the
            // collector missed reads garbage instead of the old contents.
            if (rt_gc_stress) memset(p + HEADER, 0xDB, size - HEADER);
            if (run) {
                run->size += size;
                bitmap_set(p, 0);
            } else {
                b->flags = FLAG_FREE;
                set_free_next(b, free_list);
                free_list = b;
                run = b;
            }
        }
        p += size;
    }

    // The next collection comes after allocating what is still in use, at
    // least the minimum, and at most half of the free space.
    threshold = live > min_threshold ? live : min_threshold;
    uint64_t half_free = ((uint64_t)(heap_end - heap_start) - live) / 2;
    if (threshold > half_free) threshold = half_free;
}

__attribute__((noinline)) static void collect_from(char *stack_top) {
    for (char *p = (char *)((uint64_t)stack_top & ~7ULL); p < stack_base; p += 8) {
        mark_word(*(Word *)p);
    }
    for (int i = 0; i < root_count; i++) mark_word(roots[i]);
    mark();
    sweep();
    allocated = 0;
    rt_gc_pending = 0;
}

// Called at the safepoints of the generated code when a collection is due.
void rt_safepoint(void) {
    // setjmp spills the registers of the runtime to the stack, where the
    // scan finds them.
    jmp_buf registers;
    setjmp(registers);
    volatile char top;
    collect_from((char *)&top);
}

// ---------------------------------------------------------------- objects

Word rt_new_object(Type *type) {
    Object *o = allocate(8 + 8 * type->attributes, 0);
    o->type = type;
    for (uint64_t i = 0; i < type->attributes; i++) o->attributes[i] = NULL_WORD;
    return pointer_word(o);
}

static String *new_string(uint64_t length) {
    String *s = allocate(16 + length + 1, 0);
    s->type = &ht_String;
    s->length = length;
    s->bytes[length] = 0;
    return s;
}

static String *string_from(const char *text, uint64_t length) {
    String *s = new_string(length);
    memcpy(s->bytes, text, length);
    return s;
}

static String *concat(String *a, String *b) {
    push_root(pointer_word(a));
    push_root(pointer_word(b));
    String *s = new_string(a->length + b->length);
    pop_roots(2);
    memcpy(s->bytes, a->bytes, a->length);
    memcpy(s->bytes + a->length, b->bytes, b->length);
    return s;
}

Word rt_new_vector(Type *type, Word size) {
    uint64_t length = (uint64_t)word_number(size);
    uint64_t capacity = length < 4 ? 4 : length;
    Vector *v = allocate(sizeof(Vector), 0);
    v->type = type;
    v->length = length;
    v->capacity = capacity;
    v->cursor = -1;
    v->items = NULL;
    push_root(pointer_word(v));
    Word *items = allocate(8 * capacity, FLAG_RAW);
    pop_roots(1);
    v->items = items;
    for (uint64_t i = 0; i < length; i++) v->items[i] = NULL_WORD;
    return pointer_word(v);
}

// ---------------------------------------------------------------- numbers
// The algorithms of src/hulk_backend/math.rs; keep them in sync.

// floor() is exact, as Rust's f64::floor.
static double hulk_floor(double x) { return floor(x); }

static double trunc_(double x) { return x < 0 ? -hulk_floor(-x) : hulk_floor(x); }

static int is_integer(double x) { return x == x && x - x == 0 && hulk_floor(x) == x; }

double rt_mod(double x, double y) { return x - trunc_(x / y) * y; }

static double hulk_exp(double x) {
    if (x != x) return x;
    if (709.782712893384 < x) return 1.0 / 0.0;
    if (x < -745.2) return 0.0;
    double k = hulk_floor(x * 1.4426950408889634 + 0.5);
    int steps = (int)trunc_(k);
    double r = x - k * 0.6931471803691238;
    r = r - k * 1.9082149292705877e-10;
    double p = 1.0;
    double n = 20.0;
    for (;;) {
        p = 1.0 + r * p / n;
        n -= 1.0;
        if (n < 1.0) break;
    }
    double factor = steps >= 0 ? 2.0 : 0.5;
    if (steps < 0) steps = -steps;
    for (int i = 0; i < steps; i++) p *= factor;
    return p;
}

static double hulk_ln(double x) {
    if (x != x || x < 0.0) return word_number(CANONICAL_NAN);
    if (x == 0.0) return -1.0 / 0.0;
    if (x - x != 0) return x;
    double m = x;
    int k = 0;
    while (2.0 <= m) {
        m *= 0.5;
        k += 1;
    }
    while (m < 1.0) {
        m *= 2.0;
        k -= 1;
    }
    if (1.4142135623730951 < m) {
        m *= 0.5;
        k += 1;
    }
    double s = (m - 1.0) / (m + 1.0);
    double s2 = s * s;
    double n = 41.0;
    double p = 1.0 / n;
    for (;;) {
        n -= 2.0;
        p *= s2;
        p += 1.0 / n;
        if (!(1.0 < n)) break;
    }
    p *= s;
    p += p;
    return p + (double)k * 0.6931471805599453;
}

double rt_pow(double x, double y) {
    if (!is_integer(y) || 2147483647.0 < (y < 0 ? -y : y)) return hulk_exp(hulk_ln(x) * y);
    int32_t n = (int32_t)trunc_(y);
    int negative = n < 0;
    if (negative) n = -n;
    double result = 1.0;
    double base = x;
    while (n != 0) {
        if (n & 1) result *= base;
        base *= base;
        n = (int32_t)((uint32_t)n >> 1);
    }
    return negative ? 1.0 / result : result;
}

static double reduce_angle(double x) {
    double k = hulk_floor(x * 0.15915494309189535 + 0.5);
    double r = x - k * 6.283185307179586;
    return r - k * 2.4492935982947064e-16;
}

static double sin_series(double r) {
    double r2 = r * r;
    double p = 1.0;
    double k = 40.0;
    for (;;) {
        double d = (k + 1.0) * k;
        p = 1.0 - r2 * p / d;
        k -= 2.0;
        if (k < 1.0) break;
    }
    return p * r;
}

static double cos_series(double r) {
    double r2 = r * r;
    double p = 1.0;
    double k = 40.0;
    for (;;) {
        double d = (k - 1.0) * k;
        p = 1.0 - r2 * p / d;
        k -= 2.0;
        if (k < 1.0) break;
    }
    return p;
}

static double hulk_sin(double x) {
    double r = reduce_angle(x);
    if (1.5707963267948966 < r) r = 3.141592653589793 - r;
    else if (r < -1.5707963267948966) r = -3.141592653589793 - r;
    return sin_series(r);
}

static double hulk_cos(double x) {
    double r = reduce_angle(x);
    if (r < 0) r = -r;
    if (1.5707963267948966 < r) return -cos_series(3.141592653589793 - r);
    return cos_series(r);
}

// Up to 15 significant digits, like hulk_backend::format_number.
static String *format_number(double n) {
    char text[64];
    if (n != n) return string_from("NaN", 3);
    if (n - n != 0) return n > 0 ? string_from("inf", 3) : string_from("-inf", 4);
    double magnitude = n < 0 ? -n : n;
    if (hulk_floor(n) == n && magnitude < 1e15) {
        int length = snprintf(text, sizeof text, "%lld", (long long)n);
        return string_from(text, (uint64_t)length);
    }

    // significant_digits: y in [1, 10), m = round(y 1e14)
    int e = 0;
    double y = magnitude;
    while (10.0 <= y) {
        y /= 10.0;
        e += 1;
    }
    while (y < 1.0) {
        y *= 10.0;
        e -= 1;
    }
    double m = hulk_floor(y * 1e14 + 0.5);
    if (1e15 <= m) {
        m = hulk_floor(m / 10.0 + 0.5);
        e += 1;
    }
    char digits[32];
    int count = snprintf(digits, sizeof digits, "%lld", (long long)m);
    while (count > 1 && digits[count - 1] == '0') count--;

    char *out = text;
    if (n < 0) *out++ = '-';
    if (e >= -5 && e < 15) {
        if (e >= 0) {
            int point = e + 1;
            for (int i = 0; i < point; i++) *out++ = i < count ? digits[i] : '0';
            if (count > point) {
                *out++ = '.';
                for (int i = point; i < count; i++) *out++ = digits[i];
            }
        } else {
            *out++ = '0';
            *out++ = '.';
            for (int i = 0; i < -e - 1; i++) *out++ = '0';
            for (int i = 0; i < count; i++) *out++ = digits[i];
        }
    } else {
        *out++ = digits[0];
        if (count > 1) {
            *out++ = '.';
            for (int i = 1; i < count; i++) *out++ = digits[i];
        }
        out += sprintf(out, "e%c%02d", e < 0 ? '-' : '+', e < 0 ? -e : e);
    }
    return string_from(text, (uint64_t)(out - text));
}

// ---------------------------------------------------------------- values

// The address of a method in the dynamic type of the receiver. null only has
// the methods of Object, whose ids are 0 to 2.
void *rt_dispatch(Word receiver, uint64_t method) {
    if (is_null(receiver) && method > 2) null_error();
    void *code = type_of(receiver)->vtable[method];
    if (!code) {
        fail("Method %s is not defined in %s", rt_method_names[method], type_name(receiver));
    }
    return code;
}

static int same(Word a, Word b) {
    if (is_number(a) && is_number(b)) return word_number(a) == word_number(b);
    if (is_pointer(a) && is_pointer(b) && kind_of(a) == KIND_STRING && kind_of(b) == KIND_STRING) {
        String *x = word_pointer(a), *y = word_pointer(b);
        return x->length == y->length && memcmp(x->bytes, y->bytes, x->length) == 0;
    }
    return a == b;
}

uint64_t rt_same(Word a, Word b) { return (uint64_t)same(a, b); }

uint64_t rt_conforms(Word w, int64_t target) {
    if (is_null(w)) return 0;
    if (target == (int64_t)ht_Object.id) return 1;
    Type *type = type_of(w);
    if ((int64_t)type->id == target) return 1;
    for (const int64_t *c = type->conforms; *c != -1; c++) {
        if (*c == target) return 1;
    }
    return 0;
}

void rt_cast(Word w, int64_t target, const char *target_name) {
    if (rt_conforms(w, target)) return;
    fail("Cannot cast %s to %s", type_name(w), target_name);
}

static String *to_string(Word w);

static String *vector_to_string(Vector *v) {
    push_root(pointer_word(v));
    String *text = string_from("[", 1);
    push_root(pointer_word(text));
    for (uint64_t i = 0; i < v->length; i++) {
        if (i > 0) {
            text = concat(text, string_from(", ", 2));
            roots[root_count - 1] = pointer_word(text);
        }
        String *item = to_string(v->items[i]);
        text = concat(text, item);
        roots[root_count - 1] = pointer_word(text);
    }
    text = concat(text, string_from("]", 1));
    pop_roots(2);
    return text;
}

// The text of a word, using the toString() of objects.
static String *to_string(Word w) {
    if (is_number(w)) return format_number(word_number(w));
    if (is_boolean(w)) return (w & 1) ? string_from("true", 4) : string_from("false", 5);
    if (is_null(w)) return string_from("null", 4);
    uint64_t kind = kind_of(w);
    if (kind == KIND_STRING) return word_pointer(w);
    if (kind == KIND_VECTOR) return vector_to_string(word_pointer(w));
    Word text = rt_call1(rt_dispatch(w, 0), w);
    return to_string(text);
}

void rt_print(Word w) {
    String *text = to_string(w);
    fwrite(text->bytes, 1, text->length, stdout);
    fputc('\n', stdout);
}

// ---------------------------------------------------------------- vectors

static Vector *vector_of(Word w) {
    if (is_pointer(w) && kind_of(w) == KIND_VECTOR) return word_pointer(w);
    if (is_null(w)) null_error();
    fail("Cannot index %s", type_name(w));
    return NULL;
}

// The address of a valid element.
Word *rt_index(Word vector, Word index) {
    Vector *v = vector_of(vector);
    if (!is_number(index)) rt_not_number(index);
    double n = word_number(index);
    if (!is_integer(n)) {
        String *text = format_number(n);
        fail("Index must be an integer, got %s", text->bytes);
    }
    if (n < 0 || n >= (double)v->length) {
        String *text = format_number(n);
        fail("Index %s out of range for vector of size %llu", text->bytes, (unsigned long long)v->length);
    }
    return &v->items[(uint64_t)n];
}

Word rt_length(Word vector) { return number_word((double)vector_of(vector)->length); }

// ---------------------------------------------------------------- natives
// The natives of the CIL; the generated thunks call them with the C ABI.

Word rt_native_object_to_string(Word self) {
    if (is_pointer(self) && kind_of(self) == KIND_FUNCTION) return pointer_word(string_from("<function>", 10));
    if (is_pointer(self) && kind_of(self) == KIND_OBJECT) {
        const char *name = type_of(self)->name;
        return pointer_word(string_from(name, strlen(name)));
    }
    return pointer_word(to_string(self));
}

Word rt_native_object_hash(Word self) {
    if (is_number(self)) return self;
    if (is_boolean(self)) return number_word((double)(self & 1));
    if (is_null(self)) return number_word(0);
    if (kind_of(self) == KIND_STRING) {
        String *s = word_pointer(self);
        uint32_t h = 0x811c9dc5;
        for (uint64_t i = 0; i < s->length; i++) {
            h ^= (uint8_t)s->bytes[i];
            h *= 0x01000193;
        }
        return number_word((double)h);
    }
    return number_word((double)(uint64_t)word_pointer(self));
}

Word rt_native_object_equals(Word self, Word other) { return boolean_word(same(self, other)); }

Word rt_native_string_size(Word self) {
    String *s = word_pointer(self);
    uint64_t count = 0;
    for (uint64_t i = 0; i < s->length; i++) {
        if (((uint8_t)s->bytes[i] & 0xC0) != 0x80) count++;
    }
    return number_word((double)count);
}

Word rt_native_vector_size(Word self) { return rt_length(self); }

Word rt_native_vector_next(Word self) {
    Vector *v = vector_of(self);
    int64_t size = (int64_t)v->length;
    v->cursor = v->cursor + 1 < size ? v->cursor + 1 : size;
    return boolean_word(v->cursor < size);
}

Word rt_native_vector_current(Word self) {
    Vector *v = vector_of(self);
    return *rt_index(self, number_word((double)v->cursor));
}

Word rt_native_vector_get_index(Word self, Word index) { return *rt_index(self, index); }

static double number_arg(Word w) {
    if (!is_number(w)) rt_not_number(w);
    return word_number(w);
}

Word rt_native_sqrt(Word x) {
    double n = number_arg(x);
    return number_word(__builtin_sqrt(n));
}
Word rt_native_sin(Word x) { return number_word(hulk_sin(number_arg(x))); }
Word rt_native_cos(Word x) { return number_word(hulk_cos(number_arg(x))); }
Word rt_native_exp(Word x) { return number_word(hulk_exp(number_arg(x))); }

Word rt_native_log(Word base, Word x) {
    double b = number_arg(base);
    double n = number_arg(x);
    return number_word(hulk_ln(n) / hulk_ln(b));
}

Word rt_native_rand(void) {
    rand_seed ^= rand_seed << 13;
    rand_seed ^= rand_seed >> 7;
    rand_seed ^= rand_seed << 17;
    return number_word((double)(rand_seed >> 11) / (double)(1ULL << 53));
}

static Word concat_words(Word a, Word b, int space) {
    String *left = to_string(a);
    push_root(pointer_word(left));
    String *right = to_string(b);
    push_root(pointer_word(right));
    if (space) {
        left = concat(left, string_from(" ", 1));
        roots[root_count - 2] = pointer_word(left);
    }
    String *s = concat(left, right);
    pop_roots(2);
    return pointer_word(s);
}

Word rt_native_concat(Word a, Word b) { return concat_words(a, b, 0); }
Word rt_native_concat_space(Word a, Word b) { return concat_words(a, b, 1); }

Word rt_native_is_vector(Word x) { return boolean_word(is_pointer(x) && kind_of(x) == KIND_VECTOR); }

Word rt_native_push(Word vector, Word value) {
    Vector *v = word_pointer(vector);
    if (v->length == v->capacity) {
        push_root(vector);
        push_root(value);
        Word *items = allocate(16 * v->capacity, FLAG_RAW);
        pop_roots(2);
        memcpy(items, v->items, 8 * v->length);
        v->items = items;
        v->capacity *= 2;
    }
    v->items[v->length++] = value;
    return NULL_WORD;
}

// ---------------------------------------------------------------- main

int main(void) {
    volatile char base;
    stack_base = (char *)&base;

    uint64_t size = (rt_heap_size + 7) & ~7ULL;
    heap_start = malloc(size);
    bitmap = calloc(size / 64 + 1, 1);
    if (!heap_start || !bitmap) error("Out of memory");
    heap_top = heap_start;
    heap_end = heap_start + size;
    min_threshold = size / 4 < (1 << 20) ? size / 4 : (1 << 20);
    threshold = min_threshold;
    rand_seed = (uint64_t)time(NULL) | 1;

    // Where the output of the program starts, for the backend.
    if (!rt_source) printf("@@HULK_START@@");
    h__Sentry();
    fflush(stdout);
    return 0;
}
