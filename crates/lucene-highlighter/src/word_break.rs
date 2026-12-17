//! `BreakIterator.getWordInstance(Locale.ROOT)` and `getSentenceInstance(Locale.ROOT)`
//! of the JDK -- the legacy
//! rule-based word iterator, which is not UAX #29's: `e-mail`, `foo_bar`,
//! `a.b` and `2.5%` are each one word, a run of white space is one segment,
//! and a number takes a trailing `%`. Lucene's `BreakIteratorShrinkingAdjuster`
//! (`matchhighlight`) places passage edges with it.
//!
//! A character is put in one of twenty-two classes ([`class_of`]); two small
//! deterministic automata read classes, [`NEXT`] forwards from a segment's
//! first character (the last accepting state it passes names the segment's
//! end) and [`PREVIOUS`] backwards from an offset (to find a boundary to start
//! the forward scan from). The iterator keeps the JDK's own state -- the
//! cursor and the last break found -- so that `following`, `preceding` and
//! `isBoundary` give its answers even where they are quirks (an offset inside
//! a surrogate pair). The classes and the automata were read off the JDK's
//! behaviour; the tests compare `first`/`next`, `isBoundary`, `following` and
//! `preceding` with the JDK's over thousands of random strings
//! (`wordfuzz.tsv`), asked of fresh and of reused iterators.
//!
//! Offsets are UTF-16 code units, as `String` indexes. `Character.getType`
//! is Unicode 16 here, the JDK 21 that generated the fixtures Unicode 15: a
//! character added since is a symbol to the JDK and may be a letter here.

use lucene_analysis::java_character as jc;

/// The number of character classes.
const CLASSES: usize = 22;

/// Class of a character no rule names: symbols, punctuation, unassigned.
const OTHER: usize = 20;

/// `BreakIterator.DONE`.
const DONE: i64 = -1;

/// What the end of the text reads as (`CharacterIterator.DONE`).
const END_CHAR: u32 = 0xFFFF;

/// Forward automaton: the next state for a class, in each state. Row 0 is
/// the stop state; row 1 is the start. Zero is "stop".
///
/// Classes: 0 control, 1 kana combining mark, 2 `.`, 3 ideograph, 4 letter
/// (or spacing mark), 5 danda, 6 post-number sign (`%`, `&`, cent, per
/// mille), 7 CR, 8 `"` and `'`, 9 pre-number sign (currency, `#`), 10 kana
/// punctuation, 11 other mark, 12 digit, 13 space, 14 hiragana, 15 katakana,
/// 16 line separator (LF, FF, U+2028, U+2029), 17 tab, 18 soft hyphen,
/// 19 `,` (and U+066B), 20 anything else, 21 dash or connector (`-`, `_`).
///
/// States: 3 is a word and 6 a number (`4` and `7` wait for a letter or a
/// digit, `5` follows a danda), 8 a run of white space, 2, 9 and 16 close a
/// segment at once or after combining marks, 12 .. 19 are runs of kana and
/// ideographs.
const NEXT: [[u8; CLASSES]; 20] = [
    [
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    ],
    [
        2, 12, 14, 15, 3, 16, 16, 9, 16, 14, 17, 2, 6, 8, 18, 19, 2, 8, 2, 16, 16, 16,
    ],
    [
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    ],
    [
        0, 3, 4, 0, 3, 5, 0, 0, 4, 0, 0, 3, 6, 0, 0, 0, 0, 0, 4, 0, 0, 4,
    ],
    [
        0, 0, 0, 0, 3, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    ],
    [
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 6, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    ],
    [
        0, 6, 7, 0, 3, 0, 2, 0, 7, 0, 0, 6, 6, 0, 0, 0, 0, 0, 0, 7, 0, 0,
    ],
    [
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 6, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    ],
    [
        0, 8, 0, 0, 0, 0, 0, 9, 0, 0, 0, 8, 0, 8, 0, 0, 2, 8, 0, 0, 0, 0,
    ],
    [
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2, 0, 0, 0, 0, 0,
    ],
    [
        0, 10, 0, 0, 0, 0, 0, 0, 0, 0, 10, 0, 0, 0, 0, 10, 0, 0, 0, 0, 0, 0,
    ],
    [
        0, 11, 0, 0, 0, 0, 0, 0, 0, 0, 11, 0, 0, 0, 11, 0, 0, 0, 0, 0, 0, 0,
    ],
    [
        0, 12, 0, 0, 0, 0, 0, 0, 0, 0, 12, 0, 0, 0, 11, 10, 0, 0, 0, 0, 0, 0,
    ],
    [
        0, 0, 0, 13, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    ],
    [
        0, 16, 0, 0, 0, 0, 0, 0, 0, 0, 0, 16, 6, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    ],
    [
        0, 16, 0, 13, 0, 0, 0, 0, 0, 0, 0, 16, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    ],
    [
        0, 16, 0, 0, 0, 0, 0, 0, 0, 0, 0, 16, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    ],
    [
        0, 17, 0, 0, 0, 0, 0, 0, 0, 0, 12, 16, 0, 0, 11, 10, 0, 0, 0, 0, 0, 0,
    ],
    [
        0, 18, 0, 0, 0, 0, 0, 0, 0, 0, 11, 16, 0, 0, 11, 0, 0, 0, 0, 0, 0, 0,
    ],
    [
        0, 19, 0, 0, 0, 0, 0, 0, 0, 0, 10, 16, 0, 0, 0, 10, 0, 0, 0, 0, 0, 0,
    ],
];

