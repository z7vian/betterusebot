use betterusebot::core::answer::{Answer, Content, Preview};
use betterusebot::core::created;
use betterusebot::core::providers::{Failure, Response};
use betterusebot::core::screen::Action;
use betterusebot::core::utilities::{
    self, Asker, Conversion, FileLocation, Followup, InlineId, PostLink, PressReply, Roll, RollSet, UniqueLocation,
};

const ASKER: Asker<'static> = Asker { id: 5_000_000_001, first_name: "Ann", last_name: None };
const HEADS: Roll = Roll { heads: true, dice: 2, dart: 3 };
const TAILS: Roll = Roll { heads: false, dice: 6, dart: 1 };
const NOW: i64 = 1_800_000_000;
const BOT: &str = "betterusebot";

fn ids(answer: &Answer) -> Vec<&str> {
    answer.results.iter().map(|a| a.id.as_str()).collect()
}

fn html<'a>(answer: &'a Answer, id: &str) -> &'a str {
    let article = answer.results.iter().find(|a| a.id == id).expect("result present");
    let Content::Text(post) = &article.content else { panic!("text result expected") };
    &post.html
}

fn title<'a>(answer: &'a Answer, id: &str) -> &'a str {
    &answer.results.iter().find(|a| a.id == id).expect("result present").title
}

fn keyboard(reply: &PressReply) -> Vec<(&str, &str)> {
    let rows = reply.rows.as_ref().expect("keyboard");
    rows.iter()
        .flatten()
        .map(|b| match &b.action {
            Action::Callback(data) => (b.text.as_str(), data.as_str()),
            other => panic!("callback expected, got {other:?}"),
        })
        .collect()
}

#[test]
fn results_keep_the_original_order() {
    let answer = utilities::answer("sos", HEADS, &ASKER);
    assert_eq!(
        ids(&answer),
        [
            "turibotdcheck",
            "rand coni head",
            "roll dice 1",
            "throw dart 2",
            "clappy",
            "tohext",
            "dehex",
            "pressf",
            "oneclick",
            "b64d",
            "b64e",
            "tinytextsmall",
            "tinytextsuper",
            "tinytextsub",
            "mtusb_sticker_set_short_name",
            "mtusb_sticker_set_239556789_heck",
            "JuanPotato UnicodeInfoBot",
            "morsecode",
            "moshanampublicstuff",
            "calculator",
            "currency",
            "info_complete_TG",
            "whatsmycolorbot mendelmaleh tg_colorbot",
            "dcdunkan FILE_ID",
            "dcdunkan FILE_UNIQUE_ID",
        ]
    );
    assert_eq!(html(&answer, "roll dice 1"), "<code>🎲</code>: <b>2</b>.");
}

#[test]
fn tails_and_invalid_base64_drop_their_results() {
    let answer = utilities::answer("hello", TAILS, &ASKER);
    let ids = ids(&answer);
    assert!(ids.contains(&"rand coin tail"));
    assert!(!ids.contains(&"rand coni head"));
    assert!(!ids.contains(&"b64d"));
    assert_eq!(ids.len(), 24);
}

#[test]
fn empty_text_answers_with_the_button_only() {
    let answer = utilities::answer("", HEADS, &ASKER);
    assert!(answer.results.is_empty());
    assert!(answer.button.is_some());
}

#[test]
fn hex_encodes_utf8_and_rejects_bad_input() {
    let answer = utilities::answer("hello", HEADS, &ASKER);
    assert_eq!(html(&answer, "tohext"), "<b>hello</b>: <code>68656c6c6f</code>");
    assert_eq!(utilities::dehex("68656C6c6f"), "hello");
    assert_eq!(utilities::dehex("sos"), "Invalid hexadecimal string: length must be even.");
    assert_eq!(utilities::dehex("zz"), "");
    assert_eq!(utilities::dehex("aé"), "");
    let answer = utilities::answer("zz", HEADS, &ASKER);
    assert_eq!(html(&answer, "dehex"), "<b>zz</b>: ");
}

