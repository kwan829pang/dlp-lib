use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};

use dlp_logic::{DlpConfig, Engine};

struct CountingAlloc;

static ALLOCS: AtomicUsize = AtomicUsize::new(0);

unsafe impl GlobalAlloc for CountingAlloc {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::SeqCst);
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::SeqCst);
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[global_allocator]
static GLOBAL: CountingAlloc = CountingAlloc;

fn engine(n: usize, mask: u16) -> Engine {
    let owned: Vec<String> = (0..n).map(|i| format!("alloc-key-{i}")).collect();
    let refs: Vec<&str> = owned.iter().map(String::as_str).collect();
    let config = DlpConfig::new(&refs, mask).expect("config");
    Engine::new(&config).expect("engine")
}

fn mixed_mask(n: usize) -> u16 {
    (0..n).fold(0u16, |acc, i| if i % 2 == 1 { acc | (1 << i) } else { acc })
}

fn count_obfuscate_allocs(engine: &mut Engine, payload: &[u8]) -> usize {
    let _ = engine.obfuscate(payload).expect("warmup obfuscate");
    let before = ALLOCS.load(Ordering::SeqCst);
    let _ = engine.obfuscate(payload).expect("steady obfuscate");
    ALLOCS.load(Ordering::SeqCst) - before
}

#[test]
fn cascade_allocs_do_not_grow_with_level_count() {
    let payload = vec![b'A'; 64 * 1024];
    let mut n6 = engine(6, mixed_mask(6));
    let mut n12 = engine(12, mixed_mask(12));

    let a6 = count_obfuscate_allocs(&mut n6, &payload);
    let a12 = count_obfuscate_allocs(&mut n12, &payload);

    assert_eq!(
        a6, a12,
        "per-call allocations must not grow with cascade depth (N=6:{a6}, N=12:{a12})"
    );
    assert!(
        a6 <= 2,
        "steady-state obfuscate should only allocate the returned buffer, got {a6}"
    );

    let (c6a, c6b) = n6.workspace_capacity();
    let (c12a, c12b) = n12.workspace_capacity();
    assert!(c6a >= payload.len() && c6b >= payload.len());
    assert_eq!(c6a, c12a);
    assert_eq!(c6b, c12b);
}