/// Whether a segment may end after the forward state.
const ENDS: [bool; 20] = [
    false, true, true, true, false, true, true, false, true, true, true, true, true, true, true,
    true, true, true, true, true,
];

/// Backward automaton: the same classes, read from an offset towards the
/// start; stop (0) when a boundary is certain.
const PREVIOUS: [[u8; CLASSES]; 15] = [
    [
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    ],
    [
        2, 3, 4, 5, 6, 7, 8, 9, 4, 2, 10, 3, 11, 9, 12, 13, 14, 9, 7, 8, 2, 7,
    ],
    [
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    ],
    [
        0, 3, 4, 5, 6, 7, 8, 0, 4, 2, 10, 3, 11, 9, 12, 13, 0, 9, 0, 8, 2, 7,
    ],
    [
        0, 3, 0, 0, 6, 0, 0, 0, 0, 0, 0, 3, 11, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    ],
    [
        0, 0, 0, 5, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    ],
    [
        0, 3, 4, 0, 6, 0, 0, 0, 4, 0, 0, 3, 11, 0, 0, 0, 0, 0, 7, 0, 0, 7,
    ],
    [
        0, 3, 0, 0, 6, 0, 0, 0, 0, 0, 0, 3, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    ],
    [
        0, 3, 0, 0, 0, 0, 0, 0, 0, 0, 0, 3, 11, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    ],
    [
        0, 3, 0, 0, 0, 0, 0, 0, 0, 0, 0, 3, 0, 9, 0, 0, 0, 9, 0, 0, 0, 0,
    ],
    [
        0, 3, 0, 0, 0, 0, 0, 0, 0, 0, 10, 0, 0, 0, 12, 13, 0, 0, 0, 0, 0, 0,
    ],
    [
        0, 3, 4, 0, 6, 7, 0, 0, 4, 2, 0, 3, 11, 0, 0, 0, 0, 0, 0, 8, 0, 0,
    ],
    [
        0, 3, 0, 0, 0, 0, 0, 0, 0, 0, 10, 0, 0, 0, 12, 0, 0, 0, 0, 0, 0, 0,
    ],
    [
        0, 3, 0, 0, 0, 0, 0, 0, 0, 0, 10, 0, 0, 0, 0, 13, 0, 0, 0, 0, 0, 0,
    ],
    [
        0, 3, 0, 0, 0, 0, 0, 9, 0, 0, 0, 3, 0, 9, 0, 0, 0, 9, 0, 0, 0, 0,
    ],
];