#[test]
fn base64_round_trips_and_follows_atob() {
    assert_eq!(utilities::base64_encode(b"hello"), "aGVsbG8=");
    assert_eq!(utilities::base64_encode(b"a"), "YQ==");
    assert_eq!(utilities::base64_encode(b"sos"), "c29z");
    assert_eq!(utilities::base64_decode("aGVsbG8=", false).as_deref(), Some(&b"hello"[..]));
    assert_eq!(utilities::base64_decode("aGVs bG8", false).as_deref(), Some(&b"hello"[..]));
    assert_eq!(utilities::base64_decode("hello", false), None);
    assert_eq!(utilities::base64_decode("a=bc", false), None);
    let answer = utilities::answer("sos", HEADS, &ASKER);
    assert_eq!(html(&answer, "b64d"), "<b>sos</b>: <code>\u{fffd}\u{fffd}</code>");
}

#[test]
fn press_f_and_one_click_count_every_press() {
    let first = utilities::press("pressf", None).expect("ours");
    assert_eq!(keyboard(&first), [("1 Fs", "pressf#1")]);
    let later = utilities::press("pressf#41", None).expect("ours");
    assert_eq!(keyboard(&later), [("42 Fs", "pressf#42")]);
    let click = utilities::press("oneclick#1", None).expect("ours");
    assert_eq!(keyboard(&click), [("2 clicks", "oneclick#2")]);
    assert_eq!(utilities::press("pressf#x", None), None);
    assert_eq!(utilities::press("jms:4:1", None), None);
}

#[test]
fn message_id_check_reads_the_inline_message_id() {
    let inline = InlineId::Long { dc_id: 5, owner_id: -8_589_934_562, id: 1908, access_hash: -1 };
    let popup = utilities::press("turibotdcheck^show", Some(&inline)).expect("ours");
    assert!(popup.alert);
    assert_eq!(popup.toast.as_deref(), Some("1️⃣ 5\n2️⃣ 30\n3️⃣ -2\n4️⃣ 1908\n5️⃣ -1"));
    let edit = utilities::press("turibotdcheck^edit", Some(&inline)).expect("ours");
    assert_eq!(
        edit.edit.expect("edit").html,
        "<b>DC ID</b>: <code>5</code>\n<b>Chat ID</b>: <code>-8589934562</code>\n<b>Message ID</b>: <code>1908</code>"
    );
    let short = InlineId::Short { dc_id: 4, id: -5, access_hash: 7 };
    let popup = utilities::press("turibotdcheck^show", Some(&short)).expect("ours");
    assert_eq!(popup.toast.as_deref(), Some("1️⃣ 4\n2️⃣ -5\n3️⃣ -1\n4️⃣ 7\n5️⃣ 0"));
    let edit = utilities::press("turibotdcheck^edit", Some(&short)).expect("ours");
    assert_eq!(edit.edit.expect("edit").html, "<b>DC ID</b>: <code>4</code>\n<b>Packed ID</b>: <code>-5</code>");
    let plain = utilities::press("turibotdcheck^show", None).expect("ours");
    assert!(plain.alert && plain.toast.is_some() && plain.edit.is_none());
}

#[test]
fn calculator_handles_precedence_signs_and_failures() {
    assert_eq!(utilities::calculate("(2+2)*3").as_deref(), Some("12"));
    assert_eq!(utilities::calculate("2^3^2").as_deref(), Some("512"));
    assert_eq!(utilities::calculate("-2^2").as_deref(), Some("-4"));
    assert_eq!(utilities::calculate("2^-1").as_deref(), Some("0.5"));
    assert_eq!(utilities::calculate(" 7 / 2 ").as_deref(), Some("3.5"));
    assert_eq!(utilities::calculate("10 % 4").as_deref(), Some("2"));
    assert_eq!(utilities::calculate("1/0"), None);
    assert_eq!(utilities::calculate("2(3)"), None);
    assert_eq!(utilities::calculate("sos"), None);
    let Some(Followup::Edit(post)) = utilities::chosen("calculator", "(2+2)*3", &ASKER, BOT, NOW) else {
        panic!("edit expected")
    };
    assert_eq!(post.html, "🤖 <code>(2+2)*3</code> <b>=</b> 12");
}

