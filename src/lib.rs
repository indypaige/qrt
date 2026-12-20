#![allow(non_local_definitions)]

use gc::{Finalize, Gc, Trace};
use std::ptr;
use std::slice;
use std::str;

#[derive(Trace, Finalize)]
struct HeapString {
    #[unsafe_ignore_trace]
    value: String,
}

impl HeapString {
    fn new(value: String) -> Self {
        Self { value }
    }
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct GcRef {
    pub index: u32,
    pub generation: u64,
}

struct Slot {
    generation: u64,
    value: Option<Gc<HeapString>>,
}

#[derive(Default)]
struct HandleTable {
    slots: Vec<Slot>,
    free: Vec<u32>,
}

impl HandleTable {
    fn insert(&mut self, value: Gc<HeapString>) -> GcRef {
        if let Some(index) = self.free.pop() {
            let slot = &mut self.slots[index as usize];
            slot.value = Some(value);

            GcRef {
                index,
                generation: slot.generation,
            }
        } else {
            let index = self.slots.len() as u32;

            self.slots.push(Slot {
                generation: 0,
                value: Some(value),
            });

            GcRef {
                index,
                generation: 0,
            }
        }
    }

    fn get(&self, reference: GcRef) -> Option<Gc<HeapString>> {
        let slot = self.slots.get(reference.index as usize)?;

        if slot.generation != reference.generation {
            return None;
        }

        slot.value.clone()
    }

    fn release(&mut self, reference: GcRef) -> bool {
        let Some(slot) = self.slots.get_mut(reference.index as usize) else {
            return false;
        };

        if slot.generation != reference.generation {
            return false;
        }

        if slot.value.take().is_none() {
            return false;
        }

        if let Some(next_generation) = slot.generation.checked_add(1) {
            slot.generation = next_generation;
            self.free.push(reference.index);
        }

        true
    }

    fn len(&self) -> usize {
        self.slots
            .iter()
            .filter(|slot| slot.value.is_some())
            .count()
    }
}

#[derive(Default)]
pub struct Runtime {
    handles: HandleTable,
}

impl Runtime {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn string_new(&mut self, value: String) -> GcRef {
        let value = Gc::new(HeapString::new(value));
        self.handles.insert(value)
    }

    pub fn string_get(&self, reference: GcRef) -> Option<String> {
        self.handles
            .get(reference)
            .map(|value| value.value.clone())
    }

    pub fn string_len(&self, reference: GcRef) -> Option<usize> {
        self.handles
            .get(reference)
            .map(|value| value.value.len())
    }

    pub fn clone_ref(&mut self, reference: GcRef) -> Option<GcRef> {
        let value = self.handles.get(reference)?;
        Some(self.handles.insert(value))
    }

    pub fn release(&mut self, reference: GcRef) -> bool {
        self.handles.release(reference)
    }

    pub fn object_count(&self) -> usize {
        self.handles.len()
    }
}

pub struct GcHeap {
    runtime: Runtime,
}

const OK: i32 = 0;
const INVALID_ARGUMENT: i32 = 1;
const INVALID_REFERENCE: i32 = 2;
const INVALID_UTF8: i32 = 3;
const BUFFER_TOO_SMALL: i32 = 4;

#[unsafe(no_mangle)]
pub extern "C" fn gc_heap_new() -> *mut GcHeap {
    Box::into_raw(Box::new(GcHeap {
        runtime: Runtime::new(),
    }))
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn gc_heap_free(heap: *mut GcHeap) {
    if !heap.is_null() {
        drop(unsafe { Box::from_raw(heap) });
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn gc_string_new(
    heap: *mut GcHeap,
    data: *const u8,
    len: usize,
    out: *mut GcRef,
) -> i32 {
    if heap.is_null() || out.is_null() {
        return INVALID_ARGUMENT;
    }

    if len != 0 && data.is_null() {
        return INVALID_ARGUMENT;
    }

    let bytes = if len == 0 {
        &[]
    } else {
        unsafe { slice::from_raw_parts(data, len) }
    };

    let value = match str::from_utf8(bytes) {
        Ok(value) => value.to_owned(),
        Err(_) => return INVALID_UTF8,
    };

    let heap = unsafe { &mut *heap };
    let reference = heap.runtime.string_new(value);

    unsafe {
        *out = reference;
    }

    OK
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn gc_string_len(
    heap: *mut GcHeap,
    reference: GcRef,
    out: *mut usize,
) -> i32 {
    if heap.is_null() || out.is_null() {
        return INVALID_ARGUMENT;
    }

    let heap = unsafe { &*heap };

    match heap.runtime.string_len(reference) {
        Some(len) => {
            unsafe { *out = len };
            OK
        }
        None => INVALID_REFERENCE,
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn gc_string_copy(
    heap: *mut GcHeap,
    reference: GcRef,
    buffer: *mut u8,
    capacity: usize,
    out_len: *mut usize,
) -> i32 {
    if heap.is_null() || out_len.is_null() {
        return INVALID_ARGUMENT;
    }

    let heap = unsafe { &*heap };

    let Some(value) = heap.runtime.string_get(reference) else {
        return INVALID_REFERENCE;
    };

    let bytes = value.as_bytes();

    unsafe {
        *out_len = bytes.len();
    }

    if capacity < bytes.len() {
        return BUFFER_TOO_SMALL;
    }

    if !bytes.is_empty() && buffer.is_null() {
        return INVALID_ARGUMENT;
    }

    if !bytes.is_empty() {
        unsafe {
            ptr::copy_nonoverlapping(
                bytes.as_ptr(),
                buffer,
                bytes.len(),
            );
        }
    }

    OK
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn gc_clone_ref(
    heap: *mut GcHeap,
    reference: GcRef,
    out: *mut GcRef,
) -> i32 {
    if heap.is_null() || out.is_null() {
        return INVALID_ARGUMENT;
    }

    let heap = unsafe { &mut *heap };

    match heap.runtime.clone_ref(reference) {
        Some(clone) => {
            unsafe { *out = clone };
            OK
        }
        None => INVALID_REFERENCE,
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn gc_release(
    heap: *mut GcHeap,
    reference: *const GcRef,
) -> i32 {
    if heap.is_null() {
        return INVALID_ARGUMENT;
    }

    let reference = unsafe { *reference };
    let heap = unsafe { &mut *heap };

    if heap.runtime.release(reference) {
        OK
    } else {
        INVALID_REFERENCE
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn print_string(
    heap: *mut GcHeap,
    reference: *const GcRef,
) -> i32 {
    if heap.is_null() {
        return INVALID_ARGUMENT;
    }

    let reference = unsafe { *reference };
    let heap = unsafe { &*heap };

    match heap.runtime.string_get(reference) {
        Some(value) => {
            print!("{value}");
            OK
        }
        None => INVALID_REFERENCE,
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn print_int(value: i64) {
    print!("{value}");
}

#[unsafe(no_mangle)]
pub extern "C" fn print_dec(value: f64) {
    print!("{value}");
}

#[unsafe(no_mangle)]
pub extern "C" fn print_bin(value: i64) {
    print!("{value:b}");
}

#[unsafe(no_mangle)]
pub extern "C" fn plus_one(value: i64) -> i64 {
    value + 1
}
