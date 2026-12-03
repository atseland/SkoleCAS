//! KJ-17: å regne ut et vanlig uttrykk med en bundet variabel skal ikke allokere; det skjer
//! tusenvis av ganger per graf.

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};

use skolecas_expr::{BindVar, EmptyEnv, eval_f64, parse};

struct Counting;

static ALLOCATIONS: AtomicUsize = AtomicUsize::new(0);

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCATIONS.fetch_add(1, Ordering::Relaxed);
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        unsafe { System.dealloc(pointer, layout) }
    }
}

#[global_allocator]
static GLOBAL: Counting = Counting;

#[test]
fn plotting_does_not_allocate() {
    let e = parse("sin(x) + cos(x) + sqrt(abs(x)) + exp(-x*x) + max(x, 1, -x)").unwrap();
    let before = ALLOCATIONS.load(Ordering::Relaxed);
    let mut total = 0.0;
    for i in 0..1000 {
        let env = BindVar { name: "x", value: f64::from(i) * 0.01, parent: &EmptyEnv };
        total += eval_f64(&e, &env).unwrap();
    }
    let used = ALLOCATIONS.load(Ordering::Relaxed) - before;
    assert!(total.is_finite());
    // Testrammeverket kan allokere i andre tråder; langt under én per utregning er godt nok.
    assert!(used < 100, "{used} allokeringer på 1000 utregninger");
}