#[test]
fn morse_drops_unknown_characters_and_splits_words() {
    assert_eq!(utilities::morse("sos"), "... --- ...");
    assert_eq!(utilities::morse("usd eur"), "..- ... -.. / . ..- .-.");
    assert_eq!(utilities::morse("(2+2)*3"), "-.--. ..--- ..--- -.--.- ...--");
    assert_eq!(utilities::morse("aGVsbG8="), ".- --. ...- ... -... --. ---..");
}

#[test]
fn tiny_text_maps_characters() {
    let hello = utilities::answer("hello", HEADS, &ASKER);
    assert_eq!(title(&hello, "tinytextsmall"), "ʜᴇʟʟᴏ");
    assert_eq!(title(&hello, "tinytextsuper"), "ʰᵉˡˡᵒ");
    assert_eq!(title(&hello, "tinytextsub"), "ₕₑₗₗₒ");
    let sum = utilities::answer("(2+2)*3", HEADS, &ASKER);
    assert_eq!(title(&sum, "tinytextsuper"), "⁽²⁺²⁾*³");
    assert_eq!(title(&sum, "tinytextsub"), "₍₂₊₂₎*₃");
}

#[test]
fn code_points_list_one_line_per_character() {
    let answer = utilities::answer("h<é", HEADS, &ASKER);
    assert!(html(&answer, "JuanPotato UnicodeInfoBot").contains(">U+0068 h\nU+003C &lt;\nU+00E9 é</blockquote>"));
}

#[test]
fn file_id_decodes_bot_api_layout() {
    let file = utilities::decode_file_id("CAACAgUAAxkBAAICY2ImCejAbccQNJkccMQ-tHkoN_PhAAL9GQACuJsaFkgoZ62IMQR4HgQ")
        .expect("valid file id");
    assert_eq!((file.version, file.sub_version, file.dc_id, file.kind), (4, Some(30), 5, 8));
    assert_eq!(
        utilities::to_hex(file.file_reference.as_deref().expect("reference")),
        "0100000263622609e8c06dc71034991c70c43eb4792837f3e1"
    );
    assert_eq!(
        file.location,
        FileLocation::Remote { id: 1_592_756_632_805_186_045, access_hash: 8_648_091_647_552_727_112 }
    );
    assert_eq!(utilities::decode_file_id("sos"), None);
    assert_eq!(utilities::decode_file_id("hello"), None);
}

#[test]
fn file_unique_id_decodes_documents_and_photos() {
    let document = utilities::decode_file_unique_id("AgADqQkAAjp72FE").expect("valid");
    assert_eq!((document.kind, document.location), (2, UniqueLocation::Id(5_897_599_201_079_986_601)));
    let photo = utilities::decode_file_unique_id("AQADD6WAJ10AAzavBQAB").expect("valid");
    assert_eq!(photo.location, UniqueLocation::Photo { volume_id: 400_094_700_815, local_id: 372_534 });
    assert_eq!(utilities::decode_file_unique_id("sos"), None);
}

#[test]
fn sticker_set_owner_is_the_high_word_of_the_set_id() {
    let post = utilities::sticker_set_owner("AnimatedEmojies", (293_091_i64 << 32) + 5);
    assert!(post.html.ends_with("\n🆔 <code>293091</code>\n🚫 <code>4295260387</code>"));
}

#[test]
fn colour_follows_the_user_id_modulo_seven() {
    let answer = utilities::answer("x", HEADS, &ASKER);
    assert_eq!(title(&answer, "whatsmycolorbot mendelmaleh tg_colorbot"), " green");
    let one = Asker { id: 1, ..ASKER };
    let answer = utilities::answer("x", HEADS, &one);
    assert_eq!(title(&answer, "whatsmycolorbot mendelmaleh tg_colorbot"), " orange");
}

