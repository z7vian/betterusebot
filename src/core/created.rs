//! A guess of when a Telegram account was made, from its user id: ids grow over time, so the date is interpolated
//! between ids whose creation dates are known.

// Points from https://github.com/wjclub/telegram-bot-getids/blob/master/src/ages.json, under this license:
//
// MIT License. Copyright (c) 2019 Jonas Zohren.
// Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated
// documentation files (the "Software"), to deal in the Software without restriction, including without limitation
// the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and
// to permit persons to whom the Software is furnished to do so, subject to the following conditions:
// The above copyright notice and this permission notice shall be included in all copies or substantial portions of
// the Software.
// THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO
// THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
// AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF
// CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS
// IN THE SOFTWARE.
const POINTS: [(i64, i64); 48] = [
    (2_768_409, 1_383_264_000),
    (7_679_610, 1_388_448_000),
    (11_538_514, 1_391_212_000),
    (15_835_244, 1_392_940_000),
    (23_646_077, 1_393_459_000),
    (38_015_510, 1_393_632_000),
    (44_634_663, 1_399_334_000),
    (46_145_305, 1_400_198_000),
    (54_845_238, 1_411_257_000),
    (63_263_518, 1_414_454_000),
    (101_260_938, 1_425_600_000),
    (101_323_197, 1_426_204_000),
    (103_151_531, 1_433_376_000),
    (103_258_382, 1_432_771_000),
    (109_393_468, 1_439_078_000),
    (111_220_210, 1_429_574_000),
    (112_594_714, 1_439_683_000),
    (116_812_045, 1_437_696_000),
    (122_600_695, 1_437_782_000),
    (124_872_445, 1_439_856_000),
    (125_828_524, 1_444_003_000),
    (130_029_930, 1_441_324_000),
    (133_909_606, 1_444_176_000),
    (143_445_125, 1_448_928_000),
    (148_670_295, 1_452_211_000),
    (152_079_341, 1_453_420_000),
    (157_242_073, 1_446_768_000),
    (171_295_414, 1_457_481_000),
    (181_783_990, 1_460_246_000),
    (222_021_233, 1_465_344_000),
    (225_034_354, 1_466_208_000),
    (278_941_742, 1_473_465_000),
    (285_253_072, 1_476_835_000),
    (294_851_037, 1_479_600_000),
    (297_621_225, 1_481_846_000),
    (328_594_461, 1_482_969_000),
    (337_808_429, 1_487_707_000),
    (341_546_272, 1_487_782_000),
    (352_940_995, 1_487_894_000),
    (369_669_043, 1_490_918_000),
    (400_169_472, 1_501_459_000),
    (805_158_066, 1_563_208_000),
    (1_974_255_900, 1_634_000_000),
    (5_795_034_000, 1_662_076_800),
    (6_227_468_000, 1_679_270_400),
    (7_583_599_300, 1_739_664_000),
    (7_947_063_900, 1_754_092_800),
    (8_235_679_900, 1_758_758_400),
];

const WEEKDAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
const DAY: i64 = 86_400;

/// The guessed creation time in unix seconds; ids outside the known range get the nearest known date.
pub fn guess(user_id: i64) -> i64 {
    let [first, .., last] = POINTS;
    if user_id <= first.0 {
        return first.1;
    }
    if user_id >= last.0 {
        return last.1;
    }
    let upper = POINTS.partition_point(|&(id, _)| id < user_id);
    let (low_id, low_date) = POINTS[upper - 1];
    let (high_id, high_date) = POINTS[upper];
    low_date + (user_id - low_id) * (high_date - low_date) / (high_id - low_id)
}

/// How sure [`guess`] is: `Before` and `After` when the id lies outside the known range.
pub fn qualifier(user_id: i64) -> &'static str {
    let [first, .., last] = POINTS;
    if user_id < first.0 {
        "Before"
    } else if user_id > last.0 {
        "After"
    } else {
        "Approximately"
    }
}

/// The guessed date as JavaScript's `Date.toDateString` (UTC) and how long ago it was, e.g.
/// `Thu Aug 24 2023 3 years ago`.
pub fn describe(user_id: i64, now_unix: i64) -> String {
    let created = guess(user_id);
    format!("{} {}", date_string(created), ago(now_unix - created))
}

/// `Thu Aug 24 2023` for a unix time, in UTC.
pub fn date_string(unix: i64) -> String {
    let days = unix.div_euclid(DAY);
    let (year, month, day) = civil_from_days(days);
    let weekday = WEEKDAYS[usize::try_from((days + 4).rem_euclid(7)).unwrap_or(0)];
    let month = MONTHS[usize::try_from(month - 1).unwrap_or(0)];
    format!("{weekday} {month} {day:02} {year}")
}

/// Rounded like `moment.js` `fromNow`: days, then months, then years.
fn ago(seconds: i64) -> String {
    let days = seconds.max(0) / DAY;
    if days < 26 {
        return match days {
            0 => "today".to_string(),
            1 => "a day ago".to_string(),
            _ => format!("{days} days ago"),
        };
    }
    if days < 320 {
        let months = (days * 2 + 30) / 61;
        return if months <= 1 { "a month ago".to_string() } else { format!("{months} months ago") };
    }
    let years = (days * 400 + 73_048) / 146_097;
    if years <= 1 { "a year ago".to_string() } else { format!("{years} years ago") }
}

/// Year, month (1–12) and day of a count of days since 1970-01-01 (Howard Hinnant's `civil_from_days`).
pub fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let shifted = days + 719_468;
    let era = shifted.div_euclid(146_097);
    let day_of_era = shifted.rem_euclid(146_097);
    let year_of_era = (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let march_month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * march_month + 2) / 5 + 1;
    let month = if march_month < 10 { march_month + 3 } else { march_month - 9 };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    (year, month, day)
}
