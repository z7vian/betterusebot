use betterusebot::core::answer::{Answer, Content};
use betterusebot::core::created;
use betterusebot::core::screen::Action;
use betterusebot::core::utilities::{self, Asker, FileLocation, Followup, InlineId, PressReply, Roll, UniqueLocation};

const ASKER: Asker<'static> = Asker { id: 5_000_000_001, first_name: "Ann", last_name: None };
const HEADS: Roll = Roll { heads: true, dice: 2, dart: 3 };
const TAILS: Roll = Roll { heads: false, dice: 6, dart: 1 };
const NOW: i64 = 1_800_000_000;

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
            "calculator",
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
    assert_eq!(ids.len(), 22);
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
    let Some(Followup::Edit(post)) = utilities::chosen("calculator", "(2+2)*3", &ASKER, NOW) else {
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
    let Some(Followup::Edit(post)) = utilities::chosen("info_complete_TG", "", &asker, 1_563_208_000 + 3 * 31_556_952)
    else {
        panic!("edit expected")
    };
    assert!(post.html.ends_with(
        "👤 You\n ├ id: 805158066\n ├ first_name: A&lt;B\n ├ last_name: C\n └ registered: Approximately Mon Jul 15 2019 \
         3 years ago"
    ));
}
