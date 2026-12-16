// End-to-end API tests for html2markdown.

use html2markdown::{convert, convert_with, HeadingStyle, Options};

#[test]
fn test_empty_input() {
    let result = convert("");
    assert_eq!(result, "");
}

#[test]
fn test_plain_text() {
    let result = convert("Hello, world!");
    assert!(result.contains("Hello, world!"));
}

#[test]
fn test_options_are_applied() {
    let options = Options::new()
        .with_heading_style(HeadingStyle::Atx)
        .with_bullet('-');
    let result = convert_with("<h1>Title</h1>", &options);
    assert!(result.contains("Title"));
}

#[test]
fn roundtrip_raw_html_invalid() {
    use pulldown_cmark::{html, Options, Parser};

    // These are "invalid" raw HTML cases — CommonMark escapes them to &lt;...&gt;
    let cases = vec![
        (620u32, "<p>&lt;33&gt; &lt;__&gt;</p>\n"),
        (621, "<p>&lt;a h*#ref=&quot;hi&quot;&gt;</p>\n"),
        (622, "<p>&lt;a href=&quot;hi'&gt; &lt;a href=hi'&gt;</p>\n"),
        (623, "<p>&lt;a href='hi''&gt;</p>\n"),
        (624, "<p>&lt;a href=''&gt;</p>\n"),
        (625, "<p>&lt;a href=&quot;foo&quot;bar&gt;</p>\n"),
        (626, "<p>&lt; a&gt;</p>\n"),
        (627, "<p>&lt;foo bar=baz\nbim!bop /&gt;</p>\n"),
        (628, "<p>&lt;foo bar=&quot;baz&lt;bim&quot;&gt;</p>\n"),
        (629, "<p>&lt;a href=&quot;foo&amp;ouml;&quot;&gt;</p>\n"),
        (630, "<p>&lt;a href=&quot;\\*&quot;&gt;</p>\n"),
        (631, "<p>&lt;a href=&quot;'&gt;</p>\n"),
        (632, "<p>&lt;/1&gt;</p>\n"),
        (633, "<p>&lt;/a&gt;&lt;/em&gt;</p>\n"),
        (634, "<p>&lt;/a href=&quot;foo&quot;&gt;</p>\n"),
        (
            635,
            "<p>foo &lt;!-- this is a\ncomment - with hyphen --&gt;</p>\n",
        ),
    ];
    for (n, html_input) in &cases {
        let md = html2markdown::convert(html_input);
        let parser = Parser::new_ext(&md, Options::all());
        let mut html_out = String::new();
        html::push_html(&mut html_out, parser);
        let ok = html_out.trim() == html_input.trim();
        eprintln!(
            "Example #{n}: {} | MD={md:?}",
            if ok { "PASS" } else { "FAIL" }
        );
        if !ok {
            eprintln!("  expected: {html_input:?}");
            eprintln!("  got:      {html_out:?}");
        }
    }
}

#[test]
fn bare_breaks_preserve_inline_markup() {
    let opts = Options::new().with_hard_break_backslash(false);
    for (html, expected) in [
        ("<a href='/x'>one<br> <br>two</a>", "[one\ntwo](/x)\n"),
        ("<strong>one<br><br>two</strong>", "**one\ntwo**\n"),
        ("<em>one<br><br>two</em>", "*one\ntwo*\n"),
        ("<del>one<br><br>two</del>", "~~one\ntwo~~\n"),
        ("<strong><p>one<br><br>two</p></strong>", "**one\ntwo**\n"),
        (
            "<a href='/x'><b>one<br></b><br>two</a>",
            "[**one**\ntwo](/x)\n",
        ),
        ("before<b><br>one<br></b>after", "before\n**one**\nafter\n"),
        ("<p>one<br><br>two</p>", "one\n\ntwo\n"),
        ("<pre>one<br>two</pre>", "```\none\ntwo\n```\n"),
    ] {
        assert_eq!(convert_with(html, &opts), expected, "{html}");
    }
}

#[test]
fn bare_breaks_do_not_start_markdown_blocks() {
    let opts = Options::new().with_hard_break_backslash(false);
    let html = "<a href='/x'>one<br> # two<br>- three<br>1. four</a>";
    assert_eq!(
        convert_with(html, &opts),
        "[one\n\\# two\n\\- three\n1\\. four](/x)\n"
    );
}

#[test]
fn bare_breaks_in_headings_and_tables() {
    let opts = Options::new().with_hard_break_backslash(false);
    let html =
        "<table><tr><th>Title</th></tr><tr><td><a href='/x'>one<br>two</a></td></tr></table>";
    assert_eq!(convert_with(html, &opts), convert(html));
    assert!(convert_with(html, &opts).contains("[one two](/x)"));
    assert_eq!(
        convert_with("<h2><b>one<br><br>two</b></h2>", &opts),
        "## **one two**\n"
    );
}

