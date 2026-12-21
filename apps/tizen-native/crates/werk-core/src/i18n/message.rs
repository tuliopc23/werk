//! The ICU message syntax the web's catalogs use: `{name}`, `{0}`,
//! `{n, plural, =0 {..} one {..} other {..}}` with `#` for the number,
//! `selectordinal`, `{x, select, a {..} other {..}}`, nesting, `offset:`, ICU's
//! apostrophe quoting, and Lingui's `<0>..</0>` markers (dropped: the TV has no
//! inline markup).

use intl_pluralrules::{PluralCategory, PluralRules};

/// What a placeholder is filled with.
#[derive(Debug, Clone, PartialEq)]
pub enum Arg {
    Str(String),
    Int(i64),
    Num(f64),
}

impl Arg {
    fn text(&self) -> String {
        match self {
            Arg::Str(s) => s.clone(),
            Arg::Int(n) => n.to_string(),
            Arg::Num(n) => number_text(*n),
        }
    }

    fn number(&self) -> Option<f64> {
        match self {
            Arg::Str(s) => s.trim().parse().ok(),
            Arg::Int(n) => Some(*n as f64),
            Arg::Num(n) => Some(*n),
        }
    }
}

impl From<&str> for Arg {
    fn from(value: &str) -> Self {
        Arg::Str(value.to_string())
    }
}

impl From<String> for Arg {
    fn from(value: String) -> Self {
        Arg::Str(value)
    }
}

macro_rules! arg_from_int {
    ($($t:ty),*) => {$(
        impl From<$t> for Arg {
            fn from(value: $t) -> Self {
                Arg::Int(value as i64)
            }
        }
    )*};
}
arg_from_int!(i32, i64, u32, u64, usize);

impl From<f64> for Arg {
    fn from(value: f64) -> Self {
        Arg::Num(value)
    }
}

/// A number as plain digits: no decimals when it has none.
fn number_text(n: f64) -> String {
    if n.fract() == 0.0 && n.abs() < 1e15 {
        format!("{}", n as i64)
    } else {
        format!("{n}")
    }
}

/// The plural keyword for `n`: the language's rules, else English's.
fn category(rules: &Option<PluralRules>, n: f64) -> &'static str {
    let selected = rules.as_ref().and_then(|rules| {
        if n.fract() == 0.0 && n.abs() < 1e15 {
            rules.select(n as i64).ok()
        } else {
            rules.select(n.to_string().as_str()).ok()
        }
    });
    match selected {
        Some(PluralCategory::ZERO) => "zero",
        Some(PluralCategory::ONE) => "one",
        Some(PluralCategory::TWO) => "two",
        Some(PluralCategory::FEW) => "few",
        Some(PluralCategory::MANY) => "many",
        Some(PluralCategory::OTHER) => "other",
        None if n == 1.0 => "one",
        None => "other",
    }
}

pub(super) fn render(
    message: &str,
    args: &[(&str, Arg)],
    cardinal: &Option<PluralRules>,
    ordinal: &Option<PluralRules>,
) -> String {
    let chars: Vec<char> = message.chars().collect();
    let renderer = Renderer {
        chars: &chars,
        args,
        cardinal,
        ordinal,
    };
    let mut out = String::with_capacity(message.len());
    renderer.text(0, chars.len(), None, &mut out);
    out
}

struct Renderer<'a> {
    chars: &'a [char],
    args: &'a [(&'a str, Arg)],
    cardinal: &'a Option<PluralRules>,
    ordinal: &'a Option<PluralRules>,
}