#[test]
fn creation_date_interpolates_and_clamps() {
    assert_eq!(created::guess(805_158_066), 1_563_208_000);
    assert_eq!(created::guess(602_663_769), 1_532_333_500);
    assert_eq!(created::guess(1), 1_383_264_000);
    assert_eq!(created::guess(9_000_000_000), 1_758_758_400);
    assert_eq!(created::qualifier(1), "Before");
    assert_eq!(created::qualifier(805_158_066), "Approximately");
    assert_eq!(created::qualifier(9_000_000_000), "After");
}

#[test]
fn dates_print_like_javascript_to_date_string() {
    assert_eq!(created::date_string(0), "Thu Jan 01 1970");
    assert_eq!(created::date_string(951_782_400), "Tue Feb 29 2000");
    assert_eq!(created::describe(805_158_066, 1_563_208_000 + 3 * 31_556_952), "Mon Jul 15 2019 3 years ago");
}

#[test]
fn creation_date_result_names_the_asker() {
    let asker = Asker { id: 805_158_066, first_name: "A<B", last_name: Some("C") };
    let now = 1_563_208_000 + 3 * 31_556_952;
    let Some(Followup::Edit(post)) = utilities::chosen("info_complete_TG", "", &asker, BOT, now) else {
        panic!("edit expected")
    };
    assert!(post.html.ends_with(
        "👤 You\n ├ id: 805158066\n ├ first_name: A&lt;B\n ├ last_name: C\n └ registered: Approximately Mon Jul 15 2019 \
         3 years ago"
    ));
}

fn text<'a>(answer: &'a Answer, id: &str) -> &'a betterusebot::core::answer::Post {
    let article = answer.results.iter().find(|a| a.id == id).expect("result present");
    let Content::Text(post) = &article.content else { panic!("text result expected") };
    post
}

#[test]
fn stickers_go_before_the_coin_dice_and_dart_texts() {
    let coin = utilities::roll_sticker("rand coni head").expect("coin sticker");
    assert_eq!((coin.id.as_str(), coin.set, coin.emoji.as_str()), ("rand coin head", RollSet::Coin, "🪙"));
    let dice = utilities::roll_sticker("roll dice 1").expect("dice sticker");
    assert_eq!((dice.id.as_str(), dice.set, dice.emoji.as_str()), ("rand dice 1", RollSet::Dice, "2\u{20e3}"));
    let dart = utilities::roll_sticker("throw dart 5").expect("dart sticker");
    assert_eq!((dart.id.as_str(), dart.set, dart.emoji.as_str()), ("rand dart 5", RollSet::Dart, "6\u{20e3}"));
    for id in ["rand coin tail", "throw dart 6", "roll dice x", "clappy"] {
        assert_eq!(utilities::roll_sticker(id), None, "{id}");
    }
}

#[test]
fn a_link_query_adds_the_link_expander() {
    let answer = utilities::answer("https://t.me/durov", TAILS, &ASKER);
    let ids = ids(&answer);
    let at = ids.iter().position(|&id| id == "unshortlongurls").expect("link expander");
    assert_eq!(ids[at - 1..=at + 1], ["morsecode", "unshortlongurls", "moshanampublicstuff"]);
    let received = "<b>Received <a href=\"https://t.me/durov\">URL</a>, <i>Please Wait</i></b>";
    for id in ["unshortlongurls", "moshanampublicstuff"] {
        assert_eq!(text(&answer, id).html, received);
        assert_eq!(text(&answer, id).preview, Preview::Url("https://t.me/durov".to_string()));
    }
    let plain = utilities::answer("sos", TAILS, &ASKER);
    assert_eq!(text(&plain, "moshanampublicstuff").html, "<b>Received URL, <i>Please Wait</i></b>");
    assert_eq!(text(&plain, "moshanampublicstuff").preview, Preview::Off);
    assert_eq!(html(&plain, "currency"), "<b>Convert sos</b>");
    for data in ["unshortlongurls", "moshanampublicstuff", "currency"] {
        assert_eq!(utilities::press(data, None), Some(PressReply::default()));
    }
}

