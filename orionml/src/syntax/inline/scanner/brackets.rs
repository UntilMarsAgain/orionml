//! Link, image and wiki-link scanning.

use super::super::links;
use super::super::util::scan_wikilink;
use super::Scanner;

impl Scanner<'_> {
    // ---- links / images / internal links ----------------------------

    pub(super) fn scan_bracket(&mut self, rest: &str) {
        // `[[…]]` has priority over an ordinary `[` link.
        if self.allow_links
            && rest.starts_with("[[")
            && let Some((fragment, used)) =
                scan_wikilink(rest, self.placeholders.then_some(self.scope))
        {
            self.push_fragment(fragment);
            self.pos += used;
            return;
        }
        if self.allow_links
            && let Some((fragment, used)) =
                links::try_inline_link(rest, self.scope, self.placeholders)
        {
            self.push_fragment(fragment);
            self.pos += used;
            return;
        }
        if self.allow_links
            && let Some((label, used)) = crate::syntax::footnote::parse_reference(rest)
        {
            self.push_node(crate::syntax::ast::Node::FootnoteRef { label });
            self.pos += used;
            return;
        }
        let preceded_by_bracket = self
            .text
            .as_bytes()
            .get(self.pos.wrapping_sub(1))
            .is_some_and(|byte| *byte == b'[');
        if self.allow_links
            && !preceded_by_bracket
            && let Some((fragment, used)) =
                links::try_reference_link(rest, self.scope, self.placeholders)
        {
            self.push_fragment(fragment);
            self.pos += used;
            return;
        }
        self.push_char('[');
        self.pos += 1;
    }

    pub(super) fn scan_bang(&mut self, rest: &str) {
        if rest.starts_with("![")
            && let Some((fragment, used)) = links::try_image(rest, self.scope, self.placeholders)
        {
            self.push_fragment(fragment);
            self.pos += used;
            return;
        }
        if let Some((fragment, used)) =
            links::try_reference_image(rest, self.scope, self.placeholders)
        {
            self.push_fragment(fragment);
            self.pos += used;
            return;
        }
        self.push_char('!');
        self.pos += 1;
    }
}
