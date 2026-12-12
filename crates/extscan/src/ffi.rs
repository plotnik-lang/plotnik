use core::ffi::{c_uint, c_void};

use crate::{BoundedVec, Cursor, Scanner, Valid};

unsafe extern "C" {
    fn malloc(size: usize) -> *mut c_void;
    fn free(state: *mut c_void);
}

pub const fn enum_size(payloads: &[usize]) -> usize {
    let mut max = 0;
    let mut index = 0usize;
    while index < payloads.len() {
        let tag_bytes = ((index | 1).ilog2() as usize + 1).div_ceil(7);
        let size = tag_bytes + payloads[index];
        if size > max {
            max = size;
        }
        index += 1;
    }
    max
}

pub struct Snapshot<const N: usize> {
    bytes: BoundedVec<u8, N>,
}

impl<const N: usize> Snapshot<N> {
    pub fn create() -> *mut c_void {
        let state = unsafe { malloc(size_of::<Self>()) };
        assert!(!state.is_null(), "failed to allocate scanner snapshot");
        unsafe {
            state.cast::<Self>().write(Self {
                bytes: BoundedVec::new(),
            })
        };
        state
    }

    pub unsafe fn destroy(state: *mut c_void) {
        unsafe {
            state.cast::<Self>().drop_in_place();
            free(state);
        }
    }

    pub unsafe fn serialize(&self, buffer: *mut u8) -> c_uint {
        unsafe {
            self.bytes
                .as_ptr()
                .copy_to_nonoverlapping(buffer, self.bytes.len())
        };
        self.bytes.len() as c_uint
    }

    pub unsafe fn deserialize(&mut self, buffer: *const u8, length: c_uint) {
        self.bytes.clear();
        if length == 0 {
            return;
        }
        let saved = unsafe { core::slice::from_raw_parts(buffer, length as usize) };
        self.bytes
            .extend_from_slice(saved)
            .expect("snapshot came from this scanner");
    }

    pub unsafe fn scan<S: Scanner<Token>, Token>(
        &mut self,
        lexer: *mut c_void,
        symbols: *const bool,
        names: &[&str],
        index: fn(Token) -> usize,
    ) -> bool {
        let mut scanner = if self.bytes.is_empty() {
            S::default()
        } else {
            postcard::from_bytes::<S>(&self.bytes).expect("snapshot came from this scanner")
        };
        let lexer = lexer.cast::<crate::cursor::Lexer>();
        let mut input = unsafe { Cursor::new(lexer) };
        let symbols = unsafe { core::slice::from_raw_parts(symbols, names.len()) };
        let valid = Valid {
            symbols,
            names,
            index,
        };
        let Some(token) = scanner.scan(&mut input, valid) else {
            return false;
        };
        self.bytes = postcard::heapless_v0_9::to_vec(&scanner)
            .expect("scanner state must serialize within its declared postcard bound");
        unsafe { (*lexer).result_symbol = index(token) as u16 };
        true
    }
}
