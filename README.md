# betterusebot

A Telegram inline search and toolbox bot for everyday users, written in Rust on [vaegram](https://github.com/rjriajul/vaegram).

Type `@<bot username> <query>` in any chat and the bot answers from the search provider you picked in `/settings`.

## What it does

- `/settings`: pick one of 11 categories, then a provider in it. Your pick is the default for inline searches.
- Inline mode:
  - an empty query shows the category menu;
  - a lone category number (`@bot 4`) lists that category's providers;
  - `@bot <category> <provider> <query>` searches one provider on the fly (`@bot 4 36 hello`);
  - anything else goes to your chosen provider.
- Providers that work today:
  - **Utilities** (`4 36`): coin, dice, dart, clappy text, hex, base64, tiny text, Press F, Unicode, Morse code (as
    text), calculator, sticker set lookups, account creation date and more.
  - **No SPOILERs Bot** (`4 4`): post a text that opens with a tap.
  - **TG Contacts** (`4 75`): Telegram's support and volunteer accounts.
  - **Let Me Bot** (`6 81`): search links for 14 sites.
  - **Telegram Formatting** (`9 1` to `9 5`): send your text rendered as HTML, Markdown or a rich message.
- `/info`: share a user from the keyboard to get a guess of when their account was created.
- `/start`, `/help`, `/privacy`, `/developer_info`.

The bot answers commands in private chats only. Messages it posts through inline mode work in any chat.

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

   Environment variables with the same names win over `.env`.
4. Run `cargo run --release`.

The bot keeps its data in `data/`: `betterusebot.db` (each user's chosen provider and the posted spoilers) and
`betterusebot.session` (the bot's login). Keep both private.

## License

Apache-2.0. See [LICENSE](LICENSE).
