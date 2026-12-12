use core::marker::PhantomData;

#[repr(C)]
pub(crate) struct Lexer {
    pub lookahead: i32,
    pub result_symbol: u16,
    pub advance: unsafe extern "C" fn(*mut Self, bool),
    pub mark_end: unsafe extern "C" fn(*mut Self),
    pub get_column: unsafe extern "C" fn(*mut Self) -> u32,
    pub is_at_included_range_start: unsafe extern "C" fn(*const Self) -> bool,
    pub eof: unsafe extern "C" fn(*const Self) -> bool,
}

#[cfg(target_arch = "wasm32")]
const _: () = assert!(size_of::<Lexer>() == 28);

pub struct Cursor<'scan>(*mut Lexer, PhantomData<&'scan mut Lexer>);

impl<'scan> Cursor<'scan> {
    pub(crate) unsafe fn new(lexer: *mut Lexer) -> Self {
        Self(lexer, PhantomData)
    }

    pub fn peek(&self) -> Option<char> {
        if unsafe { ((*self.0).eof)(self.0) } {
            return None;
        }
        let lookahead = unsafe { (*self.0).lookahead };
        Some(char::from_u32(lookahead as u32).unwrap_or(char::REPLACEMENT_CHARACTER))
    }

    pub fn advance(&mut self) {
        unsafe { ((*self.0).advance)(self.0, false) }
    }

    pub fn eat(&mut self, ch: char) -> bool {
        if self.peek() != Some(ch) {
            return false;
        }
        self.advance();
        true
    }

    pub fn advance_while(&mut self, mut matches: impl FnMut(char) -> bool) {
        while self.peek().is_some_and(&mut matches) {
            self.advance();
        }
    }

    pub fn skip(&mut self) {
        unsafe { ((*self.0).advance)(self.0, true) }
    }

    pub fn skip_while(&mut self, mut matches: impl FnMut(char) -> bool) {
        while self.peek().is_some_and(&mut matches) {
            self.skip();
        }
    }

    pub fn mark_end(&mut self) {
        unsafe { ((*self.0).mark_end)(self.0) }
    }

    pub fn column(&mut self) -> u32 {
        unsafe { ((*self.0).get_column)(self.0) }
    }

    pub fn at_range_start(&self) -> bool {
        unsafe { ((*self.0).is_at_included_range_start)(self.0) }
    }
}
