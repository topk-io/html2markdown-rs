// html2markdown — HTML to Markdown converter using AST-to-AST transformation.
//
// Architecture:
//   HTML string → html5ever parse → HTML tree → hast_to_mdast → MDAST → stringify → Markdown
//
// Reference implementations:
//   - hast-util-to-mdast (transformer): https://github.com/syntax-tree/hast-util-to-mdast
//   - mdast-util-to-markdown (serializer): https://github.com/syntax-tree/mdast-util-to-markdown

//! HTML to Markdown converter using AST-to-AST transformation.
//!
//! # Quick start
//!
//! ```rust
//! let md = html2markdown::convert("<h1>Hello</h1><p>World</p>");
//! assert_eq!(md, "# Hello\n\nWorld\n");
//! ```
//!
//! # Related crates
//!
//! - [`trafilatura`](https://crates.io/crates/trafilatura) — full-featured web
//!   content extraction with metadata, comments, and fallback strategies.
//! - [`libreadability`](https://crates.io/crates/libreadability) — Mozilla Readability
//!   port for extracting a clean article DOM subtree.
//! - [`justext`](https://crates.io/crates/justext) — paragraph-level boilerplate
//!   removal using stopword density.

mod hast_to_mdast;
pub mod mdast;
mod stringify;

pub use stringify::{HeadingStyle, ListItemIndent, StringifyOptions};

/// Conversion options.
#[derive(Debug, Clone)]
pub struct Options {
    /// Serializer formatting options.
    pub stringify: StringifyOptions,
    /// Whether to include images and their alt text.
    pub images: bool,
    /// Whether to preserve newlines in whitespace normalization.
    pub newlines: bool,
    /// Symbol for checked checkboxes/radio buttons. Default: `"[x]"`.
    pub checked: Option<String>,
    /// Symbol for unchecked checkboxes/radio buttons. Default: `"[ ]"`.
    pub unchecked: Option<String>,
    /// Quote character pairs for `<q>` elements, cycling by nesting depth.
    /// Each entry is 1 or 2 chars: open (and optionally close).
    /// Default: `['"']` (plain ASCII double-quote for both open and close).
    pub quotes: Vec<String>,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            stringify: StringifyOptions::default(),
            images: true,
            newlines: false,
            checked: None,
            unchecked: None,
            quotes: vec!["\"".to_string()],
        }
    }
}

impl Options {
    /// Create a new Options with default settings.
    pub fn new() -> Self {
        Self::default()
    }

    /// Set the heading style.
    pub fn with_heading_style(mut self, style: HeadingStyle) -> Self {
        self.stringify.heading_style = style;
        self
    }

    /// Set the unordered list bullet character.
    ///
    /// # Panics
    ///
    /// Panics if `bullet` is not one of `*`, `-`, or `+`.
    pub fn with_bullet(mut self, bullet: char) -> Self {
        assert!(
            matches!(bullet, '*' | '-' | '+'),
            "bullet must be '*', '-', or '+', got '{bullet}'"
        );
        self.stringify.bullet = bullet;
        self
    }

    /// Set the ordered list bullet character (`.` or `)`).
    ///
    /// # Panics
    ///
    /// Panics if `bullet` is not `.` or `)`.
    pub fn with_bullet_ordered(mut self, bullet: char) -> Self {
        assert!(
            matches!(bullet, '.' | ')'),
            "bullet_ordered must be '.' or ')', got '{bullet}'"
        );
        self.stringify.bullet_ordered = bullet;
        self
    }

    /// Set the emphasis marker character (`*` or `_`).
    ///
    /// # Panics
    ///
    /// Panics if `marker` is not `*` or `_`.
    pub fn with_emphasis(mut self, marker: char) -> Self {
        assert!(
            matches!(marker, '*' | '_'),
            "emphasis must be '*' or '_', got '{marker}'"
        );
        self.stringify.emphasis = marker;
        self
    }

    /// Set the strong marker character (`*` or `_`).
    ///
    /// # Panics
    ///
    /// Panics if `marker` is not `*` or `_`.
    pub fn with_strong(mut self, marker: char) -> Self {
        assert!(
            matches!(marker, '*' | '_'),
            "strong must be '*' or '_', got '{marker}'"
        );
        self.stringify.strong = marker;
        self
    }

