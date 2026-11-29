# betterusebot

A Telegram inline search and toolbox bot for everyday users, written in Rust on [vaegram](https://github.com/rjriajul/vaegram).

Type `@<bot username> <query>` in any chat and the bot answers from the search provider you picked in `/settings`.

This bot is made to this checkpoint in inspiration with [@UseTGbot](https://t.me/usetgbot) by
[SpEcHiDe](https://github.com/SpEcHiDe).

## What it does

- `/settings`: pick one of 11 categories, then a provider in it. Your pick is the default for inline searches.
- Inline mode:
  - an empty query shows the category menu;
  - a lone category number (`@bot 4`) lists that category's providers;
  - `@bot <category> <provider> <query>` searches one provider on the fly (`@bot 4 36 hello`);
  - anything else goes to your chosen provider.
- Providers that work without a key:
  - **Utilities** (`4 36`): coin, dice and dart (with Telegram's own stickers), clappy text, hex, base64, tiny text,
    Press F, Unicode, Morse code (as audio), calculator, currency conversion
    (rates from [Frankfurter](https://frankfurter.dev)), short link expansion, copying a public channel post from
    its `t.me` link, sticker set lookups, account creation date and more.
  - **No SPOILERs Bot** (`4 4`): post a text that opens with a tap.
  - **TG Contacts** (`4 75`): Telegram's support and volunteer accounts.
  - **Let Me Bot** (`6 81`): search links for 14 sites.
  - **Telegram Formatting** (`9 1` to `9 5`): send your text rendered as HTML, Markdown or a rich message.
  - **TG-API DeeBUg Tools** (`9 80`): what a `t.me` or `tg://` link is and what its parts are.
  - **XKCD Comics** (`1 23`): a comic by number or by title.
  - **Videos**: NetFlix titles from Wikidata (`2 7`), Google Play Movies & TV (`2 29`), DailyMotion (`2 62`),
    Book MY Show (`2 74`), SONY LIV (`2 84`).
  - **Books**: Audible (`3 14`), Play Books (`3 30`), Kobo (`3 33`).
  - **Telegram docs**: the Bot API (`4 16`) and the MTProto schema (`4 17`), searched by name.
  - **Memes**: Urban Dictionary (`5 39`), emoji by name with a link to Emojipedia (`5 52`), a Know Your Meme search
    link (`5 60`).
  - **Search engines**: Play Store (`6 28`), App Store (`6 76`).
  - **Transliteration**: English to Malayalam (`8 46`), Hindi (`8 47`) and Tamil (`8 48`).
  - **Dev**: CVE records (`10 11`), DEV Community posts (`10 72`).
  - **GIFs**: coub clips, tracks and artists (`11 1`, `11 2`, `11 3`, `11 32`), Tenor (`11 43`).
- Providers that need a key in `.env` (see below): Google Images (`6 27`), Google Site Search (`6 64`), Vimeo
  (`2 56`), GIPHY (`11 35`), KLIPY (`11 44`) and text and image generation (`7 1`, called "AI Generation" in the bot
  menu). Without the key they answer "not available yet", unless `SCRAPERS=true` lets the first five read the site's
  own pages instead (see [Scrapers](#scrapers)).
- A site that is slow, refuses the search or changed its pages gives no results and says so in the button above
  them; the other providers keep working. Answers are reused for 10 minutes, failures for 30 seconds.
- `/info`: share a user from the keyboard to get a guess of when their account was created.
- `/spoil`: reply to a message in the bot chat (text with formatting, or media with a caption) to get a spoiler post
  you can forward anywhere; tapping it opens the hidden message.
- Any other message in the bot chat gets a menu:
  - text and links: render as MarkdownV2, HTML or legacy Markdown, format as a rich message, decode a `file_id`, and
    open a link with a large preview;
  - photos, files, voice, audio and stickers: decode the `file_id`, show the data center and upload date, resize a
    photo to banner and post sizes, or make a live photo from a photo and a video.
- `/start`, `/help`, `/privacy`, `/developer_info`.

The bot answers messages in private chats only. Messages it posts through inline mode work in any chat.

## Running it

1. Create a bot with [@BotFather](https://t.me/BotFather) and, in its settings:
   - turn **Inline Mode** on;
   - set **Inline Feedback** to 100%, so the bot learns about every sent result (spoilers and some Utilities tools
     finish their post then).
2. Get an API id and hash at [my.telegram.org](https://my.telegram.org).
3. Copy `.env.example` to `.env` and fill it in:

   | key | value |
   |---|---|
   | `BOT_TOKEN` | the token from @BotFather |
   | `VAEGRAM_API_ID` | the API id |
   | `VAEGRAM_API_HASH` | the API hash |

   Optional keys:

   | key | unlocks |
   |---|---|
   | `BOT_REGION` | the two-letter store region (`in` when empty) for App Store, Google Play, Audible, Kobo, SONY LIV and Google Images results |
   | `BOT_IPV6` | `1` to reach Telegram over IPv6, for a host without IPv4 |
   | `SCRAPERS` | `true` to let Google Images, Google Site Search, Vimeo, GIPHY and KLIPY work without their key by reading the sites' own pages; off when empty. Read [Scrapers](#scrapers) first |
   | `GOOGLE_API_KEY` | Google Site Search: a Google Cloud API key with the Knowledge Graph Search API enabled |
   | `SERPAPI_KEY` | Google Images, through [SerpApi](https://serpapi.com) |
   | `VIMEO_TOKEN` | Vimeo: an access token of a [Vimeo app](https://developer.vimeo.com/apps) |
   | `GIPHY_KEY` | GIPHY: an API key from the [GIPHY developer dashboard](https://developers.giphy.com/dashboard/) |
   | `KLIPY_KEY` | KLIPY: an API key from [KLIPY](https://partner.klipy.com) |
   | `GEN_BASE_URL` | Generation: the base URL of any API that serves OpenAI-style `/chat/completions`, such as `https://api.openai.com/v1` |
   | `GEN_API_KEY` | Generation: the key of that API |
   | `GEN_TEXT_MODEL` | Generation: the model for text answers |
   | `GEN_IMAGE_MODEL` | Generation: the model for images (`/images/generations`); without it only text is offered |
   | `GEN_DAILY_LIMIT` | Generation: answers per user per day (20 when empty) |
   | `STORAGE_CHAT_ID` | optional: the id (`-100…`) of a private channel where the bot is an admin. A message sent through inline mode can only be edited to a file Telegram already stores, so the bot first posts the files it makes (the Morse code audio of Utilities, and images a generation API sends as data instead of a link) to this channel. Without it, the bot posts each file to the user's own chat with the bot and deletes it there once stored; a user who never started the bot gets the text version |

   Generation needs `GEN_BASE_URL`, `GEN_API_KEY` and `GEN_TEXT_MODEL`. Environment variables with the same names
   win over `.env`.
4. Run `cargo run --release`.

The bot keeps its data in `data/`: `betterusebot.db` (each user's chosen provider, the posted spoilers and how many
generation answers each user got today) and `betterusebot.session` (the bot's login). Keep both private.

## Scrapers

> [!WARNING]
> `SCRAPERS=true` makes the bot read websites in ways their owners do not allow. It is off by default. Turning it on
> is your decision and your risk: a site can block your server, cut off the access, or act under its terms.

With `SCRAPERS=true`, a provider whose key is not set reads these sources instead. A set key always wins.

| Provider | Source without a key | Terms |
|---|---|---|
| Google Images (`6 27`) | Bing's image results page (`bing.com/images/async`), so the results are Bing's, not Google's | Bing's `robots.txt` disallows `/images/async?` |
| Google Site Search (`6 64`) | Bing's web results page (`bing.com/search`), so the results are Bing's, not Google's | Microsoft's terms on automated access apply |
| Vimeo (`2 56`) | The anonymous token vimeo.com gives its own pages, then Vimeo's search API | Vimeo's [API terms](https://developer.vimeo.com/terms) allow only credentials Vimeo issued to you and forbid reverse engineering |
| GIPHY (`11 35`) | The first 25 GIFs of the giphy.com search page | GIPHY's terms on automated access apply |
| KLIPY (`11 44`) | KLIPY's search API with the key klipy.com's own pages use | KLIPY's [integration rules](https://docs.klipy.com/integration-requirements) require written approval for requests from a server |

These pages change without notice. When one does, the provider answers "the site changed, search is broken" and the
others keep working.

## License

Apache-2.0. See [LICENSE](LICENSE).
