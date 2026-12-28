//! `SimpleDateFormat`'s parse against the generated table
//! (`miscellaneous/date_locales.rs`), in every locale JDK 21 and 25 agree on
//! (`GenAnalysisDateLocales.java`'s `dates.txt`) and, as JDK 25 alone
//! answers, in all 1,151 of the table's (`dates_jdk25.txt`, no text left out
//! for its spaces; `scripts/check-date-locales-jdk25.sh`).

use crate::support;

use lucene_analysis::miscellaneous::{DateLocale, SimpleDateFormat};
use support::unesc;

/// Every row of `analysis_date_locales/<file>` parsed as Java did: the
/// number of rows, and the tags they name.
fn run(file: &str) -> (usize, std::collections::BTreeSet<String>) {
    let text = std::fs::read_to_string(support::data_dir("analysis_date_locales") + file).unwrap();
    check_rows(file, &text).unwrap_or_else(|e| panic!("{e}"))
}

fn check_rows(
    file: &str,
    text: &str,
) -> Result<(usize, std::collections::BTreeSet<String>), String> {
    let (mut rows, mut failures) = (0, Vec::new());
    let mut tags = std::collections::BTreeSet::new();
    for (index, line) in text.lines().enumerate() {
        let f: Vec<&str> = line.split('\t').collect();
        if f.len() != 4 {
            return Err(format!(
                "{file}:{}: expected four tab-separated columns, got {}",
                index + 1,
                f.len()
            ));
        }
        let (tag, pattern, input, want) = (f[0], unesc(f[1]), unesc(f[2]), f[3]);
        let locale =
            DateLocale::for_language_tag(tag).unwrap_or_else(|| panic!("{tag} has no data"));
        assert_eq!(locale.tag(), tag);
        tags.insert(tag.to_string());
        let format = if pattern == "DEFAULT" {
            SimpleDateFormat::date_instance(locale)
        } else {
            SimpleDateFormat::with_locale(&pattern, locale).unwrap()
        };
        let got = format.parse(&input).map_or(-1, |e| e as i64).to_string();
        if got != want && failures.len() < 40 {
            failures.push(format!(
                "{file}:{}: {tag} {pattern:?} {input:?}: java {want}, rust {got}",
                index + 1
            ));
        }
        rows += 1;
    }
    if failures.is_empty() {
        Ok((rows, tags))
    } else {
        Err(failures.join("\n"))
    }
}

#[test]
fn every_locale_parses_as_java() {
    let (rows, tags) = run("dates.txt");
    assert!(rows > 20_000, "{rows}");
    // Every locale of the list resolves (a few have no row: their one text
    // was left out and their record had its battery under another tag).
    let corpus = support::corpus("date-locales.txt");
    assert!(corpus
        .iter()
        .all(|t| DateLocale::for_language_tag(t).is_some_and(|l| l.tag() == t)));
    assert!(
        tags.len() + 40 > corpus.len(),
        "{} of {}",
        tags.len(),
        corpus.len()
    );
}

/// JDK 25's behaviour where JDK 21's differs: every locale of the table,
/// space separators included.
#[test]
fn every_available_locale_parses_as_jdk_25() {
    let (rows, tags) = run("dates_jdk25.txt");
    assert!(rows > 30_000, "{rows}");
    assert_eq!(tags.len(), 1151);
}

/// What a tag resolves to: `Locale.Builder`'s canonical form, the table's
/// locales only.
#[test]
fn tags_resolve_as_the_locale_builder_does() {
    for (tag, want) in [
        ("EN", Some("en")),
        ("en-us", Some("en-US")),
        ("zh-hant-tw", Some("zh-Hant-TW")),
        ("zh-yue-hk", Some("yue-HK")),
        ("iw", Some("he")),
        ("in-id", Some("id-ID")),
        ("ji", Some("yi")),
        ("und", Some("und")),
        ("es-419", Some("es-419")),
        ("th-TH", Some("th-TH")),
        ("en-Latn", None),
        ("en-US-u-nu-thai", None),
        ("de-1996", None),
        ("x-foo", None),
        ("ja-JP-u-ca-japanese", None),
    ] {
        assert_eq!(
            DateLocale::for_language_tag(tag).map(|l| l.tag()),
            want,
            "{tag}"
        );
    }
    assert_eq!(DateLocale::english().default_pattern(), "MMM d, y");
    assert_eq!(format!("{:?}", DateLocale::english()), "DateLocale(\"en\")");
}

