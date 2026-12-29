//! General-use WASM C ABI for `dlp_logic`.
//!
//! Hosts instantiate the module and call the exported functions. No JS glue,
//! WASI, or host imports are required.

use std::alloc::{alloc, dealloc, Layout};
use std::cell::RefCell;
use std::ptr;
use std::sync::atomic::{compiler_fence, Ordering};

use dlp_logic::{DlpConfig, Engine};

const OK: i32 = 0;
const ERR: i32 = 1;
/// Maximum accepted `config_len`, `in_len`, and `dlp_alloc` size (`16 MiB`).
pub const MAX_IO_LEN: usize = 16 * 1024 * 1024;
/// Maximum live engine handles in one module instance.
pub const MAX_LIVE_ENGINES: usize = 64;

struct Slot {
    engine: Engine,
}

struct WasmState {
    engines: Vec<Option<Slot>>,
    last_error: Box<[u8]>,
}

impl WasmState {
    fn new() -> Self {
        Self {
            engines: Vec::new(),
            last_error: Box::from([]),
        }
    }

    fn set_error(&mut self, message: impl AsRef<str>) {
        self.last_error = message.as_ref().as_bytes().to_vec().into_boxed_slice();
    }

    fn live_engines(&self) -> usize {
        self.engines.iter().filter(|slot| slot.is_some()).count()
    }
}

thread_local! {
    static STATE: RefCell<WasmState> = RefCell::new(WasmState::new());
}

fn with_state<R>(f: impl FnOnce(&mut WasmState) -> R) -> R {
    STATE.with(|state| f(&mut state.borrow_mut()))
}

fn layout_for(len: usize) -> Option<Layout> {
    Layout::from_size_align(len.max(1), 1).ok()
}

fn over_cap(len: usize) -> bool {
    len > MAX_IO_LEN
}

fn wipe_bytes(buf: &mut [u8]) {
    buf.fill(0);
    if let Some(first) = buf.first_mut() {
        unsafe {
            ptr::write_volatile(first, 0);
        }
    }
    if let Some(last) = buf.last_mut() {
        unsafe {
            ptr::write_volatile(last, 0);
        }
    }
    compiler_fence(Ordering::SeqCst);
}

fn range_in_memory(ptr: *const u8, len: usize) -> bool {
    if len == 0 {
        return true;
    }
    if ptr.is_null() {
        return false;
    }
    #[cfg(target_arch = "wasm32")]
    {
        let start = ptr as usize;
        let Some(end) = start.checked_add(len) else {
            return false;
        };
        let memory_len = core::arch::wasm32::memory_size(0).saturating_mul(65536);
        end <= memory_len
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        true
    }
}

/// Allocates `len` bytes in WASM linear memory.
///
/// # Safety
///
/// The returned pointer must be released with [`dlp_free`] using the same `len`.
#[no_mangle]
pub unsafe extern "C" fn dlp_alloc(len: usize) -> *mut u8 {
    if over_cap(len) {
        return ptr::null_mut();
    }
    match layout_for(len) {
        Some(layout) => unsafe { alloc(layout) },
        None => ptr::null_mut(),
    }
}

/// Releases a buffer previously returned by [`dlp_alloc`] or an obfuscate call.
///
/// # Safety
///
/// `ptr` must come from this module and `len` must match the original size.
#[no_mangle]
pub unsafe extern "C" fn dlp_free(ptr: *mut u8, len: usize) {
    if ptr.is_null() {
        return;
    }
    if over_cap(len) || !range_in_memory(ptr, len) {
        return;
    }
    if let Some(layout) = layout_for(len) {
        unsafe {
            wipe_bytes(std::slice::from_raw_parts_mut(ptr, len));
            dealloc(ptr, layout);
        }
    }
}

/// Creates an engine from config text bytes. Returns `0` on failure.
///
/// # Safety
///
/// `config_ptr` must reference `config_len` readable bytes.
#[no_mangle]
pub unsafe extern "C" fn dlp_engine_new(config_ptr: *const u8, config_len: usize) -> u32 {
    with_state(|state| {
        if state.live_engines() >= MAX_LIVE_ENGINES {
            state.set_error("engine handle cap exceeded");
            return 0;
        }
        if over_cap(config_len) {
            state.set_error("config length exceeds cap");
            return 0;
        }
        if config_ptr.is_null() {
            state.set_error("config pointer is null");
            return 0;
        }
        if !range_in_memory(config_ptr, config_len) {
            state.set_error("config pointer is out of range");
            return 0;
        }
        let bytes = unsafe { std::slice::from_raw_parts(config_ptr, config_len) };
        let text = match std::str::from_utf8(bytes) {
            Ok(text) => text,
            Err(_) => {
                state.set_error("config text is not valid UTF-8");
                return 0;
            }
        };
        let config = match DlpConfig::parse(text) {
            Ok(config) => config,
            Err(err) => {
                state.set_error(err.to_string());
                return 0;
            }
        };
        let engine = match Engine::new(&config) {
            Ok(engine) => engine,
            Err(err) => {
                state.set_error(err.to_string());
                return 0;
            }
        };
        if let Some((index, slot)) = state
            .engines
            .iter_mut()
            .enumerate()
            .find(|(_, slot)| slot.is_none())
        {
            *slot = Some(Slot { engine });
            return (index as u32) + 1;
        }
        state.engines.push(Some(Slot { engine }));
        state.engines.len() as u32
    })
}