    /// Set the fenced code block marker character (`` ` `` or `~`).
    ///
    /// # Panics
    ///
    /// Panics if `fence` is not `` ` `` or `~`.
    pub fn with_fence(mut self, fence: char) -> Self {
        assert!(
            matches!(fence, '`' | '~'),
            "fence must be '`' or '~', got '{fence}'"
        );
        self.stringify.fence = fence;
        self
    }

    /// Set the thematic break rule character (`*`, `-`, or `_`).
    ///
    /// # Panics
    ///
    /// Panics if `rule` is not `*`, `-`, or `_`.
    pub fn with_rule(mut self, rule: char) -> Self {
        assert!(
            matches!(rule, '*' | '-' | '_'),
            "rule must be '*', '-', or '_', got '{rule}'"
        );
        self.stringify.rule = rule;
        self
    }

    /// Set the number of thematic break markers (minimum 3).
    ///
    /// # Panics
    ///
    /// Panics if `count` is less than 3.
    pub fn with_rule_repetition(mut self, count: u8) -> Self {
        assert!(
            count >= 3,
            "rule_repetition must be at least 3, got {count}"
        );
        self.stringify.rule_repetition = count;
        self
    }

    /// Set whether to use spaces in thematic breaks.
    pub fn with_rule_spaces(mut self, spaces: bool) -> Self {
        self.stringify.rule_spaces = spaces;
        self
    }

    /// Set whether to close ATX headings with trailing hashes.
    pub fn with_close_atx(mut self, close: bool) -> Self {
        self.stringify.close_atx = close;
        self
    }

    /// Set the list item indentation style.
    pub fn with_list_item_indent(mut self, indent: ListItemIndent) -> Self {
        self.stringify.list_item_indent = indent;
        self
    }

    /// Set whether to increment ordered list markers.
    pub fn with_increment_list_marker(mut self, increment: bool) -> Self {
        self.stringify.increment_list_marker = increment;
        self
    }

    /// Set the quote character for titles (`"` or `'`).
    ///
    /// # Panics
    ///
    /// Panics if `quote` is not `"` or `'`.
    pub fn with_quote(mut self, quote: char) -> Self {
        assert!(
            matches!(quote, '"' | '\''),
            "quote must be '\"' or '\\'', got '{quote}'"
        );
        self.stringify.quote = quote;
        self
    }

    /// Set whether to always use fenced code blocks.
    pub fn with_fences(mut self, fences: bool) -> Self {
        self.stringify.fences = fences;
        self
    }

    /// Render links as Markdown (default) or keep only their contents.
    /// Images and URLs that appear as visible text are preserved.
    pub fn with_links(mut self, links: bool) -> Self {
        self.stringify.links = links;
        self
    }

    /// Include images (default) or omit them along with their alt text.
    pub fn with_images(mut self, images: bool) -> Self {
        self.images = images;
        self
    }

    /// Set whether to always use resource links (never autolinks).
    pub fn with_resource_link(mut self, resource: bool) -> Self {
        self.stringify.resource_link = resource;
        self
    }

    /// Set whether to pad table cells to align the pipes. Default: `true`.
    /// With padding disabled, each separator uses three dashes plus any alignment colons.
    pub fn with_table_pipe_align(mut self, align: bool) -> Self {
        self.stringify.table_pipe_align = align;
        self
    }

    /// Write `<br>` as a backslash and a newline (default). When disabled,
    /// use a space in headings and tables and a soft break elsewhere.
    /// Repeated breaks inside inline formatting collapse to one.
    pub fn with_hard_break_backslash(mut self, backslash: bool) -> Self {
        self.stringify.hard_break_backslash = backslash;
        self
    }

    /// Join blocks and lines inside table cells with spaces. Disabled by default.
    pub fn with_table_cell_spaces(mut self, spaces: bool) -> Self {
        self.stringify.table_cell_spaces = spaces;
        self
    }

    /// Set whether to preserve newlines in whitespace normalization.
    pub fn with_newlines(mut self, newlines: bool) -> Self {
        self.newlines = newlines;
        self
    }
}

/// Convert an HTML string to Markdown using default options.
///
/// # Examples
///
/// ```
/// let md = html2markdown::convert("<h1>Hello</h1><p>World</p>");
/// assert!(md.contains("Hello"));
/// ```
pub fn convert(html: &str) -> String {
    convert_with(html, &Options::default())
}

/// Convert an HTML string to Markdown with custom options.
///
/// # Examples
///
/// ```
/// use html2markdown::{convert_with, Options, HeadingStyle};
///
/// let options = Options::new().with_heading_style(HeadingStyle::Setext);
/// let md = convert_with("<h1>Hello</h1>", &options);
/// assert!(md.contains("Hello"));
/// ```
pub fn convert_with(html: &str, options: &Options) -> String {
    let mdast = html_to_mdast(html, options);
    mdast_to_string(&mdast, &options.stringify)
}