/// JDK 25's data where JDK 21's differs (left out of the fixture).
#[test]
fn jdk_25_data() {
    let de = DateLocale::for_language_tag("de").unwrap();
    // CLDR's stand-alone abbreviations for `L`, the format ones' for `M`.
    let l = SimpleDateFormat::with_locale("LLL", de).unwrap();
    let m = SimpleDateFormat::with_locale("MMM", de).unwrap();
    let dm = SimpleDateFormat::with_locale("d MMM", de).unwrap();
    assert_eq!((l.parse("Sept."), m.parse("Sept.")), (Some(5), Some(3)));
    assert_eq!((dm.parse("1 Sept."), dm.parse("1 Sep")), (Some(7), None));
    // Adlam's case pairs are supplementary: compared as code points.
    let ff = SimpleDateFormat::with_locale("a", DateLocale::for_language_tag("ff-Adlm").unwrap())
        .unwrap();
    assert_eq!(ff.parse("\u{1E922}\u{1E930}"), Some(4));
    let sv = DateLocale::for_language_tag("sv").unwrap();
    let y = SimpleDateFormat::with_locale("y", sv).unwrap();
    assert_eq!((y.parse("\u{2212}12"), y.parse("-12")), (Some(3), None));
    assert_eq!(y.parse("1\u{d7}10^\u{2212}2"), Some(7));
}

#[test]
fn adlam_month_offsets_count_utf16_units_and_stop_before_the_suffix() {
    let locale = DateLocale::for_language_tag("ff-Adlm").unwrap();
    let month = SimpleDateFormat::with_locale("MMMM", locale).unwrap();
    // The JDK 25 corpus includes both a full month and a shared prefix.
    let name = "𞤅𞤭𞤤𞤼𞤮";
    assert_eq!(month.parse(&format!("{name}!")), Some(10));
    assert_eq!(month.parse("𞤅"), None);
    assert_eq!(month.parse(name), Some(name.encode_utf16().count()));
}

#[test]
fn numeric_fields_after_an_adlam_month_use_the_complete_name() {
    let locale = DateLocale::for_language_tag("ff-Adlm").unwrap();
    let date = SimpleDateFormat::with_locale("d MMM y", locale).unwrap();
    let input = "27 𞤅𞤭𞤤𞤼𞤮 1893";
    let parsed = date.parse_fields(&format!("{input}, next")).unwrap();
    assert_eq!(parsed.end, input.encode_utf16().count());
    let fields: Vec<_> = parsed
        .numeric
        .iter()
        .map(|n| (n.letter, n.value, n.two_digits))
        .collect();
    assert_eq!(fields, [(b'd', 27, true), (b'y', 1893, false)]);
    assert!(date.parse_fields("27 𞤅 1893").is_none());
}

#[test]
fn a_bad_locale_row_names_its_location_and_the_utf16_offset_difference() {
    let rows = "en-US\tDEFAULT\tOct 3, 2077\t11\nff-Adlm\tMMMM\t𞤅𞤭𞤤𞤼𞤮\t5";
    let error = check_rows("dates.tsv", rows).unwrap_err();
    assert!(error.starts_with("dates.tsv:2: ff-Adlm"));
    assert!(error.contains("java 5, rust 10"));
    let malformed = check_rows("dates.tsv", "en-US\tDEFAULT\t").unwrap_err();
    assert!(malformed.contains("dates.tsv:1: expected four tab-separated columns"));
}