/// Drops an engine handle and wipes its tables and workspace.
#[no_mangle]
pub extern "C" fn dlp_engine_free(handle: u32) {
    with_state(|state| {
        if handle == 0 {
            return;
        }
        let index = (handle - 1) as usize;
        if let Some(slot) = state.engines.get_mut(index) {
            *slot = None;
        }
    });
}

/// Obfuscates `in_len` bytes. Writes output pointer and length on success.
///
/// # Safety
///
/// Input and output pointer arguments must be valid WASM memory addresses.
#[no_mangle]
pub unsafe extern "C" fn dlp_obfuscate(
    handle: u32,
    in_ptr: *const u8,
    in_len: usize,
    out_ptr_ptr: *mut *mut u8,
    out_len_ptr: *mut usize,
) -> i32 {
    unsafe { transform(handle, in_ptr, in_len, out_ptr_ptr, out_len_ptr, true) }
}

/// Deobfuscates `in_len` bytes. Writes output pointer and length on success.
///
/// # Safety
///
/// Input and output pointer arguments must be valid WASM memory addresses.
#[no_mangle]
pub unsafe extern "C" fn dlp_deobfuscate(
    handle: u32,
    in_ptr: *const u8,
    in_len: usize,
    out_ptr_ptr: *mut *mut u8,
    out_len_ptr: *mut usize,
) -> i32 {
    unsafe { transform(handle, in_ptr, in_len, out_ptr_ptr, out_len_ptr, false) }
}

unsafe fn transform(
    handle: u32,
    in_ptr: *const u8,
    in_len: usize,
    out_ptr_ptr: *mut *mut u8,
    out_len_ptr: *mut usize,
    encode: bool,
) -> i32 {
    with_state(|state| {
        if out_ptr_ptr.is_null() || out_len_ptr.is_null() {
            state.set_error("output pointer is null");
            return ERR;
        }
        if !range_in_memory(out_ptr_ptr as *const u8, std::mem::size_of::<*mut u8>())
            || !range_in_memory(out_len_ptr as *const u8, std::mem::size_of::<usize>())
        {
            state.set_error("output pointer is out of range");
            return ERR;
        }
        if over_cap(in_len) {
            state.set_error("input length exceeds cap");
            return ERR;
        }
        if in_len > 0 && in_ptr.is_null() {
            state.set_error("input pointer is null");
            return ERR;
        }
        if !range_in_memory(in_ptr, in_len) {
            state.set_error("input pointer is out of range");
            return ERR;
        }
        if handle == 0 {
            state.set_error("invalid engine handle");
            return ERR;
        }
        let index = (handle - 1) as usize;
        let input = if in_len == 0 {
            &[]
        } else {
            unsafe { std::slice::from_raw_parts(in_ptr, in_len) }
        };
        let output = match state.engines.get_mut(index).and_then(Option::as_mut) {
            Some(slot) => {
                let result = if encode {
                    slot.engine.obfuscate(input)
                } else {
                    slot.engine.deobfuscate(input)
                };
                match result {
                    Ok(output) => output,
                    Err(err) => {
                        state.set_error(err.to_string());
                        return ERR;
                    }
                }
            }
            None => {
                state.set_error("engine handle is not loaded");
                return ERR;
            }
        };
        let out_len = output.len();
        let out_ptr = unsafe { dlp_alloc(out_len) };
        if out_ptr.is_null() {
            state.set_error("failed to allocate output buffer");
            return ERR;
        }
        if out_len > 0 {
            unsafe { ptr::copy_nonoverlapping(output.as_ptr(), out_ptr, out_len) };
        }
        unsafe {
            *out_ptr_ptr = out_ptr;
            *out_len_ptr = out_len;
        }
        OK
    })
}

/// Pointer to the last error message bytes.
///
/// The pointer stays valid until the next ABI call that records an error.
/// Hosts must copy the bytes immediately.
#[no_mangle]
pub extern "C" fn dlp_last_error_ptr() -> *const u8 {
    with_state(|state| {
        if state.last_error.is_empty() {
            ptr::null()
        } else {
            state.last_error.as_ptr()
        }
    })
}

/// Length of the last error message in bytes.
#[no_mangle]
pub extern "C" fn dlp_last_error_len() -> usize {
    with_state(|state| state.last_error.len())
}