#[test]
fn urls_and_hosts() {
    for url in ["https://t.me/durov", "HTTP://example.com/a?b=c"] {
        assert!(utilities::is_url(url), "{url}");
    }
    for text in ["https://", "https:///x", "hello", "https://a b", "t.me/durov"] {
        assert!(!utilities::is_url(text), "{text}");
    }
    for host in ["example.com", "t.me", "8.8.8.8", "[2606:4700::1111]"] {
        assert!(utilities::public_host(host), "{host}");
    }
    for host in [
        "localhost",
        "api.localhost",
        "printer.local",
        "127.0.0.1",
        "10.1.2.3",
        "172.16.0.1",
        "192.168.0.1",
        "169.254.169.254",
        "100.64.0.1",
        "0.0.0.0",
        "[::1]",
        "[fd00::1]",
        "[fe80::1]",
        "[::ffff:7f00:1]",
        "2130706433",
        "",
    ] {
        assert!(!utilities::public_host(host), "{host}");
    }
}

#[test]
fn expanding_shows_where_a_link_leads_or_the_original_apology() {
    let link = "https://bit.ly/x";
    let post = utilities::expanded(link, Ok((200, "https://example.com/page".to_string())));
    assert_eq!(post.html, "🔗 <b>Expanded</b> <a href=\"https://bit.ly/x\">link</a>\n\nhttps://example.com/page");
    assert_eq!(post.preview, Preview::Url("https://example.com/page".to_string()));
    let sorry =
        "<b>Sorry, I couldn't expand that <a href=\"https://bit.ly/x\">link</a>. It might be broken or offline.</b>";
    assert_eq!(utilities::expanded(link, Err(Failure::Network)).html, sorry);
    assert_eq!(utilities::expanded(link, Ok((404, link.to_string()))).html, sorry);
    let same = utilities::expanded("https://example.com", Ok((200, "https://example.com/".to_string())));
    assert!(same.html.starts_with("🔗 <b>Not a short link</b>"));
    assert_eq!(utilities::chosen("unshortlongurls", link, &ASKER, BOT, NOW), Some(Followup::Expand(link.to_string())));
}

#[test]
fn conversions_read_amounts_and_codes_in_any_order() {
    let conversion = |amount: &str, from: &str, to: &str| Conversion {
        amount: amount.to_string(),
        from: from.to_string(),
        to: to.to_string(),
    };
    assert_eq!(utilities::conversion("100 usd to eur"), Some(conversion("100", "USD", "EUR")));
    assert_eq!(utilities::conversion("usd eur"), Some(conversion("1", "USD", "EUR")));
    assert_eq!(utilities::conversion("USD in EUR 1,000.5"), Some(conversion("1000.5", "USD", "EUR")));
    assert_eq!(utilities::conversion("1 BTC = USD"), Some(conversion("1", "BTC", "USD")));
    for bad in ["hello", "usd", "usd eur gbp", "100 usd 5 eur", "-5 usd eur", "100 dollars to euro"] {
        assert_eq!(utilities::conversion(bad), None, "{bad}");
    }
    let request = utilities::rate_request(&conversion("1", "USD", "EUR"));
    assert_eq!(request.url, "https://api.frankfurter.dev/v2/rate/USD/EUR");
    assert_eq!(request.keep_secs, 600);
    let Some(Followup::Edit(post)) = utilities::chosen("currency", "hello", &ASKER, BOT, NOW) else {
        panic!("edit expected")
    };
    assert_eq!(post.html, "INvalid expreSSion <code>hello</code>");
    let chosen = utilities::chosen("currency", "usd eur", &ASKER, BOT, NOW);
    assert_eq!(chosen, Some(Followup::Currency(conversion("1", "USD", "EUR"))));
}

