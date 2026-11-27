use betterusebot::core::answer::{Article, Content, Preview};
use betterusebot::core::{contacts, formatting, letmebot};

fn html(article: &Article) -> &str {
    match &article.content {
        Content::Text(post) => &post.html,
        other => panic!("not a text result: {other:?}"),
    }
}

#[test]
fn let_me_bot_links_the_query_on_fourteen_sites() {
    let answer = letmebot::answer("telegram bot api");
    assert_eq!(answer.results.len(), 14);
    let google = &answer.results[0];
    let url = "http://google.com/search?q=telegram+bot+api";
    assert_eq!(google.id, "letme_google");
    assert_eq!(google.url.as_deref(), Some(url));
    assert_eq!(google.description.as_deref(), Some(" Search for telegram bot api "));
    assert_eq!(
        html(google),
        "<b><a href=\"http://google.com/search?q=telegram+bot+api\">🔎 Google</a></b> \n\
         <blockquote expandable>Search for telegram bot api</blockquote>"
    );
    let Content::Text(post) = &google.content else { unreachable!() };
    assert_eq!(post.preview, Preview::Url(url.to_owned()));
    assert_eq!(answer.button.as_deref(), Some("Enter a Search Term and Select your requrired Search Provider"));
}

#[test]
fn wikipedia_keeps_spaces_as_percent_twenty_and_pyrogram_keeps_its_tail() {
    let answer = letmebot::answer("telegram bot api");
    let wiki = answer.results.iter().find(|r| r.id == "letme_wiki").unwrap();
    assert_eq!(wiki.url.as_deref(), Some("https://en.wikipedia.org/wiki/Special:Search/telegram%20bot%20api"));
    let pyrogram = answer.results.last().unwrap();
    assert_eq!(
        pyrogram.url.as_deref(),
        Some(
            "https://telegramplayground.github.io/pyrogram/search.html?q=telegram+bot+api&check_keywords=yes&area=default"
        )
    );
    assert!(html(pyrogram).contains("+api&amp;check_keywords=yes"));
}

#[test]
fn search_terms_are_encoded_like_encode_uri_component() {
    assert_eq!(letmebot::encode_component("a&b+c#d é/?"), "a%26b%2Bc%23d%20%C3%A9%2F%3F");
    assert_eq!(letmebot::encode_component("-_.!~*'()"), "-_.!~*'()");
    let answer = letmebot::answer("c++ & <go>");
    assert_eq!(answer.results[0].url.as_deref(), Some("http://google.com/search?q=c%2B%2B+%26+%3Cgo%3E"));
    assert!(html(&answer.results[0]).ends_with("Search for c++ &amp; &lt;go&gt;</blockquote>"));
}

#[test]
fn contacts_list_the_twenty_two_support_accounts() {
    let answer = contacts::answer();
    assert_eq!(answer.results.len(), 22);
    let first = &answer.results[0];
    assert_eq!(first.id, "+424314159");
    assert_eq!(first.description.as_deref(), Some("@BotSupport"));
    assert_eq!(first.content, Content::Contact { phone: "+424314159".into(), first_name: "Bot Support".into() });
    assert!(answer.results[1..].iter().all(|r| r.description.is_none()));
    assert_eq!(answer.results[21].title, "Test Feedback for @tgCaLLs");
}

#[test]
fn markdown_v2_renders_entities_and_escapes() {
    assert_eq!(formatting::markdown_v2("*hi* _x_ \\> ok").unwrap(), "<b>hi</b> <i>x</i> &gt; ok");
    assert_eq!(formatting::markdown_v2("__u__ ~s~ ||p||").unwrap(), "<u>u</u> <s>s</s> <tg-spoiler>p</tg-spoiler>");
    assert_eq!(formatting::markdown_v2("[t](https://x.y/a\\)b)").unwrap(), "<a href=\"https://x.y/a)b\">t</a>");
    assert_eq!(
        formatting::markdown_v2("```rust\nfn x() {}\n```").unwrap(),
        "<pre><code class=\"language-rust\">fn x() {}\n</code></pre>"
    );
}

