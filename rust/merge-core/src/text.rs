//! Port of `TrackTextNormalizer` (Matching/TextNormalizer.swift).
use crate::model::CoreNormalizedKey;
use unicode_normalization::UnicodeNormalization;

/// Foundation's `.diacriticInsensitive` folding: NFD, then drop combining marks. Letters with a stroke
/// (no decomposition) are mapped like ICU does.
fn fold_diacritics(s: &str) -> String {
    s.nfd()
        .filter(|c| !('\u{0300}'..='\u{036F}').contains(c))
        .map(|c| match c {
            'ø' => 'o',
            'đ' => 'd',
            'ł' => 'l',
            'ħ' => 'h',
            other => other,
        })
        .collect()
}

fn collapse_ws(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut in_ws = false;
    for c in s.chars() {
        if c.is_whitespace() {
            if !in_ws {
                out.push(' ');
            }
            in_ws = true;
        } else {
            out.push(c);
            in_ws = false;
        }
    }
    out
}

/// `CharacterSet.whitespaces`: spaces and tabs (Unicode Zs + tab), not newlines.
fn trim_ws(s: &str) -> &str {
    s.trim_matches(|c: char| {
        c == '\t'
            || (c.is_whitespace() && !matches!(c, '\n'..='\r' | '\u{85}' | '\u{2028}' | '\u{2029}'))
    })
}

fn normalize(text: &str) -> String {
    let lowered = text.to_lowercase();
    let folded = fold_diacritics(&lowered);
    let kept: String = folded
        .chars()
        .filter(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c.is_whitespace())
        .collect();
    trim_ws(&collapse_ws(&kept)).to_string()
}

/// Cut at the first whole-word marker that is not the first word.
fn cut_at_marker(text: &str, markers: &[&str]) -> String {
    let words: Vec<&str> = text.split(' ').filter(|w| !w.is_empty()).collect();
    match words
        .iter()
        .enumerate()
        .skip(1)
        .find(|(_, w)| markers.contains(w))
    {
        Some((i, _)) => words[..i].join(" "),
        None => text.to_string(),
    }
}

const VERSION_PATTERNS: [&str; 15] = [
    "radio edit",
    "explicit version",
    "explicit",
    "clean version",
    "clean",
    "album version",
    "single version",
    "acoustic version",
    "acoustic",
    "live version",
    "live",
    "remix",
    "remaster",
    "remastered",
    "instrumental",
];

const EDITION_PATTERNS: [&str; 11] = [
    "deluxe edition",
    "deluxe",
    "expanded edition",
    "remastered",
    "remaster",
    "anniversary edition",
    "special edition",
    "limited edition",
    "bonus track edition",
    "explicit version",
    "clean version",
];

// Note: the Swift code also strips "(...)" / "[...]" after `normalize`, but `normalize` already removed
// every non [a-z0-9\s] character, so those regexes can never match; they are omitted here.

pub fn normalize_title(text: &str) -> String {
    let mut n = normalize(text);
    for p in VERSION_PATTERNS {
        n = n.replace(p, "");
    }
    n = cut_at_marker(&n, &["feat", "ft", "featuring", "with"]);
    trim_ws(&collapse_ws(&n)).to_string()
}

pub fn normalize_artist(text: &str, extract_primary: bool) -> String {
    let mut n = normalize(text);
    if extract_primary {
        n = cut_at_marker(&n, &["feat", "ft", "featuring", "with", "vs", "x"]);
    }
    n = n.replace(" and ", " ").replace(" & ", " ").replace(',', "");
    trim_ws(&collapse_ws(&n)).to_string()
}

pub fn normalize_album(text: &str) -> String {
    let mut n = normalize(text);
    for p in EDITION_PATTERNS {
        n = n.replace(p, "");
    }
    // standalone 4-digit years (`\b\d{4}\b`): after normalisation a "word" is an [a-z0-9] run
    let kept: Vec<&str> = n
        .split(' ')
        .map(|w| {
            if w.len() == 4 && w.chars().all(|c| c.is_ascii_digit()) {
                ""
            } else {
                w
            }
        })
        .collect();
    n = kept.join(" ");
    trim_ws(&collapse_ws(&n)).to_string()
}

pub fn make_key(title: &str, artist: &str, album: Option<&str>) -> CoreNormalizedKey {
    CoreNormalizedKey {
        title_key: normalize_title(title),
        artist_key: normalize_artist(artist, true),
        album_key: album.map(normalize_album),
    }
}

#[uniffi::export]
pub fn core_normalize_title(text: String) -> String {
    normalize_title(&text)
}
#[uniffi::export]
pub fn core_normalize_artist(text: String, extract_primary: bool) -> String {
    normalize_artist(&text, extract_primary)
}
#[uniffi::export]
pub fn core_normalize_album(text: String) -> String {
    normalize_album(&text)
}
#[uniffi::export]
pub fn core_make_key(title: String, artist: String, album: Option<String>) -> CoreNormalizedKey {
    make_key(&title, &artist, album.as_deref())
}

/// `SearchQuery.plain`: "Title Artist" with bracketed suffixes removed
/// (regex `\s*[\(\[][^\)\]]*[\)\]]`).
pub fn search_query_plain(title: &str, artist: &str) -> String {
    let chars: Vec<char> = title.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        let mut j = i;
        while j < chars.len() && chars[j].is_whitespace() {
            j += 1;
        }
        if j < chars.len() && matches!(chars[j], '(' | '[') {
            let mut k = j + 1;
            while k < chars.len() && !matches!(chars[k], ')' | ']') {
                k += 1;
            }
            if k < chars.len() {
                i = k + 1;
                continue;
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    trim_ws(&format!("{out} {artist}")).to_string()
}

#[uniffi::export]
pub fn core_search_query_plain(title: String, artist: String) -> String {
    search_query_plain(&title, &artist)
}
