//! The words the JS engine's JSON.parse throws with, for a text it does not read as JSON: the host's recipe reading
//! (bin/agent/human-kernel-shapes.mjs readRecipeText) quotes them in the answer a model reads ("it is not JSON (...)").
//! The engine's parser is followed step by step as far as its first error: which error it reports, at which position
//! (in UTF-16 units, as a JS string counts them), and on which line and column (a \r\n counts once). Measured against
//! the JS engine over the recipe texts of the host's corpus and generated texts (native/kernel/PORT-told.md).
//!
//! A half of a UTF-16 pair cannot be held by a Rust text: where the words quote one (the character at the error, a
//! context cut inside a pair), it is written U+FFFD.

const CONTEXT: usize = 10;
const MIN_FOR_CONTEXT: usize = 2 * CONTEXT + 1;

#[derive(Clone, Copy, PartialEq)]
enum Token {
	Eos,
	Number,
	String,
	Other,
}

enum Message {
	PropNameOrRBrace,
	CommaOrRBrack,
	CommaOrRBrace,
	ColonAfterPropName,
	DoubleQuotedPropName,
	UnterminatedString,
	NonWhitespaceAfter,
	UnterminatedFraction,
	NoNumberAfterMinus,
	ExponentMissing,
	BadControl,
	BadEscape,
	BadUnicode,
}

impl Message {
	fn text(&self) -> &'static str {
		match self {
			Message::PropNameOrRBrace => "Expected property name or '}'",
			Message::CommaOrRBrack => "Expected ',' or ']' after array element",
			Message::CommaOrRBrace => "Expected ',' or '}' after property value",
			Message::ColonAfterPropName => "Expected ':' after property name",
			Message::DoubleQuotedPropName => "Expected double-quoted property name",
			Message::UnterminatedString => "Unterminated string",
			Message::NonWhitespaceAfter => "Unexpected non-whitespace character after JSON",
			Message::UnterminatedFraction => "Unterminated fractional number",
			Message::NoNumberAfterMinus => "No number after minus sign",
			Message::ExponentMissing => "Exponent part is missing a number",
			Message::BadControl => "Bad control character in string literal",
			Message::BadEscape => "Bad escaped character",
			Message::BadUnicode => "Bad Unicode escape",
		}
	}
}

struct Parser<'a> {
	s: &'a [u16],
	at: usize,
}

type Step = Result<(), String>;

fn is_ws(c: u16) -> bool {
	c == 0x20 || c == 0x09 || c == 0x0a || c == 0x0d
}
fn is_digit(c: u16) -> bool {
	(0x30..=0x39).contains(&c)
}
fn is_hex(c: u16) -> bool {
	is_digit(c) || (0x41..=0x46).contains(&c) || (0x61..=0x66).contains(&c)
}