#[test]
fn markdown_v2_quotes_lines_and_marks_expandable_ones() {
    assert_eq!(formatting::markdown_v2(">a\n>b||\nc").unwrap(), "<blockquote expandable>a\nb</blockquote>\nc");
    assert_eq!(formatting::markdown_v2(">a\n**>b").unwrap(), "<blockquote>a</blockquote>\n<blockquote>b</blockquote>");
    assert_eq!(formatting::markdown_v2("*a\n>b*").unwrap(), "<b>a\n<blockquote>b</blockquote></b>");
}

#[test]
fn markdown_v2_rejects_what_the_bot_api_rejects() {
    assert_eq!(
        formatting::markdown_v2("a > b").unwrap_err(),
        "Character '>' is reserved and must be escaped with the preceding '\\'"
    );
    assert_eq!(formatting::markdown_v2("*hi").unwrap_err(), "Can't find end of Bold entity at byte offset 0");
    assert_eq!(formatting::markdown_v2("**").unwrap_err(), "Message text is empty");
}

#[test]
fn a_render_error_shows_on_the_button_cut_to_64_chars() {
    let answer = formatting::answer(1, "a > b");
    assert!(answer.results.is_empty());
    assert_eq!(answer.button.as_deref(), Some("Character '>' is reserved and must be escaped with the preceding"));
}

#[test]
fn html_passes_through_when_telegram_would_accept_it() {
    let answer = formatting::answer(2, "<b>hi</b>");
    assert_eq!(html(&answer.results[0]), "<b>hi</b>");
    assert_eq!(answer.button.as_deref(), Some("Send this message to the required chat"));
    assert!(
        formatting::check_html("<span class=\"tg-spoiler\">x</span> <blockquote expandable>q</blockquote>").is_ok()
    );
    assert!(formatting::check_html("<a href=\"https://a.b/?x=1&y=2\">x</a>").is_ok());
}

#[test]
fn html_rejects_unknown_unbalanced_and_stray_tags() {
    assert_eq!(formatting::check_html("<x>hi</x>").unwrap_err(), "Unsupported start tag \"x\" at byte offset 0");
    assert_eq!(formatting::check_html("<b>hi").unwrap_err(), "Can't find end tag corresponding to start tag \"b\"");
    assert_eq!(
        formatting::check_html("<b>hi</i>").unwrap_err(),
        "Unmatched end tag at byte offset 5, expected \"</b>\", found \"</i>\""
    );
    assert_eq!(formatting::check_html("a < b").unwrap_err(), "Unsupported start tag \"\" at byte offset 2");
    assert!(formatting::check_html("<span>x</span>").is_err());
}

#[test]
fn legacy_markdown_reads_only_its_four_markers() {
    assert_eq!(formatting::markdown("*hi*").unwrap(), "<b>hi</b>");
    assert_eq!(
        formatting::markdown("*bold* _it_ <b>x</b> hello").unwrap(),
        "<b>bold</b> <i>it</i> &lt;b&gt;x&lt;/b&gt; hello"
    );
    assert_eq!(
        formatting::markdown("[site](example.com) a\\_b").unwrap(),
        "<a href=\"http://example.com\">site</a> a_b"
    );
    assert_eq!(formatting::markdown("*hi").unwrap_err(), "Can't find end of the entity starting at byte offset 0");
}

#[test]
fn rich_providers_send_the_source_for_telegram_to_build() {
    let from_html = formatting::answer(4, "<b>hi</b>");
    assert_eq!(from_html.results[0].content, Content::Rich { source: "<b>hi</b>".into(), markdown: false });
    let from_markdown = formatting::answer(5, "*hi*");
    assert_eq!(from_markdown.results[0].content, Content::Rich { source: "*hi*".into(), markdown: true });
}