/// Which of the JDK's two rule sets an iterator reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// `getWordInstance`.
    Word,
    /// `getSentenceInstance`.
    Sentence,
}

/// One rule set: the automata and the classifier.
struct Rules {
    classes: usize,
    next: &'static [u8],
    ends: &'static [bool],
    lookahead: &'static [bool],
    previous: &'static [u8],
    class_of: fn(u32) -> Option<usize>,
}

impl Kind {
    fn rules(self) -> Rules {
        match self {
            Kind::Word => Rules {
                classes: CLASSES,
                next: NEXT.as_flattened(),
                ends: &ENDS,
                lookahead: &[false; 20],
                previous: PREVIOUS.as_flattened(),
                class_of,
            },
            Kind::Sentence => Rules {
                classes: SENTENCE_CLASSES,
                next: SENTENCE_NEXT.as_flattened(),
                ends: &SENTENCE_ENDS,
                lookahead: &SENTENCE_LOOKAHEAD,
                previous: SENTENCE_PREVIOUS.as_flattened(),
                class_of: sentence_class_of,
            },
        }
    }
}

/// The class of one code point. `None` is a character the rules skip
/// (an invisible format character inside a segment).
fn class_of(cp: u32) -> Option<usize> {
    match cp {
        0xAD => return Some(18),
        0x2E => return Some(2),
        0x2C | 0x66B => return Some(19),
        0x22 | 0x27 => return Some(8),
        0x0D => return Some(7),
        0x09 => return Some(17),
        0x0A | 0x0C | 0x2028 | 0x2029 => return Some(16),
        0x964 | 0x965 => return Some(5),
        0x3099 | 0x309A => return Some(1),
        0x309B | 0x309C | 0x30FB | 0x30FC => return Some(10),
        0x3041..=0x3094 | 0x309D | 0x309E => return Some(14),
        0x30A1..=0x30FA | 0x30FD | 0x30FE => return Some(15),
        0x25 | 0x26 | 0xA2 | 0x66A | 0x2030 | 0x2031 => return Some(6),
        0x2027 => return Some(21),
        0x23 => return Some(9),
        _ => {}
    }
    let t = jc::get_type(cp);
    if t == jc::FORMAT {
        // the rules ignore a format character only in the BMP
        return if cp < 0x10000 { None } else { Some(0) };
    }
    Some(match t {
        jc::CONTROL => 0,
        _ if matches!(cp, 0x3005 | 0x4E00..=0x9FA5 | 0xF900..=0xFA2D) => 3,
        jc::UPPERCASE_LETTER
        | jc::LOWERCASE_LETTER
        | jc::TITLECASE_LETTER
        | jc::MODIFIER_LETTER
        | jc::OTHER_LETTER
        | jc::COMBINING_SPACING_MARK => 4,
        jc::NON_SPACING_MARK | jc::ENCLOSING_MARK => 11,
        jc::DECIMAL_DIGIT_NUMBER | jc::LETTER_NUMBER | jc::OTHER_NUMBER => 12,
        jc::SPACE_SEPARATOR => 13,
        jc::CURRENCY_SYMBOL => 9,
        jc::DASH_PUNCTUATION | jc::CONNECTOR_PUNCTUATION => 21,
        _ => OTHER,
    })
}

/// The sentence iterator's classes: 0 `,`, 1 U+2029, 2 `.` (and U+FF0E),
/// 3 `"` and `'`, 4 `!` `?` and the ideographic full stop (and full-width
/// forms), 5 upper-case, titlecase, modifier and other letters, 6 lower-case
/// letters, 7 danda, 8 anything else, 9 digits, 10 closing punctuation and
/// final quotes, 11 opening punctuation and initial quotes, 12 white space
/// and line breaks; marks and format characters are skipped.
const SENTENCE_CLASSES: usize = 13;

