//! Know Your Meme (category 5, provider 60): one link that searches the site. The site forbids bots, so the bot never
//! fetches it; Telegram previews the link itself.

use super::{Ctx, Failure, Response, Site, Step, encode_form};
use crate::core::answer::{Answer, Article, Content, Post, Preview, escape};

const SEARCH: &str = "https://knowyourmeme.com/search?q=";
const BUTTON_QUERY_CHARS: usize = 30;

pub static KNOW_YOUR_MEME: KnowYourMeme = KnowYourMeme;

pub struct KnowYourMeme;

impl Site for KnowYourMeme {
    fn start(&self, ctx: &Ctx<'_>) -> Step {
        let url = format!("{SEARCH}{}", encode_form(ctx.query));
        let html = format!(
            "<b><a href=\"{}\">Know Your Meme</a></b>\n<blockquote expandable>Search for {}</blockquote>",
            escape(&url),
            escape(ctx.query)
        );
        let post = Post::new(html).preview(Preview::Url(url.clone()));
        let article = Article::new("0 0", "Know Your Meme", Content::Text(post))
            .description(format!("Search for {}", ctx.query))
            .url(url);
        let shown: String = ctx.query.chars().take(BUTTON_QUERY_CHARS).collect();
        Step::Done(Answer {
            results: vec![article],
            button: Some(format!("Found 1 result for '{shown}'")),
            next_offset: None,
        })
    }

    fn step(&self, _ctx: &Ctx<'_>, _carry: &str, _response: &Response) -> Step {
        Step::Fail(Failure::Changed)
    }
}
