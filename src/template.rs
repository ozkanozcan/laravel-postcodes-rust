//! Display templates: `#` is a digit, `@` a letter, `*` a letter or digit. Other letters and digits are literals
//! (`LV-####`, `GX11 1AA`), every other character is a separator that is inserted between the characters.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Token {
    Digit,
    Letter,
    Alnum,
    /// A literal letter or digit that is part of the code.
    Literal(char),
    /// A separator such as a space or a hyphen.
    Separator(char),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Template {
    tokens: Vec<Token>,
    /// How many characters the compact form (without separators) has.
    length: usize,
    /// The literal letters or digits the template starts with.
    prefix: Vec<char>,
}

impl Template {
    pub(crate) fn parse(source: &str) -> Self {
        let tokens: Vec<Token> = source
            .chars()
            .map(|c| match c {
                '#' => Token::Digit,
                '@' => Token::Letter,
                '*' => Token::Alnum,
                c if c.is_ascii_alphanumeric() => Token::Literal(c.to_ascii_uppercase()),
                c => Token::Separator(c),
            })
            .collect();
        let length = tokens
            .iter()
            .filter(|token| !matches!(token, Token::Separator(_)))
            .count();
        let prefix = tokens
            .iter()
            .map_while(|token| match token {
                Token::Literal(c) => Some(*c),
                _ => None,
            })
            .collect();

        Self { tokens, length, prefix }
    }

    /// Lay the compact characters (upper case letters and digits only) out in this template. A literal prefix the
    /// input leaves out (`1050` for `LV-####`) is added. `None` when the characters do not fit.
    pub(crate) fn apply(&self, compact: &str) -> Option<String> {
        let mut chars: Vec<char> = compact.chars().collect();

        if !self.prefix.is_empty() && chars.len() + self.prefix.len() == self.length {
            let mut full = self.prefix.clone();

            full.append(&mut chars);
            chars = full;
        }

        if chars.len() != self.length {
            return None;
        }

        let mut next = chars.into_iter();
        let mut out = String::with_capacity(self.tokens.len());

        for token in &self.tokens {
            if let Token::Separator(c) = token {
                out.push(*c);

                continue;
            }

            let c = next.next()?;
            let fits = match token {
                Token::Digit => c.is_ascii_digit(),
                Token::Letter => c.is_ascii_alphabetic(),
                Token::Alnum => c.is_ascii_alphanumeric(),
                Token::Literal(literal) => c == *literal,
                Token::Separator(_) => true,
            };

            if !fits {
                return None;
            }

            out.push(c);
        }

        Some(out)
    }
}

/// Reduce a value to its letters and digits, upper case. `None` when it holds anything but letters, digits, spaces,
/// hyphens and dots (`ab-12` is fine, `ab_12` and `<script>` are not).
pub(crate) fn compact(value: &str) -> Option<String> {
    let mut out = String::with_capacity(value.len());

    for c in value.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_uppercase());
        } else if !(c.is_whitespace() || matches!(c, '-' | '.' | '\u{2010}' | '\u{2011}' | '\u{2013}')) {
            return None;
        }
    }

    Some(out)
}

/// Trim, upper-case and collapse runs of whitespace.
pub(crate) fn tidy(value: &str) -> String {
    value
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_ascii_uppercase()
}