impl Renderer<'_> {
    fn arg(&self, name: &str) -> Option<&Arg> {
        self.args.iter().find(|(n, _)| *n == name).map(|(_, a)| a)
    }

    /// Renders `chars[start..end]`. `number` is what `#` shows inside a plural.
    fn text(&self, start: usize, end: usize, number: Option<&str>, out: &mut String) {
        let mut i = start;
        while i < end {
            let c = self.chars[i];
            match c {
                '\'' => {
                    let next = self.chars.get(i + 1).copied().filter(|_| i + 1 < end);
                    if next == Some('\'') {
                        out.push('\'');
                        i += 2;
                    } else if matches!(next, Some('{' | '}'))
                        || (number.is_some() && next == Some('#'))
                    {
                        // Quoted: literal up to the next single apostrophe.
                        i += 1;
                        while i < end {
                            if self.chars[i] == '\'' {
                                if i + 1 < end && self.chars[i + 1] == '\'' {
                                    out.push('\'');
                                    i += 2;
                                    continue;
                                }
                                i += 1;
                                break;
                            }
                            out.push(self.chars[i]);
                            i += 1;
                        }
                    } else {
                        out.push('\'');
                        i += 1;
                    }
                }
                '{' => {
                    let close = self.close(i, end);
                    self.argument(i + 1, close, number, out);
                    i = close + 1;
                }
                '#' if number.is_some() => {
                    out.push_str(number.unwrap_or_default());
                    i += 1;
                }
                '<' => match self.marker(i, end) {
                    Some(next) => i = next,
                    None => {
                        out.push('<');
                        i += 1;
                    }
                },
                _ => {
                    out.push(c);
                    i += 1;
                }
            }
        }
    }

    /// The index after a `<0>`, `</0>` or `<0/>` at `at`.
    fn marker(&self, at: usize, end: usize) -> Option<usize> {
        let mut i = at + 1;
        if self.chars.get(i) == Some(&'/') {
            i += 1;
        }
        let digits = i;
        while i < end && self.chars[i].is_ascii_digit() {
            i += 1;
        }
        if i == digits {
            return None;
        }
        if self.chars.get(i) == Some(&'/') {
            i += 1;
        }
        (i < end && self.chars[i] == '>').then_some(i + 1)
    }

    /// The `}` matching the `{` at `open`, or `end` when there is none.
    fn close(&self, open: usize, end: usize) -> usize {
        let mut depth = 0i32;
        let mut i = open;
        while i < end {
            match self.chars[i] {
                '\'' => {
                    let next = self.chars.get(i + 1).copied().filter(|_| i + 1 < end);
                    if next == Some('\'') {
                        i += 2;
                        continue;
                    }
                    if matches!(next, Some('{' | '}')) {
                        i += 2;
                        while i < end && self.chars[i] != '\'' {
                            i += 1;
                        }
                    }
                }
                '{' => depth += 1,
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        return i;
                    }
                }
                _ => {}
            }
            i += 1;
        }
        end
    }

    /// The first comma at brace depth zero in `chars[from..to]`.
    fn comma(&self, from: usize, to: usize) -> Option<usize> {
        let mut depth = 0i32;
        for (i, c) in self.chars.iter().enumerate().take(to).skip(from) {
            match c {
                '{' => depth += 1,
                '}' => depth -= 1,
                ',' if depth == 0 => return Some(i),
                _ => {}
            }
        }
        None
    }

    fn slice(&self, from: usize, to: usize) -> String {
        self.chars[from..to.min(self.chars.len())]
            .iter()
            .collect::<String>()
            .trim()
            .to_string()
    }

    /// The argument whose text is `chars[start..close]`, the braces left off.
    fn argument(&self, start: usize, close: usize, number: Option<&str>, out: &mut String) {
        let Some(c1) = self.comma(start, close) else {
            let name = self.slice(start, close);
            match self.arg(&name) {
                Some(arg) => out.push_str(&arg.text()),
                None => {
                    out.push('{');
                    out.push_str(&name);
                    out.push('}');
                }
            }
            return;
        };
        let name = self.slice(start, c1);
        let (kind, rest) = match self.comma(c1 + 1, close) {
            Some(c2) => (self.slice(c1 + 1, c2), c2 + 1),
            None => (self.slice(c1 + 1, close), close),
        };
        let Some(arg) = self.arg(&name) else {
            out.push('{');
            out.push_str(&self.slice(start, close));
            out.push('}');
            return;
        };
        match kind.as_str() {
            "plural" | "selectordinal" => {
                let Some(n) = arg.number() else {
                    out.push_str(&arg.text());
                    return;
                };
                let (offset, options) = self.options(rest, close);
                let shifted = n - offset;
                let rules = if kind == "plural" {
                    self.cardinal
                } else {
                    self.ordinal
                };
                let exact = options.iter().find(|(key, ..)| {
                    key.strip_prefix('=')
                        .and_then(|v| v.parse::<f64>().ok())
                        .is_some_and(|v| v == n)
                });
                let word = category(rules, shifted);
                let chosen = exact
                    .or_else(|| options.iter().find(|(key, ..)| key == word))
                    .or_else(|| options.iter().find(|(key, ..)| key == "other"));
                if let Some((_, from, to)) = chosen {
                    self.text(*from, *to, Some(&number_text(shifted)), out);
                }
            }
            "select" => {
                let (_, options) = self.options(rest, close);
                let value = arg.text();
                let chosen = options
                    .iter()
                    .find(|(key, ..)| *key == value)
                    .or_else(|| options.iter().find(|(key, ..)| key == "other"));
                if let Some((_, from, to)) = chosen {
                    self.text(*from, *to, number, out);
                }
            }
            _ => out.push_str(&arg.text()),
        }
    }

    /// The `offset:` and the `key {text}` options in `chars[start..end]`, each
    /// as its key and the range of its text.
    fn options(&self, start: usize, end: usize) -> (f64, Vec<(String, usize, usize)>) {
        let mut i = start;
        let mut offset = 0.0;
        let skip = |i: &mut usize| {
            while *i < end && self.chars[*i].is_whitespace() {
                *i += 1;
            }
        };
        skip(&mut i);
        let tail: String = self.chars[i..end].iter().take(7).collect();
        if tail == "offset:" {
            i += 7;
            skip(&mut i);
            let from = i;
            while i < end && (self.chars[i].is_ascii_digit() || self.chars[i] == '.') {
                i += 1;
            }
            offset = self.slice(from, i).parse().unwrap_or(0.0);
        }
        let mut options = Vec::new();
        loop {
            skip(&mut i);
            let from = i;
            while i < end && !self.chars[i].is_whitespace() && self.chars[i] != '{' {
                i += 1;
            }
            let key = self.slice(from, i);
            skip(&mut i);
            if key.is_empty() || i >= end || self.chars[i] != '{' {
                break;
            }
            let close = self.close(i, end);
            options.push((key, i + 1, close));
            i = close + 1;
        }
        (offset, options)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::super::Locale;
    use super::Arg;

    fn english() -> Locale {
        Locale::new("en-GB", HashMap::new())
    }

    const BADGES: &str = "{0, plural, one {# badge of your own} other {# badges of your own}}";

    #[test]
    fn a_placeholder_is_filled_in() {
        let l = english();
        assert_eq!(
            l.format("Hello {name}", &[("name", Arg::from("Ana"))]),
            "Hello Ana"
        );
        assert_eq!(l.format("Hello {name}", &[]), "Hello {name}");
        assert_eq!(l.format("Plain", &[]), "Plain");
    }

    #[test]
    fn english_plurals() {
        let l = english();
        assert_eq!(
            l.format(BADGES, &[("0", Arg::Int(1))]),
            "1 badge of your own"
        );
        assert_eq!(
            l.format(BADGES, &[("0", Arg::Int(3))]),
            "3 badges of your own"
        );
    }

    #[test]
    fn portuguese_plurals_from_the_catalog() {
        let mut messages = HashMap::new();
        messages.insert(
            BADGES.to_string(),
            "{0, plural, one {# selo próprio} other {# selos próprios}}".to_string(),
        );
        let l = Locale::new("pt-BR", messages);
        assert_eq!(l.format(BADGES, &[("0", Arg::Int(1))]), "1 selo próprio");
        assert_eq!(l.format(BADGES, &[("0", Arg::Int(3))]), "3 selos próprios");
    }

    #[test]
    fn russian_has_four_forms() {
        let message = "{n, plural, one {# файл} few {# файла} many {# файлов} other {# файла}}";
        let l = Locale::new("ru", HashMap::new());
        let at = |n: i64| l.format(message, &[("n", Arg::Int(n))]);
        assert_eq!(at(1), "1 файл");
        assert_eq!(at(2), "2 файла");
        assert_eq!(at(5), "5 файлов");
        assert_eq!(at(21), "21 файл");
        assert_eq!(at(22), "22 файла");
        assert_eq!(at(0), "0 файлов");
    }

    #[test]
    fn an_exact_match_wins_and_offset_shifts_the_number() {
        let l = english();
        let m = "{n, plural, =0 {nobody} one {# other} other {# others}}";
        assert_eq!(l.format(m, &[("n", Arg::Int(0))]), "nobody");
        let m = "{n, plural, offset:1 =0 {nobody} =1 {just you} one {you and # other} other {you and # others}}";
        assert_eq!(l.format(m, &[("n", Arg::Int(1))]), "just you");
        assert_eq!(l.format(m, &[("n", Arg::Int(2))]), "you and 1 other");
        assert_eq!(l.format(m, &[("n", Arg::Int(4))]), "you and 3 others");
    }

    #[test]
    fn select_and_nesting() {
        let l = english();
        let m =
            "{kind, select, movie {{n, plural, one {# film} other {# films}}} other {{n} things}}";
        assert_eq!(
            l.format(m, &[("kind", Arg::from("movie")), ("n", Arg::Int(2))]),
            "2 films"
        );
        assert_eq!(
            l.format(m, &[("kind", Arg::from("show")), ("n", Arg::Int(2))]),
            "2 things"
        );
    }

    #[test]
    fn ordinals() {
        let l = english();
        let m = "{n, selectordinal, one {#st} two {#nd} few {#rd} other {#th}}";
        let at = |n: i64| l.format(m, &[("n", Arg::Int(n))]);
        assert_eq!(at(1), "1st");
        assert_eq!(at(2), "2nd");
        assert_eq!(at(3), "3rd");
        assert_eq!(at(4), "4th");
        assert_eq!(at(11), "11th");
        assert_eq!(at(21), "21st");
    }

    #[test]
    fn apostrophes_and_markers() {
        let l = english();
        assert_eq!(
            l.format("{host}'s party", &[("host", Arg::from("Ana"))]),
            "Ana's party"
        );
        assert_eq!(l.format("It''s '{done}'", &[]), "It's {done}");
        assert_eq!(
            l.format("Plays <0>{title}</0> now.", &[("title", Arg::from("Heat"))]),
            "Plays Heat now."
        );
    }
}