#[test]
fn bare_breaks_preserve_source_newlines() {
    let opts = Options::new().with_newlines(true);
    let bare = opts.clone().with_hard_break_backslash(false);
    for html in ["<h2>one\ntwo</h2>", "<h3>one\ntwo</h3>", "<p>one\ntwo</p>"] {
        assert_eq!(convert_with(html, &bare), convert_with(html, &opts));
    }
    assert_eq!(
        convert_with("<h2>one<br>two\nthree</h2>", &bare),
        "one two\nthree\n-----\n"
    );
}

#[test]
fn compact_table_separators_leave_literal_pipes_alone() {
    let opts = Options::new().with_table_pipe_align(false);
    let html = "<pre><code>| - | - |</code></pre>\
                <table><tr><th>A</th><th>B</th></tr><tr><td>-</td><td>x | y</td></tr></table>";
    assert_eq!(
        convert_with(html, &opts),
        "```\n| - | - |\n```\n\n| A | B |\n| --- | --- |\n| - | x \\| y |\n"
    );
}

#[test]
fn table_cell_spacing_preserves_inline_content() {
    let opts = Options::new()
        .with_table_cell_spaces(true)
        .with_table_pipe_align(false);
    let html = r#"<table><tr><th>Title</th></tr><tr><td><p><strong>A</strong>!</p>, see <a href="https://example.org/a  b" title="two  spaces">here</a><p>x&nbsp;&nbsp;y | z</p></td></tr></table>"#;
    assert_eq!(
        convert_with(html, &opts),
        "| Title |\n| --- |\n| **A**!, see [here](<https://example.org/a  b> \"two  spaces\") x\u{a0}\u{a0}y \\| z |\n"
    );
}

#[test]
fn table_cell_spacing_is_opt_in_and_scoped() {
    let html = "<table><tr><th>Title</th></tr><tr><td>one<p>two</p></td></tr></table>";
    assert!(convert(html).contains("onetwo"));
    for hard in [true, false] {
        let opts = Options::new().with_hard_break_backslash(hard);
        let spaced = opts.clone().with_table_cell_spaces(true);
        assert!(convert_with(html, &spaced).contains("one two"));
        let outside = "<p>A<br>B</p><p><em>C</em>!</p>";
        assert_eq!(convert_with(outside, &spaced), convert_with(outside, &opts));
    }
}

#[test]
fn table_cell_spacing_keeps_code_indentation() {
    let opts = Options::new().with_table_cell_spaces(true);
    let html = "<table><tr><td><pre>one\n  two</pre></td></tr></table>";
    assert!(convert_with(html, &opts).contains("one   two"));
}

#[test]
fn links_are_enabled_by_default() {
    let html =
        r#"<p>Read <a href="/report" title="PDF">the <strong>report</strong></a> today.</p>"#;
    assert_eq!(
        convert(html),
        "Read [the **report**](/report \"PDF\") today.\n"
    );
    let opts = Options::new().with_links(false);
    assert_eq!(convert_with(html, &opts), "Read the **report** today.\n");
}

#[test]
fn without_links_preserves_visible_urls_and_images() {
    let opts = Options::new().with_links(false);
    let html = r#"<p><a href="https://example.org">https://example.org</a> <a href="/view"><img src="/photo.jpg" alt="Photo"></a></p>"#;
    assert_eq!(
        convert_with(html, &opts),
        "https://example.org ![Photo](/photo.jpg)\n"
    );
}

#[test]
fn without_links_preserves_list_and_table_text_order() {
    let opts = Options::new()
        .with_links(false)
        .with_table_pipe_align(false);
    let html = r#"<ul><li><a href="/book">Title</a>, p. 5</li></ul><table><tr><td>See <a href="/a">A</a> and <a href="/b">B</a>.</td></tr></table>"#;
    assert_eq!(
        convert_with(html, &opts),
        "* Title, p. 5\n\n|  |\n| --- |\n| See A and B. |\n"
    );
}

#[test]
fn without_links_keeps_standalone_labels() {
    let opts = Options::new().with_links(false);
    let html = r#"<a role="button" href="/job.pdf">Download job description</a>"#;
    assert_eq!(convert_with(html, &opts), "Download job description\n");
}

#[test]
fn without_links_keeps_word_boundaries() {
    let opts = Options::new().with_links(false);
    for html in [
        r#"<p>Read<a href="/"> more</a> today</p>"#,
        r#"<p>Read <a href="/"> more </a> today</p>"#,
        r#"<p>Read <a href="/">more </a>today</p>"#,
    ] {
        assert_eq!(convert_with(html, &opts), "Read more today\n");
    }
}

