//! Instrument only this integration-test executable and the calling thread.
use demolab_core::{cartridge::*, decode};
use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
};

thread_local! {
    static CALLS:Cell<usize>=const {Cell::new(0)};
}
struct Counting;
#[global_allocator]
static ALLOC: Counting = Counting;

// SAFETY: every allocation and free is forwarded with the original layout
// and pointer. The const-initialized counter needs no heap storage.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        CALLS.with(|c| c.set(c.get().wrapping_add(1)));
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        CALLS.with(|c| c.set(c.get().wrapping_add(1)));
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[test]
fn prepared_pulls_do_not_request_or_free_heap_memory() {
    let mut rt = Runtime::new(Bank::compile(demo()).unwrap());
    let log: EventLog = decode(include_bytes!("../examples/relay-events.json")).unwrap();
    let mut block = [0; 2 * MAX_BLOCK];
    for size in [1, 64, 127, 128, 256, 317, 512, 1024, 4096] {
        rt.schedule(&log).unwrap();
        let before = CALLS.with(Cell::get);
        let mut remaining = log.frames as usize;
        while remaining > 0 {
            let n = remaining.min(size);
            rt.pull(&mut block[..2 * n]).unwrap();
            remaining -= n;
        }
        assert_eq!(before, CALLS.with(Cell::get), "block size {size}");
    }
}
