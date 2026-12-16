// HTML tree → MDAST transform
//
// Port of hast-util-to-mdast (https://github.com/syntax-tree/hast-util-to-mdast).
// Parses HTML via html5ever and walks the resulting tree, dispatching each
// element to a handler that produces MDAST nodes.

pub(crate) mod handlers;
pub(crate) mod util;
pub(crate) mod whitespace;
pub(crate) mod wrap;

use std::collections::HashMap;

use html5ever::parse_document;
use html5ever::tendril::TendrilSink;
use html5ever::tree_builder::TreeBuilderOpts;
use html5ever::ParseOpts;
use markup5ever_rcdom::{Handle, NodeData, RcDom};
use url::Url;

use crate::mdast;

/// Options for the HTML → MDAST transformation.
#[derive(Debug, Clone, Default)]
pub struct TransformOptions {
    pub links: bool,
    pub images: bool,
    /// Whether to preserve newlines in whitespace normalization.
    pub newlines: bool,
    /// Symbol for checked checkboxes (default: "[x]").
    pub checked: Option<String>,
    /// Symbol for unchecked checkboxes (default: "[ ]").
    pub unchecked: Option<String>,
    /// Quote character pairs for `<q>` elements, in nesting order.
    /// Each string is 1 or 2 characters: open (and close if different).
    /// Default: `['"']` (ASCII double-quote).
    pub quotes: Vec<String>,
}

/// Maximum recursion depth for tree traversal. Prevents stack overflow on
/// adversarial deeply-nested HTML (e.g., `<div>` nested 3000+ times).
pub(crate) const MAX_DEPTH: usize = 256;

/// Transformation state threaded through all handlers.
pub(crate) struct State {
    /// Base URL from the first `<base>` element encountered.
    pub frozen_base_url: Option<Url>,
    /// Whether the first `<base>` element has been seen (regardless of href).
    /// Per HTML5 spec, only the first `<base>` element is effective.
    pub base_found: bool,
    /// Whether we're currently inside a table (nested tables → text).
    pub in_table: bool,
    /// Whether we're inside a whitespace-preserving element (<pre>, etc.).
    pub in_pre: bool,
    /// Nesting depth for `<q>` elements (cycles quote characters).
    pub q_nesting: usize,
    /// Elements indexed by their `id` attribute.
    pub element_by_id: HashMap<String, Handle>,
    /// Transform options.
    pub options: TransformOptions,
    /// Current recursion depth for tree traversal.
    pub depth: usize,
}

impl State {
    fn new(options: TransformOptions) -> Self {
        Self {
            frozen_base_url: None,
            base_found: false,
            in_table: false,
            in_pre: false,
            q_nesting: 0,
            element_by_id: HashMap::new(),
            options,
            depth: 0,
        }
    }

    /// Resolve a URL against the frozen base URL.
    pub fn resolve(&self, raw: &str) -> String {
        if raw.is_empty() {
            return String::new();
        }
        if let Some(base) = &self.frozen_base_url {
            if let Ok(resolved) = base.join(raw) {
                return resolved.to_string();
            }
        }
        raw.to_string()
    }
}

/// Parse an HTML string and transform it into an MDAST tree.
pub(crate) fn transform(html: &str, options: TransformOptions) -> mdast::Node {
    let dom = parse_html(html);
    let mut state = State::new(options);

    // Pre-pass: index elements by id.
    index_ids(&dom.document, &mut state.element_by_id);

    // Transform.
    let children = handlers::all(&mut state, &dom.document);
    let children = wrap::wrap(children);
    let mut root = mdast::Node::Root(mdast::Root { children });
    if !state.options.images {
        remove_images(&mut root);
    }
    whitespace::post_process_whitespace(&mut root, state.options.links);

    root
}

#[derive(Default)]
struct InlineEdges {
    first: Option<char>,
    last: Option<char>,
    leading_image: bool,
    trailing_image: bool,
}