/// Forward automaton of the sentence rules, as [`NEXT`].
const SENTENCE_NEXT: [[u8; SENTENCE_CLASSES]; 13] = [
    [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    [1, 2, 5, 1, 11, 1, 1, 3, 1, 1, 1, 1, 1],
    [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 3],
    [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    [1, 2, 5, 9, 11, 1, 1, 8, 8, 1, 5, 8, 6],
    [1, 2, 5, 8, 11, 4, 1, 8, 8, 1, 1, 8, 7],
    [1, 2, 5, 10, 11, 4, 4, 10, 10, 1, 1, 10, 7],
    [1, 2, 5, 8, 11, 4, 4, 8, 8, 1, 1, 8, 1],
    [1, 2, 5, 9, 11, 4, 4, 10, 10, 1, 5, 10, 6],
    [0, 0, 0, 8, 0, 4, 4, 8, 8, 0, 0, 8, 0],
    [0, 2, 11, 11, 11, 0, 0, 0, 0, 0, 11, 0, 12],
    [0, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 12],
];

const SENTENCE_ENDS: [bool; 13] = [
    false, true, true, true, true, false, false, false, false, false, false, true, true,
];

/// States that only mark a possible end: the break is taken when a later
/// state ends (`handleNext`'s lookahead).
const SENTENCE_LOOKAHEAD: [bool; 13] = [
    false, false, false, false, true, true, true, true, false, true, false, false, false,
];

const SENTENCE_PREVIOUS: [[u8; SENTENCE_CLASSES]; 11] = [
    [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    [9, 10, 10, 10, 10, 9, 3, 4, 4, 3, 10, 9, 10],
    [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    [9, 10, 10, 3, 2, 9, 3, 4, 4, 3, 7, 3, 5],
    [9, 10, 2, 4, 2, 9, 3, 4, 4, 3, 8, 4, 6],
    [9, 10, 10, 7, 2, 9, 3, 4, 4, 3, 7, 9, 5],
    [9, 10, 2, 8, 2, 9, 3, 4, 4, 3, 8, 9, 6],
    [9, 10, 10, 7, 2, 9, 3, 4, 4, 3, 7, 9, 10],
    [9, 10, 2, 8, 2, 9, 3, 4, 4, 3, 8, 9, 10],
    [9, 0, 10, 10, 0, 9, 3, 4, 4, 3, 10, 9, 10],
    [9, 0, 10, 10, 10, 9, 3, 4, 4, 3, 10, 9, 10],
];

/// The sentence class of one code point; `None` is skipped.
fn sentence_class_of(cp: u32) -> Option<usize> {
    match cp {
        0x2C => return Some(0),
        0x2029 => return Some(1),
        0x2E | 0xFF0E => return Some(2),
        0x22 | 0x27 => return Some(3),
        0x21 | 0x3F | 0x3002 | 0xFF01 | 0xFF1F => return Some(4),
        0x964 | 0x965 => return Some(7),
        0x09 | 0x0A | 0x0C | 0x0D | 0x2028 => return Some(12),
        _ => {}
    }
    match jc::get_type(cp) {
        jc::UPPERCASE_LETTER | jc::TITLECASE_LETTER | jc::MODIFIER_LETTER | jc::OTHER_LETTER => {
            Some(5)
        }
        jc::LOWERCASE_LETTER => Some(6),
        jc::DECIMAL_DIGIT_NUMBER | jc::LETTER_NUMBER | jc::OTHER_NUMBER => Some(9),
        jc::END_PUNCTUATION | jc::FINAL_QUOTE_PUNCTUATION => Some(10),
        jc::START_PUNCTUATION | jc::INITIAL_QUOTE_PUNCTUATION => Some(11),
        jc::SPACE_SEPARATOR => Some(12),
        jc::NON_SPACING_MARK | jc::ENCLOSING_MARK | jc::FORMAT => None,
        _ => Some(8),
    }
}

/// `BreakIterator.getWordInstance(Locale.ROOT)` over one text.
#[derive(Debug, Clone)]
pub struct RuleBreakIterator {
    kind: Kind,
    text: Vec<u16>,
    /// The `CharacterIterator`'s position.
    pos: usize,
    /// `cachedLastKnownBreak`.
    cached_last_known_break: i64,
    /// `handleNext()` and `handlePrevious()` depend only on the cursor they start from, so their results are
    /// kept per cursor: `following`/`preceding` walk the same chain of breaks again for every match offset.
    next_memo: Vec<i32>,
    previous_memo: Vec<i32>,
    /// `handlePrevious()` runs back until its automaton dies, which for prose is often the start of the text. Its
    /// loop is a function of (cursor, state, whether the last character had a class), so where a walk passes a
    /// multiple-of-16 cursor, the outcome is kept under that key and a later walk that arrives with the same key
    /// stops there.
    previous_checkpoints: Vec<i32>,
    /// Off only in the test that checks the memo against the plain walk.
    memoize: bool,
}

/// An entry not yet computed.
const UNSET: i32 = i32::MIN;

impl RuleBreakIterator {
    /// `setText(text)`.
    pub fn word(text: &str) -> Self {
        Self::from_utf16(Kind::Word, text.encode_utf16().collect())
    }

    /// `BreakIterator.getSentenceInstance(Locale.ROOT).setText(text)`.
    pub fn sentence(text: &str) -> Self {
        Self::from_utf16(Kind::Sentence, text.encode_utf16().collect())
    }

    /// `setText` over UTF-16 code units.
    pub fn from_utf16(kind: Kind, text: Vec<u16>) -> Self {
        RuleBreakIterator {
            kind,
            text,
            pos: 0,
            cached_last_known_break: DONE,
            next_memo: Vec::new(),
            previous_memo: Vec::new(),
            previous_checkpoints: Vec::new(),
            memoize: true,
        }
    }

    /// `setText(text)` on an iterator already in use: back to the start with
    /// no break remembered.
    pub fn set_text(&mut self, text: Vec<u16>) {
        self.text = text;
        self.pos = 0;
        self.cached_last_known_break = DONE;
        self.next_memo.clear();
        self.previous_memo.clear();
        self.previous_checkpoints.clear();
    }

    /// The memo for the current text, sized on first use.
    fn memos(&mut self) {
        if self.next_memo.len() != self.text.len() + 1 {
            self.next_memo.clear();
            self.next_memo.resize(self.text.len() + 1, UNSET);
            self.previous_memo.clear();
            self.previous_memo.resize(self.text.len() + 1, UNSET);
            self.previous_checkpoints.clear();
        }
    }

    /// `current()`: the cursor.
    pub fn current(&self) -> usize {
        self.pos
    }

    /// `last()`: the end of the text.
    pub fn last(&mut self) -> usize {
        self.pos = self.text.len();
        self.pos
    }

    /// The text's length in code units.
    pub fn text_len(&self) -> usize {
        self.text.len()
    }

    // --- the CharacterIterator over the text ---------------------------

    /// `CharacterIterator.current()`.
    fn current_unit(&self) -> u32 {
        self.text.get(self.pos).map_or(END_CHAR, |&u| u32::from(u))
    }

    /// `CharacterIterator.next()`.
    fn next_unit(&mut self) -> u32 {
        if self.pos + 1 < self.text.len() {
            self.pos += 1;
            u32::from(self.text[self.pos])
        } else {
            self.pos = self.text.len();
            END_CHAR
        }
    }

    /// `CharacterIterator.previous()`.
    fn previous_unit(&mut self) -> u32 {
        if self.pos > 0 {
            self.pos -= 1;
            u32::from(self.text[self.pos])
        } else {
            END_CHAR
        }
    }

    /// `getCurrent()`: the code point at the cursor.
    fn get_current(&mut self) -> u32 {
        let ch = self.current_unit();
        if (0xD800..0xDC00).contains(&ch) && self.pos < self.text.len() {
            let lo = self.next_unit();
            self.previous_unit();
            if (0xDC00..0xE000).contains(&lo) {
                return 0x10000 + ((ch - 0xD800) << 10) + (lo - 0xDC00);
            }
        }
        ch
    }

    /// `getCurrentCodePointCount()`.
    fn current_code_point_count(&mut self) -> usize {
        let ch = self.current_unit();
        if (0xD800..0xDC00).contains(&ch) && self.pos < self.text.len() {
            let lo = self.next_unit();
            self.previous_unit();
            if (0xDC00..0xE000).contains(&lo) {
                return 2;
            }
        }
        1
    }

    /// `getNext()`: moves past the current code point and reads the next.
    fn get_next(&mut self) -> u32 {
        let end = self.text.len();
        let mut i = self.pos;
        if i == end {
            return END_CHAR;
        }
        i += self.current_code_point_count();
        if i >= end {
            return END_CHAR;
        }
        self.pos = i;
        self.get_current()
    }

    /// `getNextIndex()`: the index after the current code point.
    fn get_next_index(&mut self) -> usize {
        (self.pos + self.current_code_point_count()).min(self.text.len())
    }

    /// `getPrevious()`: moves back a code point and reads it.
    fn get_previous(&mut self) -> u32 {
        let ch = self.previous_unit();
        if (0xDC00..0xE000).contains(&ch) && self.pos > 0 {
            let hi = self.previous_unit();
            if (0xD800..0xDC00).contains(&hi) {
                return 0x10000 + ((hi - 0xD800) << 10) + (ch - 0xDC00);
            }
            self.next_unit();
        }
        ch
    }

    // --- the two automata ------------------------------------------------

    /// `handleNext()`: the end of the segment at the cursor, `DONE` at the
    /// end of the text.
    fn handle_next(&mut self) -> i64 {
        if self.pos == self.text.len() {
            return DONE;
        }
        if !self.memoize {
            return self.scan_next();
        }
        self.memos();
        let start = self.pos;
        if let Some(&m) = self.next_memo.get(start) {
            if m != UNSET {
                self.pos = usize::try_from(m).unwrap_or(0);
                return i64::from(m);
            }
        }
        let result = self.scan_next();
        self.next_memo[start] = i32::try_from(result).unwrap_or(UNSET);
        result
    }

    fn scan_next(&mut self) -> i64 {
        let rules = self.kind.rules();
        let mut result = self.get_next_index();
        let mut lookahead_result = 0usize;
        let mut state = 1usize;
        let mut c = self.get_current();
        while c != END_CHAR && state != 0 {
            if let Some(class) = (rules.class_of)(c) {
                state = usize::from(rules.next[state * rules.classes + class]);
            }
            if rules.lookahead[state] {
                if rules.ends[state] {
                    result = lookahead_result;
                } else {
                    lookahead_result = self.get_next_index();
                }
            } else if rules.ends[state] {
                result = self.get_next_index();
            }
            c = self.get_next();
        }
        if c == END_CHAR && lookahead_result == self.text.len() {
            result = lookahead_result;
        }
        self.pos = result;
        i64::try_from(result).unwrap_or(i64::MAX)
    }

    /// `handlePrevious()`: a boundary at or before the cursor.
    fn handle_previous(&mut self) -> i64 {
        if !self.memoize {
            return self.scan_previous();
        }
        self.memos();
        let start = self.pos;
        if let Some(&m) = self.previous_memo.get(start) {
            if m != UNSET {
                self.pos = usize::try_from(m).unwrap_or(0);
                return i64::from(m);
            }
        }
        let result = self.scan_previous();
        self.previous_memo[start] = i32::try_from(result).unwrap_or(UNSET);
        result
    }

    fn scan_previous(&mut self) -> i64 {
        let rules = self.kind.rules();
        let stride = (rules.previous.len() / rules.classes) * 2;
        let slots = (self.text.len() >> 4) + 1;
        if self.memoize && self.previous_checkpoints.len() != slots * stride {
            self.previous_checkpoints.clear();
            self.previous_checkpoints.resize(slots * stride, UNSET);
        }
        let mut visited: Vec<usize> = Vec::new();
        let mut state = 1usize;
        let mut category: Option<usize> = Some(0);
        let mut last_category: Option<usize> = Some(0);
        let mut c = self.get_current();
        let mut hit: Option<usize> = None;
        while c != END_CHAR && state != 0 {
            if self.memoize && self.pos & 15 == 0 {
                let key = (self.pos >> 4) * stride + state * 2 + usize::from(category.is_some());
                let m = self.previous_checkpoints[key];
                if m != UNSET {
                    hit = usize::try_from(m).ok();
                    break;
                }
                visited.push(key);
            }
            last_category = category;
            category = (rules.class_of)(c);
            if let Some(class) = category {
                state = usize::from(rules.previous[state * rules.classes + class]);
            }
            c = self.get_previous();
        }
        let result = if let Some(h) = hit {
            h
        } else {
            if c != END_CHAR {
                if last_category.is_some() {
                    self.get_next();
                    self.get_next();
                } else {
                    self.get_next();
                }
            }
            self.pos
        };
        for key in visited {
            self.previous_checkpoints[key] = i32::try_from(result).unwrap_or(UNSET);
        }
        self.pos = result;
        i64::try_from(result).unwrap_or(i64::MAX)
    }

    // --- BreakIterator -----------------------------------------------------

    fn check_offset(&self, offset: usize) {
        assert!(offset <= self.text.len(), "offset out of bounds");
    }

    fn index(&self) -> i64 {
        i64::try_from(self.pos).unwrap_or(i64::MAX)
    }

    fn set_index(&mut self, at: i64) {
        self.pos = usize::try_from(at).unwrap_or(0);
    }

    /// `first()`.
    pub fn first(&mut self) -> usize {
        self.pos = 0;
        0
    }

    /// `next()`: the next boundary, `None` for `DONE`.
    #[allow(clippy::should_implement_trait)] // `BreakIterator.next`, not an `Iterator`
    pub fn next(&mut self) -> Option<usize> {
        usize::try_from(self.handle_next()).ok()
    }

    /// `previous()`: the previous boundary, `None` for `DONE`.
    pub fn previous(&mut self) -> Option<usize> {
        if self.pos == 0 {
            return None;
        }
        let start = self.index();
        let mut last_result = self.cached_last_known_break;
        if last_result >= start || last_result <= DONE {
            self.get_previous();
            last_result = self.handle_previous();
        } else {
            self.set_index(last_result);
        }
        let mut next_result = last_result;
        while next_result != DONE && next_result < start {
            last_result = next_result;
            next_result = self.handle_next();
        }
        self.set_index(last_result);
        self.cached_last_known_break = last_result;
        usize::try_from(last_result).ok()
    }

    /// `following(offset)`: the first boundary after `offset`, `None` for
    /// `DONE`.
    pub fn following(&mut self, offset: usize) -> Option<usize> {
        self.check_offset(offset);
        self.pos = offset;
        if offset == 0 {
            self.cached_last_known_break = self.handle_next();
            return usize::try_from(self.cached_last_known_break).ok();
        }
        let off = self.index();
        let mut result = self.cached_last_known_break;
        if result >= off || result <= DONE {
            result = self.handle_previous();
        } else {
            self.set_index(result);
        }
        while result != DONE && result <= off {
            result = self.handle_next();
        }
        self.cached_last_known_break = result;
        usize::try_from(result).ok()
    }

    /// `preceding(offset)`: the last boundary before `offset`, `None` for
    /// `DONE`.
    pub fn preceding(&mut self, offset: usize) -> Option<usize> {
        self.check_offset(offset);
        self.pos = offset;
        self.previous()
    }

    /// `isBoundary(offset)`.
    pub fn is_boundary(&mut self, offset: usize) -> bool {
        self.check_offset(offset);
        if offset == 0 {
            return true;
        }
        self.following(offset - 1) == Some(offset)
    }

    /// Every boundary, `first()` then `next()` until `DONE`.
    pub fn boundaries(&mut self) -> Vec<usize> {
        let mut out = vec![self.first()];
        while let Some(b) = self.next() {
            out.push(b);
        }
        out
    }
}

#[cfg(test)]
mod memo_tests {
    use super::*;

    /// The calls the highlighter makes, in an order that moves back and forth, on a memoizing and a plain iterator.
    fn same(kind: Kind, text: &str) {
        let units: Vec<u16> = text.encode_utf16().collect();
        let mut fast = RuleBreakIterator::from_utf16(kind, units.clone());
        let mut plain = RuleBreakIterator::from_utf16(kind, units.clone());
        plain.memoize = false;
        let n = units.len();
        let mut x = 12345u64;
        for i in 0..=(2 * n).min(4000) {
            x = x
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            let off = if i % 3 == 0 {
                (x >> 33) as usize % (n + 1)
            } else {
                (i / 2).min(n)
            };
            assert_eq!(
                fast.preceding(off),
                plain.preceding(off),
                "preceding({off}) in {text:?}"
            );
            assert_eq!(fast.current(), plain.current());
            if off > 0 {
                assert_eq!(
                    fast.following(off - 1),
                    plain.following(off - 1),
                    "following({}) in {text:?}",
                    off - 1
                );
            }
            assert_eq!(
                fast.following(off.min(n)),
                plain.following(off.min(n)),
                "following({off}) in {text:?}"
            );
            assert_eq!(fast.current(), plain.current());
            assert_eq!(fast.next(), plain.next());
            assert_eq!(fast.previous(), plain.previous());
        }
    }

    #[test]
    fn memoized_walk_equals_the_plain_walk() {
        let samples = [
            "",
            "a",
            "Hello world. This is a test! Is it? Yes, it is.\nNew line here.\n\nAnother paragraph \"quoted.\" Then more.",
            "Dr. Smith went to Washington, D.C. on Jan. 5th, 2020 at 10.30 a.m. He said: \u{201c}Stop.\u{201d} (Really.) 3.14 is pi... ok",
            "emoji \u{1F600}\u{1F601} sentence. \u{4E2D}\u{6587}\u{3002}\u{65E5}\u{672C}\u{8A9E}\u{3002} \u{0939}\u{093F}\u{0928}\u{094D}\u{0926}\u{0940}\u{0964} end",
            "  leading spaces.   trailing   \t tabs\t. x.y.z  e.g. i.e. 1,000.50 foo@bar.com http://x.org/a?b=c#d",
        ];
        for t in samples {
            same(Kind::Sentence, t);
            same(Kind::Word, t);
        }
    }

    /// A small bulk sample by default, or the first documents of a
    /// Wikipedia bulk file supplied through BREAK_CORPUS.
    #[test]
    fn memoized_walk_equals_the_plain_walk_on_a_corpus() {
        use std::io::{BufRead, BufReader};
        const SAMPLE: &str = r#"{"index":{}}
{"text":"The co‧operative opened in 1982.\nVisitors called it \"the market\"."}
{"index":{}}
{"text":"東京。 First stop: 東京駅. Next train at 12:00."}
"#;
        let input: Box<dyn BufRead> = match std::env::var_os("BREAK_CORPUS") {
            Some(path) => Box::new(BufReader::new(std::fs::File::open(path).unwrap())),
            None => Box::new(SAMPLE.as_bytes()),
        };
        let n: usize = std::env::var("BREAK_DOCS")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(40);
        let mut checked = 0;
        for line in input.lines().skip(1).step_by(2).take(n) {
            let line = line.unwrap();
            let Some((_, text)) = line.split_once("\"text\":\"") else {
                continue;
            };
            let text = text.replace("\\n", "\n").replace("\\\"", "\"");
            same(Kind::Sentence, &text);
            same(Kind::Word, &text);
            checked += 1;
        }
        assert!(checked > 0, "bulk sample had no text fields");
    }
}
