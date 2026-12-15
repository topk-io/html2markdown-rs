// Inline container serialization.
//
// Port of mdast-util-to-markdown/lib/util/container-phrasing.js.
// Serializes inline children flush together, using peek() on the next
// sibling's handler to determine the `after` context for escaping.

use super::State;
use crate::mdast::Node;

/// Blank lines terminate links and other inline spans, even across nested nodes.
pub(crate) fn inline(state: &mut State, children: &[Node]) -> String {
    let mut content = container_phrasing(state, children);
    if !state.options.hard_break_backslash && content.contains("\n\n") {
        let mut newline = false;
        content.retain(|c| {
            let repeated = newline && c == '\n';
            newline = c == '\n';
            !repeated
        });
    }
    content
}

pub(crate) fn container_phrasing(state: &mut State, children: &[Node]) -> String {
    let mut parts: Vec<String> = Vec::with_capacity(children.len());

    let mut after_break = false;
    for child in children {
        if matches!(child, Node::Break(_)) {
            if let Some(prev) = parts.last_mut() {
                prev.truncate(prev.trim_end_matches(' ').len());
            }
            after_break = true;
            parts.push(super::handlers::handle(state, child));
            continue;
        }

        let mut part = super::handlers::handle(state, child);
        if after_break {
            part.drain(..part.len() - part.trim_start_matches(' ').len());
            if !state.options.hard_break_backslash && part.is_empty() {
                continue;
            }
            let plain_label = !state.options.links
                && matches!(child, Node::Link(_) | Node::LinkReference(_))
                && matches!(
                    child.children().and_then(|nodes| nodes.first()),
                    Some(Node::Text(_))
                );
            if (plain_label
                || (!state.options.hard_break_backslash && matches!(child, Node::Text(_))))
                && parts.last().is_some_and(|s| s.ends_with('\n'))
            {
                part = super::escape::escape_at_break_start(part);
            }
            after_break = false;
        }
        parts.push(part);
    }

    // Port of mdast-util-to-markdown unsafe entry:
    //   {character: '!', after: /\[/, inConstruct: 'phrasing'}
    // When a part ends with an unescaped `!` and the following part starts
    // with `[` (i.e., a link/image), escape the `!` as `\!` to prevent
    // `![text](url)` from being interpreted as image syntax.
    for i in 0..parts.len().saturating_sub(1) {
        if parts[i + 1].starts_with('[') && ends_with_unescaped(&parts[i], b'!') {
            let len = parts[i].len();
            parts[i].truncate(len - 1);
            parts[i].push_str("\\!");
        }
    }

    // Port of mdast-util-to-markdown unsafe entry:
    //   {character: ']', after: /\(/, inConstruct: 'phrasing'}
    // When a part ends with `]` and the next starts with `(`, it looks like
    // `](` — accidental link syntax. Escape the `]` as `\]`.
    for i in 0..parts.len().saturating_sub(1) {
        if parts[i + 1].starts_with('(') && ends_with_unescaped(&parts[i], b']') {
            let len = parts[i].len();
            parts[i].truncate(len - 1);
            parts[i].push_str("\\]");
        }
    }

    parts.join("")
}

/// Check whether a string ends with a given ASCII byte that is not preceded
/// by an odd number of backslashes (i.e., the character is unescaped).
fn ends_with_unescaped(s: &str, ch: u8) -> bool {
    let bytes = s.as_bytes();
    if bytes.last() != Some(&ch) {
        return false;
    }
    // Count consecutive backslashes before the final character.
    let backslashes = bytes[..bytes.len() - 1]
        .iter()
        .rev()
        .take_while(|&&b| b == b'\\')
        .count();
    // Even number of backslashes (including zero) means the char is unescaped.
    backslashes % 2 == 0
}
