#ifndef QRT_H
#define QRT_H

#include <stddef.h>
#include <stdint.h>

typedef struct GcHeap GcHeap;

typedef struct {
    uint32_t index;
    uint64_t generation;
} GcRef;

enum {
    GC_OK = 0,
    GC_INVALID_ARGUMENT = 1,
    GC_INVALID_REFERENCE = 2,
    GC_INVALID_UTF8 = 3,
    GC_BUFFER_TOO_SMALL = 4
};

GcHeap *gc_heap_new(void);
void gc_heap_free(GcHeap *);

int32_t gc_string_new(GcHeap *, const uint8_t *data, size_t len, GcRef *out);
int32_t gc_string_len(GcHeap *, GcRef, size_t *out); 
int32_t gc_string_copy(GcHeap *, GcRef, uint8_t *buffer, size_t capacity, size_t *out_len);
int32_t gc_clone_ref(GcHeap *, GcRef, GcRef *);
int32_t gc_release(GcHeap *, GcRef);

int32_t print_string(GcHeap *, GcRef);
void print_int(int64_t);
void print_dec(double);
void print_bin(int64_t);

#endif
