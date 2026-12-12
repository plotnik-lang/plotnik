use super::printer::SyntaxDump;
use super::{ParsedQuery, Query};

impl ParsedQuery {
    pub fn dump_cst_with_trivia(&self, trivia: bool) -> String {
        self.dump_syntax(SyntaxDump::Cst { trivia })
    }

    pub fn dump_ast(&self) -> String {
        self.dump_syntax(SyntaxDump::Ast)
    }

    fn dump_syntax(&self, kind: SyntaxDump) -> String {
        let mut out = String::new();
        self.format_syntax(kind, &mut out)
            .expect("String write never fails");
        out
    }
}

impl Query {
    pub fn dump_cst(&self) -> String {
        self.dump_cst_with_trivia(false)
    }

    pub fn dump_cst_with_trivia(&self, trivia: bool) -> String {
        self.parsed.dump_cst_with_trivia(trivia)
    }

    pub fn dump_ast(&self) -> String {
        self.parsed.dump_ast()
    }

    pub fn dump_definitions(&self) -> String {
        let mut out = String::new();
        self.format_definitions(&mut out)
            .expect("String write never fails");
        out
    }
}