#[test]
fn converted_rates_are_multiplied_and_unknown_codes_are_invalid() {
    let body = r#"{"date":"2026-11-27","base":"USD","quote":"EUR","rate":0.9116}"#;
    let ok = Response { status: 200, body: body.as_bytes().to_vec(), ..Response::default() };
    let conversion = utilities::conversion("100 usd to eur").expect("conversion");
    assert_eq!(
        utilities::converted("100 usd to eur", &conversion, Ok(&ok)).html,
        "💱 <b>100 USD</b> = <b>91.16 EUR</b>\n<i>1 USD = 0.9116 EUR, rate of 2026-11-27</i>\n\
         <a href=\"https://frankfurter.dev\">Frankfurter</a>"
    );
    let tiny = Response { status: 200, body: br#"{"date":"d","rate":0.00001234}"#.to_vec(), ..Response::default() };
    let one = utilities::conversion("jpy btc").expect("conversion");
    assert!(utilities::converted("jpy btc", &one, Ok(&tiny)).html.contains("<b>0.00001234 BTC</b>"));
    let unknown = Response { status: 422, ..Response::default() };
    assert_eq!(
        utilities::converted("usd abc", &conversion, Ok(&unknown)).html,
        "INvalid expreSSion <code>usd abc</code>"
    );
    let slow = utilities::converted("usd eur", &conversion, Err(Failure::Timeout)).html;
    assert_eq!(slow, "⚠️ Could not convert <code>usd eur</code>: the site is slow, try again.");
}

#[test]
fn morse_audio_is_an_eight_bit_wav_named_like_the_original() {
    let Some(Followup::Morse { caption, audio }) = utilities::chosen("morsecode", "sos", &ASKER, BOT, NOW) else {
        panic!("morse expected")
    };
    assert_eq!(caption, utilities::morse_caption("sos", "... --- ..."));
    assert_eq!(audio.code, "... --- ...");
    assert_eq!(audio.file_name, "@betterusebot.wav");
    assert_eq!(audio.title, "@betterusebot ... --- ...");
    assert_eq!(audio.performer, "sos @betterusebot");
    // s = 5 units, letter gap 3, o = 11, gap 3, s = 5: 27 units of 480 samples.
    let wav = utilities::morse_wav(&audio.code);
    assert_eq!(wav.len(), 44 + 27 * 480);
    assert_eq!(&wav[..4], b"RIFF");
    assert_eq!(&wav[8..16], b"WAVEfmt ");
    assert_eq!(u32::from_le_bytes(wav[24..28].try_into().unwrap()), 8000);
    assert_eq!(u16::from_le_bytes(wav[34..36].try_into().unwrap()), 8);
    assert_eq!(u32::from_le_bytes(wav[40..44].try_into().unwrap()), 27 * 480);
    assert_eq!(wav[44], 128);
    assert_eq!(wav[44 + 100], 224);
    assert!(wav[44 + 480..44 + 960].iter().all(|&sample| sample == 128));
    assert_eq!(utilities::morse_seconds(&audio.code), 2);
    assert_eq!(utilities::morse_seconds(""), 1);
}

#[test]
fn public_channel_links_are_read_or_explained() {
    let durov = PostLink { url: "https://t.me/durov/123".to_string(), channel: "durov".to_string(), id: 123 };
    assert_eq!(utilities::post_link("https://t.me/durov/123"), Some(durov.clone()));
    let telegram = utilities::post_link("telegram.me/s/Telegram/5?single").expect("link");
    assert_eq!((telegram.channel.as_str(), telegram.id), ("Telegram", 5));
    for bad in ["https://t.me/c/1234567/4", "https://t.me/durov", "https://example.com/durov/1", "t.me/durov/0"] {
        assert_eq!(utilities::post_link(bad), None, "{bad}");
    }
    let chosen = utilities::chosen("moshanampublicstuff", "https://t.me/durov/123", &ASKER, BOT, NOW);
    assert_eq!(chosen, Some(Followup::ChannelPost(durov.clone())));
    let Some(Followup::Edit(usage)) = utilities::chosen("moshanampublicstuff", "hello", &ASKER, BOT, NOW) else {
        panic!("edit expected")
    };
    assert!(usage.html.starts_with("<b>Send a public channel post link</b>"));
    let refused = utilities::channel_post_failed(&durov, "CHANNEL_PRIVATE").html;
    assert!(refused.contains("The channel is private") && refused.ends_with("<code>CHANNEL_PRIVATE</code>"));
}