#[test]
fn without_links_keeps_adjacent_labels_separated() {
    let opts = Options::new().with_links(false);
    let html = r#"<a href="/a">Read </a><a href="/b"> more</a>"#;
    assert_eq!(convert_with(html, &opts), "Read more\n");
}

#[test]
fn without_links_keeps_labels_after_breaks_as_text() {
    let html = r#"First<br><a href="/a"># Topic</a><br><a href="/b">1. News</a><br><a href="/c"><strong>Title</strong></a>"#;
    let opts = Options::new().with_links(false);
    assert_eq!(
        convert_with(html, &opts),
        "First\\\n\\# Topic\\\n1\\. News\\\n**Title**\n"
    );
    assert_eq!(
        convert_with(html, &opts.with_hard_break_backslash(false)),
        "First\n\\# Topic\n1\\. News\n**Title**\n"
    );
}

#[test]
fn images_are_enabled_by_default() {
    let html = r#"<p>See <img src="/photo.jpg" alt="Photo"> here.</p>"#;
    assert_eq!(convert(html), "See ![Photo](/photo.jpg) here.\n");
    assert_eq!(
        convert_with(html, &Options::new().with_images(false)),
        "See here.\n"
    );
}

#[test]
fn without_images_preserves_link_text_and_drops_empty_wrappers() {
    let html = r#"<p><a href="/photo"><strong><img src="/a" alt="Photo"></strong></a></p><p>Read <a href="/story"><img src="/b">the story</a>.</p>"#;
    let opts = Options::new().with_images(false);
    assert_eq!(convert_with(html, &opts), "Read [the story](/story).\n");
    assert_eq!(
        convert_with(html, &opts.with_links(false)),
        "Read the story.\n"
    );
}

#[test]
fn without_images_preserves_captions_and_table_columns() {
    let opts = Options::new()
        .with_images(false)
        .with_table_pipe_align(false);
    let html = r#"<figure><img src="data:image/png;base64,abc"><figcaption>Caption</figcaption></figure><table><tr><th>Photo</th><th>Name</th></tr><tr><td><img src="/a"></td><td>June</td></tr></table>"#;
    assert_eq!(
        convert_with(html, &opts),
        "Caption\n\n| Photo | Name |\n| --- | --- |\n|  | June |\n"
    );
}

#[test]
fn without_images_omits_image_inputs_and_video_posters() {
    let opts = Options::new().with_images(false);
    let html =
        r#"<input type="image" src="/a" alt="Send"><video poster="/b" src="/movie">Watch</video>"#;
    assert_eq!(convert_with(html, &opts), "[Watch](/movie)\n");
}

#[test]
fn without_images_preserves_word_boundaries_and_punctuation() {
    let opts = Options::new().with_images(false);
    for html in [
        "<p>First<img>second<img>.</p>",
        "<p>First<video poster='photo'></video>second.</p>",
        "<p>First <img> <img> second.</p>",
        "<p>First<a href='/view'><img></a>second.</p>",
    ] {
        assert_eq!(convert_with(html, &opts), "First second.\n");
    }
}

#[test]
fn without_images_drops_links_containing_only_breaks_and_images() {
    let opts = Options::new().with_images(false);
    let html = r#"<p>Author <a href="/profile"><br><img src="/avatar"></a> details</p>"#;
    assert_eq!(convert_with(html, &opts), "Author details\n");
}

#[test]
fn without_images_separates_words_across_inline_wrappers() {
    let opts = Options::new().with_images(false);
    assert_eq!(
        convert_with(
            "<strong><span>Name</span>&nbsp;<img></strong> details",
            &opts
        ),
        "**Name** details\n"
    );
    let html = r#"<a href="/1">First</a><img><a href="/2">second</a>"#;
    assert_eq!(convert_with(html, &opts), "[First](/1) [second](/2)\n");
    assert_eq!(
        convert_with(html, &opts.clone().with_links(false)),
        "First second\n"
    );
    assert_eq!(
        convert_with("<strong>First <img></strong><em><img> second</em>", &opts),
        "**First** *second*\n"
    );
}

#[test]
fn without_images_separates_paragraphs_inside_formatting() {
    let opts = Options::new().with_images(false);
    assert_eq!(
        convert_with("<h2><p>First</p><p><img> Second</p></h2>", &opts),
        "## First Second\n"
    );
    let html = "<strong><p>First</p><p><img></p><p>second</p></strong>";
    assert_eq!(convert_with(html, &opts), "**First second**\n");
    assert_eq!(
        convert_with("<b>First!</b><img><b>Second</b>", &opts),
        "**First!** **Second**\n"
    );
    assert_eq!(
        convert_with("<p>First</p><p><img></p><p>second</p>", &opts),
        "First\n\nsecond\n"
    );
}