/// Parse HTML and transform it into an MDAST tree.
pub fn html_to_mdast(html: &str, options: &Options) -> mdast::Node {
    let transform_options = hast_to_mdast::TransformOptions {
        links: options.stringify.links,
        images: options.images,
        newlines: options.newlines,
        checked: options.checked.clone(),
        unchecked: options.unchecked.clone(),
        quotes: options.quotes.clone(),
    };
    hast_to_mdast::transform(html, transform_options)
}

/// Serialize an MDAST tree to a Markdown string.
pub fn mdast_to_string(node: &mdast::Node, options: &StringifyOptions) -> String {
    stringify::stringify(node, options)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_convert_empty() {
        let result = convert("");
        assert_eq!(result, "");
    }

    #[test]
    fn test_convert_simple_paragraph() {
        let result = convert("<p>Hello, world!</p>");
        assert!(result.contains("Hello, world!"));
    }

    #[test]
    fn test_convert_heading() {
        let result = convert("<h1>Title</h1>");
        assert!(result.contains("Title"));
    }

    #[test]
    fn test_options_builder() {
        let options = Options::new()
            .with_heading_style(HeadingStyle::Setext)
            .with_bullet('-')
            .with_emphasis('_')
            .with_fence('~');

        assert_eq!(options.stringify.heading_style, HeadingStyle::Setext);
        assert_eq!(options.stringify.bullet, '-');
        assert_eq!(options.stringify.emphasis, '_');
        assert_eq!(options.stringify.fence, '~');
    }

    #[test]
    fn test_default_options() {
        let options = Options::default();
        assert_eq!(options.stringify.heading_style, HeadingStyle::Atx);
        assert_eq!(options.stringify.bullet, '*');
        assert_eq!(options.stringify.emphasis, '*');
        assert_eq!(options.stringify.fence, '`');
        assert!(options.stringify.table_pipe_align);
        assert!(options.stringify.hard_break_backslash);
        assert!(!options.stringify.table_cell_spaces);
        assert!(!options.newlines);
    }

    const TABLE: &str = "<table><thead><tr><th>Name</th><th align=\"left\">L</th>\
        <th align=\"center\">C</th><th align=\"right\">R</th></tr></thead>\
        <tbody><tr><td>a much longer cell</td><td>x</td><td>y</td><td>z</td></tr></tbody></table>";

    #[test]
    fn test_table_pipe_align() {
        assert_eq!(
            convert(TABLE),
            "| Name               | L  |  C  |  R |\n\
             | ------------------ | :- | :-: | -: |\n\
             | a much longer cell | x  |  y  |  z |\n"
        );
    }

    #[test]
    fn test_table_without_pipe_align() {
        let options = Options::new().with_table_pipe_align(false);
        assert_eq!(
            convert_with(TABLE, &options),
            "| Name | L | C | R |\n\
             | --- | :--- | :---: | ---: |\n\
             | a much longer cell | x | y | z |\n"
        );
    }

    #[test]
    fn test_break_as_bare_newline() {
        let options = Options::new().with_hard_break_backslash(false);
        assert_eq!(convert("<p>one <br> two</p>"), "one\\\ntwo\n");
        assert_eq!(convert_with("<p>one <br> two</p>", &options), "one\ntwo\n");
        assert_eq!(
            convert_with("<h2>one<br>two</h2>", &options),
            "## one two\n"
        );
    }

    #[test]
    fn test_table_cell_spaces() {
        let html = "<table><tr><th>A</th><th>B</th><th>C</th></tr><tr><td>first<p>second</p></td>\
            <td><p>Para one.</p><p>Para two.</p></td><td><ul><li>one</li><li>two</li></ul></td></tr>\
            <tr><td>line<br>break</td><td>x</td><td>y</td></tr></table>";
        let options = Options::new()
            .with_table_pipe_align(false)
            .with_table_cell_spaces(true);
        assert_eq!(
            convert_with(html, &options),
            "| A | B | C |\n\
             | --- | --- | --- |\n\
             | first second | Para one. Para two. | * one * two |\n\
             | line break | x | y |\n"
        );
        let options = options.with_hard_break_backslash(false);
        assert!(convert_with(html, &options).contains("| line break | x | y |"));
    }
}
