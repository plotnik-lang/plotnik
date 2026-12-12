use rowan::TextRange;

use crate::compiler::diagnostics::report::DiagnosticKind;
use crate::compiler::parse::Parser;
use crate::compiler::parse::cst::SyntaxKind;

impl<'q> Parser<'q, '_> {
    pub(crate) fn parse_wildcard(&mut self) {
        self.start_node(SyntaxKind::Wildcard);
        self.expect(SyntaxKind::Underscore, "'_' wildcard");
        self.finish_node();
    }

    pub(crate) fn parse_string_pattern(&mut self) {
        self.start_node(SyntaxKind::Str);
        self.parse_anonymous_kind();
        self.finish_node();
    }

    pub(crate) fn parse_anonymous_kind(&mut self) {
        let (span, content) = self.parse_quoted_string();
        if content.is_empty()
            && let Some(report) = self.report_at(DiagnosticKind::EmptyAnonymousNode, span)
        {
            report.emit();
        }
    }

    pub(crate) fn parse_quoted_string(&mut self) -> (TextRange, &'q str) {
        let start = self.current_span().start();
        let open_quote = self.current();
        self.bump();

        self.assert_current(SyntaxKind::StringContent);
        let content = self.current_text();
        self.bump();

        self.assert_current(open_quote);
        let end = self.current_span().end();
        self.bump();
        (TextRange::new(start, end), content)
    }

    pub(crate) fn parse_anchor(&mut self) {
        self.start_node(SyntaxKind::Anchor);
        if self.at(SyntaxKind::DotBang) {
            self.bump();
        } else {
            self.expect(SyntaxKind::Dot, "anchor");
        }
        self.finish_node();
    }
}
