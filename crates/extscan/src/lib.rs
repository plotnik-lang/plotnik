#![no_std]

mod cursor;
#[doc(hidden)]
pub mod ffi;

pub use cursor::Cursor;
#[doc(hidden)]
pub use postcard::experimental::max_size::MaxSize;
pub use postcard::heapless_v0_9::heapless::{String as BoundedString, Vec as BoundedVec};
#[doc(hidden)]
pub use serde;
#[doc(hidden)]
pub use tree_sitter_language::LanguageFn;

pub trait Scanner<Token>: Default + serde::Serialize + serde::de::DeserializeOwned {
    fn scan(&mut self, input: &mut Cursor<'_>, valid: Valid<'_, Token>) -> Option<Token>;
}

#[derive(Clone, Copy)]
pub struct Valid<'a, Token> {
    symbols: &'a [bool],
    names: &'a [&'a str],
    index: fn(Token) -> usize,
}

impl<Token> core::fmt::Debug for Valid<'_, Token> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        let enabled = self
            .names
            .iter()
            .zip(self.symbols)
            .filter_map(|(name, valid)| valid.then_some(name));
        f.debug_set().entries(enabled).finish()
    }
}

impl<Token> Valid<'_, Token> {
    pub fn has(&self, token: Token) -> bool {
        self.symbols[(self.index)(token)]
    }

    pub fn has_any(&self, tokens: impl IntoIterator<Item = Token>) -> bool {
        tokens.into_iter().any(|token| self.has(token))
    }

    pub fn recover_if(&self, expected: Token, unexpected: Token) -> Option<Token> {
        self.has(expected).then_some(unexpected)
    }
}

#[macro_export]
macro_rules! state {
    ($(#[$attr:meta])* $vis:vis struct $name:ident { $($field:ident: $ty:ty),* $(,)? }) => {
        $(#[$attr])*
        #[derive($crate::serde::Serialize, $crate::serde::Deserialize)]
        #[serde(crate = "plotnik_extscan::serde")]
        $vis struct $name { $($field: $ty),* }

        impl $crate::MaxSize for $name {
            const POSTCARD_MAX_SIZE: usize = 0 $(+ <$ty as $crate::MaxSize>::POSTCARD_MAX_SIZE)*;
        }
    };
    ($(#[$attr:meta])* $vis:vis enum $name:ident { $($variant:ident $(($($ty:ty),+))?),+ $(,)? }) => {
        $(#[$attr])*
        #[derive($crate::serde::Serialize, $crate::serde::Deserialize)]
        #[serde(crate = "plotnik_extscan::serde")]
        $vis enum $name { $($variant $(($($ty),+))?),+ }

        impl $crate::MaxSize for $name {
            const POSTCARD_MAX_SIZE: usize = $crate::ffi::enum_size(&[
                $(0 $($(+ <$ty as $crate::MaxSize>::POSTCARD_MAX_SIZE)+)?),+
            ]);
        }
    };
}

#[macro_export]
macro_rules! extscan {
    (struct $state:ident { $($field:ident: $ty:ty),* $(,)? }) => {
        $crate::state! { #[derive(Default)] struct $state { $($field: $ty),* } }

        mod external {
            include!(concat!(env!("OUT_DIR"), "/tokens.rs"));
        }
        pub use external::Token;

        pub const LANGUAGE: $crate::LanguageFn = {
            unsafe extern "C" {
                #[link_name = env!("PLOTNIK_LANGUAGE")]
                fn language() -> *const ();
            }
            unsafe { $crate::LanguageFn::from_raw(language) }
        };

        const _: () = {
            use $crate::ffi;
            use ::core::ffi::{c_uint, c_void};

            const MAX: usize = <$state as $crate::MaxSize>::POSTCARD_MAX_SIZE;
            assert!(MAX <= 1024, "scanner state exceeds Tree-sitter's 1024-byte snapshot limit");
            type Snapshot = ffi::Snapshot<MAX>;

            #[unsafe(export_name = concat!(env!("PLOTNIK_LANGUAGE"), "_external_scanner_create"))]
            extern "C" fn create() -> *mut c_void {
                Snapshot::create()
            }

            #[unsafe(export_name = concat!(env!("PLOTNIK_LANGUAGE"), "_external_scanner_destroy"))]
            unsafe extern "C" fn destroy(state: *mut c_void) {
                unsafe { Snapshot::destroy(state) }
            }

            #[unsafe(export_name = concat!(env!("PLOTNIK_LANGUAGE"), "_external_scanner_serialize"))]
            unsafe extern "C" fn serialize(state: *mut c_void, buffer: *mut u8) -> c_uint {
                unsafe { (*state.cast::<Snapshot>()).serialize(buffer) }
            }

            #[unsafe(export_name = concat!(env!("PLOTNIK_LANGUAGE"), "_external_scanner_deserialize"))]
            unsafe extern "C" fn deserialize(state: *mut c_void, buffer: *const u8, length: c_uint) {
                unsafe { (*state.cast::<Snapshot>()).deserialize(buffer, length) }
            }

            #[unsafe(export_name = concat!(env!("PLOTNIK_LANGUAGE"), "_external_scanner_scan"))]
            unsafe extern "C" fn scan(state: *mut c_void, lexer: *mut c_void, valid: *const bool) -> bool {
                unsafe {
                    (*state.cast::<Snapshot>()).scan::<$state, Token>(
                        lexer, valid, &external::NAMES, |token| token as usize,
                    )
                }
            }
        };
    };
}
