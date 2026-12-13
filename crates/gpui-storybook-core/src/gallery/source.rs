use super::*;
use gpui_kit::{HighlightStyle, StyledText};

/// Token coloring for embedded Rust snippets. Ranges always use UTF-8 byte offsets.
pub(super) fn highlight(code: SharedString, cx: &App) -> StyledText {
    let mut ranges = Vec::new();
    let mut chars = code.char_indices().peekable();
    while let Some((start, c)) = chars.next() {
        let color = if c == '/' && chars.peek().is_some_and(|(_, c)| *c == '/') {
            for (_, c) in chars.by_ref() {
                if c == '\n' {
                    break;
                }
            }
            cx.theme().muted_foreground
        } else if c == '"' {
            let mut escaped = false;
            for (_, c) in chars.by_ref() {
                if c == '"' && !escaped {
                    break;
                }
                escaped = c == '\\' && !escaped;
            }
            rgb(if cx.theme().mode.is_dark() {
                0x85d6a0
            } else {
                0x167347
            })
            .into()
        } else if c.is_alphabetic() || c == '_' {
            while chars
                .peek()
                .is_some_and(|(_, c)| c.is_alphanumeric() || *c == '_')
            {
                chars.next();
            }
            let end = chars.peek().map_or(code.len(), |(i, _)| *i);
            match &code[start..end] {
                "pub" | "fn" | "let" | "struct" | "mut" | "impl" | "true" | "false" | "use"
                | "enum" | "self" | "crate" | "as" | "for" | "return" => super::accent(cx),
                _ if c.is_uppercase() => rgb(if cx.theme().mode.is_dark() {
                    0xd6aeff
                } else {
                    0x7845a7
                })
                .into(),
                _ => continue,
            }
        } else {
            continue;
        };
        let end = chars.peek().map_or(code.len(), |(i, _)| *i);
        ranges.push((
            start..end,
            HighlightStyle {
                color: Some(color),
                ..Default::default()
            },
        ));
    }
    StyledText::new(code).with_highlights(ranges)
}