// Propagate gaps across inline wrappers so spaces land outside Markdown delimiters.
fn remove_images(node: &mut mdast::Node) -> Option<InlineEdges> {
    let inline = node.is_phrasing();
    let phrasing = inline || matches!(node, mdast::Node::Paragraph(_) | mdast::Node::Heading(_));
    let cell = matches!(node, mdast::Node::TableCell(_));
    let Some(children) = node.children_mut() else {
        let value = match node {
            mdast::Node::Image(_) | mdast::Node::ImageReference(_) => return None,
            mdast::Node::Text(t) => &t.value,
            mdast::Node::InlineCode(t) => &t.value,
            _ => return Some(InlineEdges::default()),
        };
        return Some(InlineEdges {
            first: value.chars().next(),
            last: value.chars().next_back(),
            ..Default::default()
        });
    };

    let mut edges = InlineEdges::default();
    let mut removed = false;
    let mut kept = Vec::with_capacity(children.len());
    for mut child in children.drain(..) {
        let Some(mut next) = remove_images(&mut child) else {
            removed = true;
            edges.trailing_image = true;
            continue;
        };
        let gap = edges.trailing_image || next.leading_image;
        if gap && (edges.last.is_some_and(char::is_whitespace) || (phrasing && kept.is_empty())) {
            if let mdast::Node::Text(t) = &mut child {
                let trimmed = t.value.trim_start();
                if trimmed.is_empty() {
                    continue;
                }
                next.first = trimmed.chars().next();
                t.value.drain(..t.value.len() - trimmed.len());
            }
        }
        if kept.is_empty() {
            edges.leading_image = gap;
            edges.first = next.first;
        } else if gap && (phrasing || cell) {
            let separates_words = edges.last.is_some_and(char::is_alphanumeric)
                && next.first.is_some_and(char::is_alphanumeric);
            let same_delimiter = matches!(
                (kept.last(), &child),
                (Some(mdast::Node::Strong(_)), mdast::Node::Strong(_))
                    | (Some(mdast::Node::Emphasis(_)), mdast::Node::Emphasis(_))
            );
            if separates_words || same_delimiter || matches!(child, mdast::Node::Paragraph(_)) {
                kept.push(mdast::Node::Text(mdast::Text { value: " ".into() }));
            }
        }
        edges.last = next.last;
        edges.trailing_image = next.trailing_image;
        kept.push(child);
    }
    if removed && !cell && kept.iter().all(util::is_droppable_edge) {
        return None;
    }
    if inline && edges.trailing_image {
        while let Some(mdast::Node::Text(t)) = kept.last_mut() {
            t.value.truncate(t.value.trim_end().len());
            edges.last = t.value.chars().next_back();
            if edges.last.is_some() {
                break;
            }
            kept.pop();
        }
    }
    *children = kept;
    Some(if inline || matches!(node, mdast::Node::Paragraph(_)) {
        edges
    } else {
        InlineEdges::default()
    })
}

/// Parse an HTML string into an html5ever RcDom.
pub(crate) fn parse_html(html: &str) -> RcDom {
    let opts = ParseOpts {
        tree_builder: TreeBuilderOpts {
            drop_doctype: true,
            ..Default::default()
        },
        ..Default::default()
    };
    parse_document(RcDom::default(), opts)
        .from_utf8()
        .one(html.as_bytes())
}

/// Recursively index all elements by their `id` attribute.
fn index_ids(handle: &Handle, map: &mut HashMap<String, Handle>) {
    index_ids_inner(handle, map, 0);
}

fn index_ids_inner(handle: &Handle, map: &mut HashMap<String, Handle>, depth: usize) {
    if depth >= MAX_DEPTH {
        return;
    }
    if let NodeData::Element { ref attrs, .. } = handle.data {
        for attr in attrs.borrow().iter() {
            if attr.name.local.as_ref() == "id" {
                let id = attr.value.to_string();
                if !id.is_empty() {
                    map.entry(id).or_insert_with(|| handle.clone());
                }
            }
        }
    }
    for child in handle.children.borrow().iter() {
        index_ids_inner(child, map, depth + 1);
    }
}
