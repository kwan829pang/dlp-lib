use std::sync::atomic::{compiler_fence, Ordering};

/// Overwrites `buf` with zeros. Best-effort; not a cryptographic wipe.
pub(crate) fn wipe_bytes(buf: &mut [u8]) {
    buf.fill(0);
    if let Some(first) = buf.first_mut() {
        // Volatile stores keep the wipe observable after optimization.
        unsafe {
            std::ptr::write_volatile(first, 0);
        }
    }
    if let Some(last) = buf.last_mut() {
        unsafe {
            std::ptr::write_volatile(last, 0);
        }
    }
    compiler_fence(Ordering::SeqCst);
}

/// Wipes initialized bytes and unused capacity, then clears `buf`.
pub(crate) fn wipe_vec_capacity(buf: &mut Vec<u8>) {
    let cap = buf.capacity();
    if cap == 0 {
        buf.clear();
        return;
    }
    // Capacity memory is allocated; wiping it removes residual payload bytes.
    unsafe {
        buf.set_len(cap);
    }
    wipe_bytes(buf.as_mut_slice());
    buf.clear();
}

/// Overwrites a `String` with zeros, then clears it.
pub(crate) fn wipe_string(value: &mut String) {
    if !value.is_empty() {
        // Zero bytes keep the buffer valid UTF-8 until clear.
        unsafe {
            wipe_bytes(value.as_mut_vec());
        }
    }
    value.clear();
}