impl Parser<'_> {
	fn peek(&self) -> Option<u16> {
		self.s.get(self.at).copied()
	}
	fn skip_ws(&mut self) {
		while self.peek().is_some_and(is_ws) {
			self.at += 1;
		}
	}
	fn token_of(c: Option<u16>) -> Token {
		match c {
			None => Token::Eos,
			Some(c) if c == b'-' as u16 || is_digit(c) => Token::Number,
			Some(c) if c == b'"' as u16 => Token::String,
			_ => Token::Other,
		}
	}
	/// line and column of the cursor (a \r\n counts as one line break; \r and \n each are one)
	fn place(&self) -> (usize, usize) {
		let (mut line, mut last, mut i) = (1, 0, 0);
		let end = self.at;
		while i < end {
			if self.s[i] == 0x0d && i + 1 < end && self.s[i + 1] == 0x0a {
				i += 1;
			}
			if self.s[i] == 0x0d || self.s[i] == 0x0a {
				line += 1;
				last = i + 1;
			}
			i += 1;
		}
		(line, 1 + end - last)
	}
	fn at_text(&self, what: &str) -> String {
		let (line, column) = self.place();
		// the one message that names JSON itself says no "in JSON"
		let place = if what.ends_with("after JSON") { "" } else { " in JSON" };
		format!("{what}{place} at position {} (line {line} column {column})", self.at)
	}
	/// ReportUnexpectedToken(token, message): the message when one is given, else the token's own words.
	fn report(&self, token: Token, message: Option<Message>) -> String {
		if let Some(m) = message {
			return self.at_text(m.text());
		}
		match token {
			Token::Eos => "Unexpected end of JSON input".into(),
			Token::Number => self.at_text("Unexpected number"),
			Token::String => self.at_text("Unexpected string"),
			Token::Other => {
				let whole = String::from_utf16_lossy(self.s);
				if ["NaN", "Infinity", "undefined", "[object Object]"].contains(&whole.as_str()) {
					return format!("\"{whole}\" is not valid JSON");
				}
				let c = String::from_utf16_lossy(&self.s[self.at..self.at + 1]);
				let len = self.s.len();
				if len < MIN_FOR_CONTEXT {
					return format!("Unexpected token '{c}', \"{whole}\" is not valid JSON");
				}
				let pos = self.at;
				let cut = |a: usize, b: usize| String::from_utf16_lossy(&self.s[a..b.min(len)]);
				if pos < CONTEXT {
					format!("Unexpected token '{c}', \"{}\"... is not valid JSON", cut(0, pos + CONTEXT))
				} else if pos < len - CONTEXT {
					format!("Unexpected token '{c}', ...\"{}\"... is not valid JSON", cut(pos - CONTEXT, pos + CONTEXT))
				} else {
					format!("Unexpected token '{c}', ...\"{}\" is not valid JSON", cut(pos - CONTEXT, len))
				}
			}
		}
	}
	fn fail(&self, token: Token, message: Option<Message>) -> Step {
		Err(self.report(token, message))
	}
	fn expect(&mut self, c: u8, message: Message) -> Step {
		self.skip_ws();
		if self.peek() == Some(c as u16) {
			self.at += 1;
			return Ok(());
		}
		self.fail(Self::token_of(self.peek()), Some(message))
	}
	fn value(&mut self) -> Step {
		self.skip_ws();
		match self.peek() {
			None => self.fail(Token::Eos, None),
			Some(c) if c == b'"' as u16 => self.string(),
			Some(c) if c == b'[' as u16 => self.array(),
			Some(c) if c == b'{' as u16 => self.object(),
			Some(c) if c == b'-' as u16 || is_digit(c) => self.number(),
			Some(c) if c == b't' as u16 => self.literal("true"),
			Some(c) if c == b'f' as u16 => self.literal("false"),
			Some(c) if c == b'n' as u16 => self.literal("null"),
			Some(_) => self.fail(Token::Other, None),
		}
	}
	fn literal(&mut self, word: &str) -> Step {
		let w: Vec<u16> = word.encode_utf16().collect();
		self.at += 1;
		for &want in &w[1..] {
			match self.peek() {
				Some(c) if c == want => self.at += 1,
				other => return self.fail(Self::token_of(other), None),
			}
		}
		Ok(())
	}
	fn number(&mut self) -> Step {
		if self.peek() == Some(b'-' as u16) {
			self.at += 1;
			if !self.peek().is_some_and(is_digit) {
				return self.fail(Token::Other, Some(Message::NoNumberAfterMinus));
			}
		}
		if self.peek() == Some(b'0' as u16) {
			self.at += 1;
			if self.peek().is_some_and(is_digit) {
				return self.fail(Token::Number, None);
			}
		} else {
			while self.peek().is_some_and(is_digit) {
				self.at += 1;
			}
		}
		if self.peek() == Some(b'.' as u16) {
			self.at += 1;
			if !self.peek().is_some_and(is_digit) {
				return self.fail(Token::Other, Some(Message::UnterminatedFraction));
			}
			while self.peek().is_some_and(is_digit) {
				self.at += 1;
			}
		}
		if matches!(self.peek(), Some(c) if c == b'e' as u16 || c == b'E' as u16) {
			self.at += 1;
			if matches!(self.peek(), Some(c) if c == b'+' as u16 || c == b'-' as u16) {
				self.at += 1;
			}
			if !self.peek().is_some_and(is_digit) {
				return self.fail(Token::Other, Some(Message::ExponentMissing));
			}
			while self.peek().is_some_and(is_digit) {
				self.at += 1;
			}
		}
		Ok(())
	}
	fn string(&mut self) -> Step {
		self.at += 1;
		loop {
			let Some(c) = self.peek() else { return self.fail(Token::Other, Some(Message::UnterminatedString)) };
			if c == b'"' as u16 {
				self.at += 1;
				return Ok(());
			}
			if c < 0x20 {
				return self.fail(Token::Other, Some(Message::BadControl));
			}
			if c == b'\\' as u16 {
				self.at += 1;
				let Some(e) = self.peek() else { return self.fail(Token::Eos, None) };
				match e {
					0x22 | 0x5c | 0x2f | 0x62 | 0x66 | 0x6e | 0x72 | 0x74 => self.at += 1,
					0x75 => {
						self.at += 1;
						for _ in 0..4 {
							if !self.peek().is_some_and(is_hex) {
								return self.fail(Token::Other, Some(Message::BadUnicode));
							}
							self.at += 1;
						}
					}
					_ => return self.fail(Token::Other, Some(Message::BadEscape)),
				}
				continue;
			}
			self.at += 1;
		}
	}
	fn array(&mut self) -> Step {
		self.at += 1;
		self.skip_ws();
		if self.peek() == Some(b']' as u16) {
			self.at += 1;
			return Ok(());
		}
		loop {
			self.value()?;
			self.skip_ws();
			match self.peek() {
				Some(c) if c == b',' as u16 => self.at += 1,
				Some(c) if c == b']' as u16 => {
					self.at += 1;
					return Ok(());
				}
				other => return self.fail(Self::token_of(other), Some(Message::CommaOrRBrack)),
			}
		}
	}
	fn object(&mut self) -> Step {
		self.at += 1;
		self.skip_ws();
		match self.peek() {
			Some(c) if c == b'}' as u16 => {
				self.at += 1;
				return Ok(());
			}
			Some(c) if c == b'"' as u16 => {}
			other => return self.fail(Self::token_of(other), Some(Message::PropNameOrRBrace)),
		}
		loop {
			self.string()?;
			self.expect(b':', Message::ColonAfterPropName)?;
			self.value()?;
			self.skip_ws();
			match self.peek() {
				Some(c) if c == b',' as u16 => {
					self.at += 1;
					self.skip_ws();
					if self.peek() != Some(b'"' as u16) {
						return self.fail(Self::token_of(self.peek()), Some(Message::DoubleQuotedPropName));
					}
				}
				Some(c) if c == b'}' as u16 => {
					self.at += 1;
					return Ok(());
				}
				other => return self.fail(Self::token_of(other), Some(Message::CommaOrRBrace)),
			}
		}
	}
}

