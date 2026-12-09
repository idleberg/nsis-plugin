//! The over-aligned path of `NsisAllocator`, which no plug-in in the smoke
//! installer exercises and host tests never compile.
//!
//! Build without `mem-intrinsics`: this binary links `std` and the C runtime,
//! which already define `memcpy` and friends.

#![cfg(target_os = "windows")]

use core::alloc::{GlobalAlloc, Layout};
use core::ffi::c_void;

use nsis_plugin::rt::NsisAllocator;

#[link(name = "kernel32")]
unsafe extern "system" {
	fn GetProcessHeap() -> *mut c_void;
	fn HeapValidate(heap: *mut c_void, flags: u32, mem: *const c_void) -> i32;
}

/// Above `NATIVE_ALIGN` on both pointer widths, so the header path is taken.
const ALIGN: usize = 64;

fn heap_is_valid() -> bool {
	// SAFETY: `GetProcessHeap` has no preconditions; a null `mem` asks
	// `HeapValidate` to walk the whole heap.
	unsafe { HeapValidate(GetProcessHeap(), 0, core::ptr::null()) != 0 }
}

#[test]
fn over_aligned_alloc_realloc_dealloc() {
	let alloc = NsisAllocator;
	let small = Layout::from_size_align(100, ALIGN).unwrap();
	let large = Layout::from_size_align(1000, ALIGN).unwrap();

	// SAFETY: both layouts have non-zero size; every pointer below is checked
	// for null before use, used within its layout's size, and freed with the
	// layout it was allocated or reallocated with.
	unsafe {
		let p = alloc.alloc(small);
		assert!(!p.is_null());
		assert_eq!(p as usize % ALIGN, 0);
		for i in 0..small.size() {
			p.add(i).write(i as u8);
		}

		let grown = alloc.realloc(p, small, large.size());
		assert!(!grown.is_null());
		assert_eq!(grown as usize % ALIGN, 0);
		for i in 0..small.size() {
			assert_eq!(grown.add(i).read(), i as u8);
		}
		// Dirty the whole block: an undersized one fails `HeapValidate`, and
		// the freed garbage is what `alloc_zeroed` most likely gets back.
		grown.write_bytes(0xAA, large.size());
		alloc.dealloc(grown, large);

		let zeroed = alloc.alloc_zeroed(large);
		assert!(!zeroed.is_null());
		assert_eq!(zeroed as usize % ALIGN, 0);
		assert!((0..large.size()).all(|i| zeroed.add(i).read() == 0));
		alloc.dealloc(zeroed, large);
	}

	assert!(heap_is_valid());
}
