use crate::bytecode::Nav;
use crate::core::{NodeClass, SkipClass};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GapClass {
    Any,
    AnonymousAndExtras,
    ExtrasOnly,
    Exact,
}

impl GapClass {
    pub(crate) fn skip_class(self) -> SkipClass {
        match self {
            Self::Any => SkipClass::Any,
            Self::AnonymousAndExtras => SkipClass::Trivia,
            Self::ExtrasOnly => SkipClass::Extras,
            Self::Exact => SkipClass::Exact,
        }
    }

    pub(crate) fn admits(self, node: NodeClass) -> bool {
        self.skip_class().admits(|| node)
    }

    fn permissiveness(self) -> u8 {
        match self {
            Self::Exact => 0,
            Self::ExtrasOnly => 1,
            Self::AnonymousAndExtras => 2,
            Self::Any => 3,
        }
    }

    pub fn tighten(self, other: Self) -> Self {
        if self.permissiveness() <= other.permissiveness() {
            self
        } else {
            other
        }
    }

    pub fn from_nav(nav: Nav) -> Option<Self> {
        let class = match nav {
            Nav::Next | Nav::Down | Nav::Up(_) => Self::Any,
            Nav::NextSkip | Nav::DownSkip | Nav::UpSkipTrivia(_) => Self::AnonymousAndExtras,
            Nav::NextSkipExtras | Nav::DownSkipExtras | Nav::UpSkipExtras(_) => Self::ExtrasOnly,
            Nav::NextExact | Nav::DownExact | Nav::UpExact(_) => Self::Exact,
            Nav::Epsilon
            | Nav::Stay
            | Nav::StayExact
            | Nav::ChildlessSkipTrivia
            | Nav::ChildlessSkipExtras
            | Nav::ChildlessExact => return None,
        };
        Some(class)
    }
}