/// JSON.parse(text)'s verdict: Ok when the JS engine reads the text as JSON, else the words it throws with.
pub fn js_json_check(text: &str) -> Result<(), String> {
	let s: Vec<u16> = text.encode_utf16().collect();
	let mut p = Parser { s: &s, at: 0 };
	p.value()?;
	p.skip_ws();
	if p.at < s.len() {
		return p.fail(Token::Other, Some(Message::NonWhitespaceAfter));
	}
	Ok(())
}

/// The text with each `\u` escape of a lone half of a UTF-16 pair written `�` (a text the JS engine reads as JSON):
/// a Rust text cannot hold the half the JS string holds.
pub fn lone_halves_replaced(text: &str) -> String {
	let c: Vec<char> = text.chars().collect();
	let hex = |i: usize| -> Option<u32> {
		if i + 6 <= c.len() && c[i] == '\\' && c[i + 1] == 'u' {
			let h: String = c[i + 2..i + 6].iter().collect();
			u32::from_str_radix(&h, 16).ok()
		} else {
			None
		}
	};
	let (mut out, mut i, mut in_string) = (String::with_capacity(text.len()), 0, false);
	while i < c.len() {
		if !in_string {
			if c[i] == '"' {
				in_string = true;
			}
			out.push(c[i]);
			i += 1;
			continue;
		}
		match c[i] {
			'"' => {
				in_string = false;
				out.push('"');
				i += 1;
			}
			'\\' => match hex(i) {
				Some(u) if (0xd800..0xdc00).contains(&u) => {
					if hex(i + 6).is_some_and(|v| (0xdc00..0xe000).contains(&v)) {
						out.extend(c[i..i + 12].iter());
						i += 12;
					} else {
						out.push_str("\\uFFFD");
						i += 6;
					}
				}
				Some(u) if (0xdc00..0xe000).contains(&u) => {
					out.push_str("\\uFFFD");
					i += 6;
				}
				_ => {
					out.push('\\');
					if let Some(n) = c.get(i + 1) {
						out.push(*n);
					}
					i += 2;
				}
			},
			ch => {
				out.push(ch);
				i += 1;
			}
		}
	}
	out
}

#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn engine_words() {
		let cases = [
			("{1:2}", "Expected property name or '}' in JSON at position 1 (line 1 column 2)"),
			("[01]", "Unexpected number in JSON at position 2 (line 1 column 3)"),
			("[1,]", "Unexpected token ']', \"[1,]\" is not valid JSON"),
			("tru", "Unexpected end of JSON input"),
			("{\"a\"", "Expected ':' after property name in JSON at position 4 (line 1 column 5)"),
			("[1,\r\n2 3]", "Expected ',' or ']' after array element in JSON at position 7 (line 2 column 3)"),
			("xxxxxxxxxxxxxxxxxxxxx", "Unexpected token 'x', \"xxxxxxxxxx\"... is not valid JSON"),
			("NaN", "\"NaN\" is not valid JSON"),
			("\"a\\u12g4\"", "Bad Unicode escape in JSON at position 6 (line 1 column 7)"),
			("1e+", "Exponent part is missing a number in JSON at position 3 (line 1 column 4)"),
		];
		for (text, words) in cases {
			assert_eq!(js_json_check(text).unwrap_err(), words, "{text}");
		}
		assert!(js_json_check(" [1, {\"a\": -0.5e-3}] ").is_ok());
		assert_eq!(lone_halves_replaced(r#"["\ud800", "\ud83d\ude00", "\\ud800"]"#), r#"["\uFFFD", "\ud83d\ude00", "\\ud800"]"#);
	}
}
