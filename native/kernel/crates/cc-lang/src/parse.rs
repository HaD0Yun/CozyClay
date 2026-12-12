//! Tokens and statements of the scene language: bin/agent/box-script.mjs `tokenize` and `parse`, the same tokens,
//! the same statements and the same error text and line for the same input.

use std::rc::Rc;

use cc_doc::json::fmt_number;
use cc_doc::Value;

/// A script error: the message and the 1-based line (box-script.mjs ScriptError).
#[derive(Clone, Debug, PartialEq)]
pub struct ScriptError {
	pub message: String,
	pub line: u32,
}

impl ScriptError {
	pub fn new(message: impl Into<String>, line: u32) -> ScriptError {
		ScriptError { message: message.into(), line }
	}
}

pub type Res<T> = Result<T, ScriptError>;

#[derive(Clone, Debug, PartialEq)]
pub enum Tok {
	Nl,
	Eof,
	Num(f64),
	Str(String),
	Id(String),
	Op(&'static str),
}

#[derive(Clone, Debug)]
pub struct Token {
	pub tok: Tok,
	pub line: u32,
}

const PUNCT: [&str; 17] = ["(", ")", "[", "]", ",", "=", "|", "+", "-", "*", "/", "%", ".", ":", "<", ">", "!"];
const TWO: [&str; 5] = ["==", "!=", "<=", ">=", "**"];

/// What `JSON.stringify(c)` writes for the character a JS engine reads at this place: a character outside the
/// basic plane is read as its first UTF-16 half, which JSON.stringify writes as a `\u` escape.
fn js_char_text(c: char) -> String {
	if (c as u32) > 0xFFFF {
		let high = 0xD800 + (((c as u32) - 0x10000) >> 10);
		format!("\"\\u{:04x}\"", high)
	} else {
		Value::Str(c.to_string()).to_json()
	}
}

/// JS `\p{L}`: a letter. Rust's `is_alphabetic` also takes marks and letter numbers; those are left out here.
pub fn is_letter(c: char) -> bool {
	c == '_' || (c.is_alphabetic() && !is_mark_like(c))
}
fn is_ident_rest(c: char) -> bool {
	is_letter(c) || c.is_numeric()
}
/// Characters Rust calls alphabetic that are not in JS `\p{L}`: letter numbers (Nl, also numeric, so they still
/// continue a name) and the combining marks of the Other_Alphabetic property in the common blocks.
fn is_mark_like(c: char) -> bool {
	let u = c as u32;
	if c.is_numeric() {
		return true; // Nl: a letter number is \p{N}, not \p{L}
	}
	matches!(u,
		0x0300..=0x036F | 0x0483..=0x0489 | 0x0591..=0x05C7 | 0x0610..=0x061A | 0x064B..=0x065F | 0x0670 | 0x06D6..=0x06ED |
		0x0711 | 0x0730..=0x074A | 0x07A6..=0x07B0 | 0x0816..=0x082D | 0x0900..=0x0903 | 0x093A..=0x094F | 0x0951..=0x0957 |
		0x0962..=0x0963 | 0x0981..=0x0983 | 0x09BC..=0x09D7 | 0x09E2..=0x09E3 | 0x0A01..=0x0A03 | 0x0A3C..=0x0A51 |
		0x0A70..=0x0A71 | 0x0A75 | 0x0A81..=0x0A83 | 0x0ABC..=0x0ACD | 0x0AE2..=0x0AE3 | 0x0B01..=0x0B03 | 0x0B3C..=0x0B57 |
		0x0B82 | 0x0BBE..=0x0BCD | 0x0BD7 | 0x0C00..=0x0C04 | 0x0C3E..=0x0C56 | 0x0C62..=0x0C63 | 0x0C81..=0x0C83 |
		0x0CBC..=0x0CD6 | 0x0CE2..=0x0CE3 | 0x0D00..=0x0D03 | 0x0D3B..=0x0D57 | 0x0D62..=0x0D63 | 0x0D81..=0x0DDF |
		0x0E31 | 0x0E34..=0x0E3A | 0x0E47..=0x0E4E | 0x0EB1 | 0x0EB4..=0x0EBC | 0x0EC8..=0x0ECD | 0x0F18..=0x0F19 |
		0x0F35 | 0x0F37 | 0x0F39 | 0x0F3E..=0x0F3F | 0x0F71..=0x0F84 | 0x0F86..=0x0F87 | 0x0F8D..=0x0FBC | 0x102B..=0x103E |
		0x1056..=0x1059 | 0x105E..=0x1060 | 0x1062..=0x1064 | 0x1067..=0x106D | 0x1071..=0x1074 | 0x1082..=0x108D |
		0x108F | 0x109A..=0x109D | 0x1712..=0x1714 | 0x1732..=0x1734 | 0x1752..=0x1753 | 0x1772..=0x1773 | 0x17B4..=0x17D3 |
		0x1885..=0x1886 | 0x18A9 | 0x1920..=0x193B | 0x1A17..=0x1A1B | 0x1A55..=0x1A7F | 0x1AB0..=0x1AFF | 0x1B00..=0x1B04 |
		0x1B34..=0x1B44 | 0x1B80..=0x1B82 | 0x1BA1..=0x1BAD | 0x1BE6..=0x1BF3 | 0x1C24..=0x1C37 | 0x1DC0..=0x1DFF |
		0x20D0..=0x20F0 | 0x24B6..=0x24E9 | 0x2DE0..=0x2DFF | 0x302A..=0x302F | 0x3099..=0x309A | 0xA674..=0xA67D |
		0xA69E..=0xA69F | 0xA802 | 0xA80B | 0xA823..=0xA827 | 0xA880..=0xA881 | 0xA8B4..=0xA8C5 | 0xA8FF | 0xA926..=0xA92D |
		0xA947..=0xA953 | 0xA980..=0xA983 | 0xA9B3..=0xA9C0 | 0xAA29..=0xAA36 | 0xAA43 | 0xAA4C..=0xAA4D | 0xAAEB..=0xAAEF |
		0xABE3..=0xABEA | 0xFB1E | 0xFE00..=0xFE0F | 0xFE20..=0xFE2F)
}

/// box-script.mjs `tokenize`.
pub fn tokenize(source: &str) -> Res<Vec<Token>> {
	let chars: Vec<char> = source.chars().collect();
	let mut out: Vec<Token> = Vec::new();
	let (mut i, mut line, mut depth) = (0usize, 1u32, 0u32);
	while i < chars.len() {
		let c = chars[i];
		if c == '#' {
			while i < chars.len() && chars[i] != '\n' {
				i += 1;
			}
			continue;
		}
		if c == '\n' {
			line += 1;
			i += 1;
			if depth == 0 {
				out.push(Token { tok: Tok::Nl, line });
			}
			continue;
		}
		if c == ' ' || c == '\t' || c == '\r' || c == ';' {
			if c == ';' && depth == 0 {
				out.push(Token { tok: Tok::Nl, line });
			}
			i += 1;
			continue;
		}
		if c == '\\' && chars.get(i + 1) == Some(&'\n') {
			i += 2;
			line += 1;
			continue;
		}
		let next_digit = chars.get(i + 1).map(|d| d.is_ascii_digit()).unwrap_or(false);
		if c.is_ascii_digit() || (c == '.' && next_digit) {
			let start = i;
			let mut j = i;
			if c == '.' {
				j += 1;
				while j < chars.len() && chars[j].is_ascii_digit() {
					j += 1;
				}
			} else {
				while j < chars.len() && chars[j].is_ascii_digit() {
					j += 1;
				}
				if j < chars.len() && chars[j] == '.' {
					j += 1;
					while j < chars.len() && chars[j].is_ascii_digit() {
						j += 1;
					}
				}
			}
			if j < chars.len() && (chars[j] == 'e' || chars[j] == 'E') {
				let mut k = j + 1;
				if k < chars.len() && (chars[k] == '-' || chars[k] == '+') {
					k += 1;
				}
				if k < chars.len() && chars[k].is_ascii_digit() {
					while k < chars.len() && chars[k].is_ascii_digit() {
						k += 1;
					}
					j = k;
				}
			}
			let text: String = chars[start..j].iter().collect();
			out.push(Token { tok: Tok::Num(js_number(&text)), line });
			i = j;
			continue;
		}
		if c == '"' || c == '\'' {
			let mut j = i + 1;
			let mut text = String::new();
			while j < chars.len() && chars[j] != c {
				if chars[j] == '\n' {
					return Err(ScriptError::new("a string runs past the end of its line", line));
				}
				if chars[j] == '\\' {
					j += 1;
					match chars.get(j) {
						Some(ch) => text.push(*ch),
						None => text.push_str("undefined"),
					}
				} else {
					text.push(chars[j]);
				}
				j += 1;
			}
			if j >= chars.len() {
				return Err(ScriptError::new("a string is not closed", line));
			}
			out.push(Token { tok: Tok::Str(text), line });
			i = j + 1;
			continue;
		}
		if is_letter(c) {
			let mut j = i + 1;
			while j < chars.len() && is_ident_rest(chars[j]) {
				j += 1;
			}
			out.push(Token { tok: Tok::Id(chars[i..j].iter().collect()), line });
			i = j;
			continue;
		}
		if let Some(next) = chars.get(i + 1) {
			let two: String = [c, *next].iter().collect();
			if let Some(op) = TWO.iter().find(|op| **op == two) {
				out.push(Token { tok: Tok::Op(op), line });
				i += 2;
				continue;
			}
		}
		let one = c.to_string();
		if let Some(op) = PUNCT.iter().find(|op| **op == one) {
			if c == '(' || c == '[' {
				depth += 1;
			}
			if c == ')' || c == ']' {
				depth = depth.saturating_sub(1);
			}
			out.push(Token { tok: Tok::Op(op), line });
			i += 1;
			continue;
		}
		return Err(ScriptError::new(format!("unexpected character {}", js_char_text(c)), line));
	}
	out.push(Token { tok: Tok::Nl, line });
	out.push(Token { tok: Tok::Eof, line });
	// a line that starts with | continues the line before it (a pipe written over several lines)
	let mut keep = vec![true; out.len()];
	let mut next_is_pipe = false;
	for k in (0..out.len()).rev() {
		match &out[k].tok {
			Tok::Nl => keep[k] = !next_is_pipe,
			Tok::Op("|") => next_is_pipe = true,
			Tok::Str(s) if s == "|" => next_is_pipe = true,
			_ => next_is_pipe = false,
		}
	}
	Ok(out.into_iter().zip(keep).filter(|(_, k)| *k).map(|(t, _)| t).collect())
}

/// `Number(text)` for the number texts the tokenizer cuts: "1.", ".5", "1.e3", "2e5".
fn js_number(text: &str) -> f64 {
	let mut fixed = text.to_string();
	if let Some(at) = fixed.find('.') {
		let after = fixed[at + 1..].chars().next();
		if !matches!(after, Some('0'..='9')) {
			fixed.insert(at + 1, '0');
		}
		if at == 0 {
			fixed.insert(0, '0');
		}
	}
	fixed.parse::<f64>().unwrap_or(f64::NAN)
}

// ---------- statements ----------

#[derive(Clone, Debug)]
pub enum Node {
	Num(f64),
	Str(Rc<str>),
	None_,
	Name(Rc<str>),
	Neg(Box<Node>),
	List(Vec<Node>),
	Comp { body: Box<Node>, loops: Vec<Loop> },
	Bin { op: &'static str, left: Box<Node>, right: Box<Node> },
	Attr { of: Box<Node>, name: Rc<str> },
	Index { of: Box<Node>, index: Box<Node> },
	Call { func: Box<Node>, pos: Vec<Node>, named: Vec<(Rc<str>, Node)> },
	Pipe { left: Box<Node>, right: Box<Node> },
}

#[derive(Clone, Debug)]
pub struct Loop {
	/// The names a loop binds; `None` for a token that is no name (a JS engine binds it under a key no name reads).
	pub names: Vec<Option<Rc<str>>>,
	pub over: Node,
	pub cond: Option<Node>,
}

#[derive(Clone, Debug)]
pub struct Param {
	pub name: Rc<str>,
	pub fallback: Option<Node>,
}

#[derive(Clone, Debug)]
pub enum StmtKind {
	Def { name: Rc<str>, params: Vec<Param>, body: Node },
	Assign { name: Rc<str>, value: Node },
	Expr { value: Node },
}

#[derive(Clone, Debug)]
pub struct Stmt {
	pub kind: StmtKind,
	pub line: u32,
	pub end_line: u32,
}

/// Nesting deeper than this is refused with an error value (a JS engine runs out of stack much later and throws).
const MAX_NESTING: usize = 160;

struct Parser {
	toks: Vec<Token>,
	p: usize,
	depth: usize,
}

fn tok_json(tok: &Tok) -> String {
	match tok {
		Tok::Num(n) => fmt_number(*n),
		Tok::Str(s) | Tok::Id(s) => Value::Str(s.clone()).to_json(),
		Tok::Op(o) => Value::Str(o.to_string()).to_json(),
		Tok::Nl | Tok::Eof => "\"a line end\"".to_string(),
	}
}

impl Parser {
	fn peek(&self, o: usize) -> &Token {
		let at = (self.p + o).min(self.toks.len() - 1);
		&self.toks[at]
	}
	fn next(&mut self) -> Token {
		let at = self.p.min(self.toks.len() - 1);
		self.p += 1;
		self.toks[at].clone()
	}
	fn past_end(&self) -> bool {
		self.p >= self.toks.len()
	}
	fn is(&self, v: &str, o: usize) -> bool {
		matches!(&self.peek(o).tok, Tok::Op(op) if *op == v)
	}
	fn is_id(&self, v: &str) -> bool {
		matches!(&self.peek(0).tok, Tok::Id(id) if id == v)
	}
	fn expect(&mut self, v: &str) -> Res<Token> {
		let t = self.next();
		match &t.tok {
			Tok::Op(op) if *op == v => Ok(t),
			Tok::Eof => Err(ScriptError::new(format!("expected \"{v}\" but found the end"), t.line)),
			other => Err(ScriptError::new(format!("expected \"{v}\" but found {}", tok_json(other)), t.line)),
		}
	}
	fn guard(&mut self) -> Res<()> {
		self.depth += 1;
		if self.depth > MAX_NESTING {
			return Err(ScriptError::new("the expression is nested too deep", self.peek(0).line));
		}
		Ok(())
	}

	fn statements(&mut self) -> Res<Vec<Stmt>> {
		let mut out = Vec::new();
		while !matches!(self.peek(0).tok, Tok::Eof) {
			if matches!(self.peek(0).tok, Tok::Nl) {
				self.next();
				continue;
			}
			let line = self.peek(0).line;
			let kind = if self.is_id("def") && matches!(self.peek(1).tok, Tok::Id(_)) {
				self.next();
				let name: Rc<str> = match self.next().tok {
					Tok::Id(s) => s.into(),
					_ => unreachable_name(),
				};
				self.expect("(")?;
				let mut params = Vec::new();
				while !self.is(")", 0) {
					let t = self.next();
					let pname: Rc<str> = match t.tok {
						Tok::Id(s) => s.into(),
						_ => return Err(ScriptError::new("a def's parameters are names", t.line)),
					};
					let mut fallback = None;
					if self.is("=", 0) {
						self.next();
						fallback = Some(self.expr()?);
					}
					params.push(Param { name: pname, fallback });
					if !self.is(")", 0) {
						self.expect(",")?;
					}
				}
				self.expect(")")?;
				if self.is(":", 0) {
					self.next();
				} else {
					self.expect("=")?;
				}
				StmtKind::Def { name, params, body: self.expr()? }
			} else if matches!(self.peek(0).tok, Tok::Id(_)) && self.is("=", 1) && !self.is("=", 2) {
				let name: Rc<str> = match self.next().tok {
					Tok::Id(s) => s.into(),
					_ => unreachable_name(),
				};
				self.next();
				StmtKind::Assign { name, value: self.expr()? }
			} else {
				StmtKind::Expr { value: self.expr()? }
			};
			let end = self.peek(0).clone();
			if !matches!(end.tok, Tok::Nl | Tok::Eof) {
				return Err(ScriptError::new(format!("unexpected {} after the statement", tok_json(&end.tok)), end.line));
			}
			let end_line = if self.p > 0 { self.toks[(self.p - 1).min(self.toks.len() - 1)].line } else { line };
			out.push(Stmt { kind, line, end_line });
		}
		Ok(out)
	}

	fn expr(&mut self) -> Res<Node> {
		self.guard()?;
		let out = self.pipe();
		self.depth -= 1;
		out
	}
	fn pipe(&mut self) -> Res<Node> {
		let mut left = self.compare()?;
		while self.is("|", 0) {
			self.next();
			let right = self.compare()?;
			left = Node::Pipe { left: Box::new(left), right: Box::new(right) };
		}
		Ok(left)
	}
	fn compare(&mut self) -> Res<Node> {
		let mut left = self.additive()?;
		loop {
			let op = match &self.peek(0).tok {
				Tok::Op(op) if ["==", "!=", "<", ">", "<=", ">="].contains(op) => *op,
				_ => break,
			};
			self.next();
			let right = self.additive()?;
			left = Node::Bin { op, left: Box::new(left), right: Box::new(right) };
		}
		Ok(left)
	}
	fn additive(&mut self) -> Res<Node> {
		let mut left = self.term()?;
		while self.is("+", 0) || self.is("-", 0) {
			let op = if self.is("+", 0) { "+" } else { "-" };
			self.next();
			let right = self.term()?;
			left = Node::Bin { op, left: Box::new(left), right: Box::new(right) };
		}
		Ok(left)
	}
	fn term(&mut self) -> Res<Node> {
		let mut left = self.unary()?;
		while self.is("*", 0) || self.is("/", 0) || self.is("%", 0) {
			let op = if self.is("*", 0) {
				"*"
			} else if self.is("/", 0) {
				"/"
			} else {
				"%"
			};
			self.next();
			let right = self.unary()?;
			left = Node::Bin { op, left: Box::new(left), right: Box::new(right) };
		}
		Ok(left)
	}
	fn unary(&mut self) -> Res<Node> {
		self.guard()?;
		let out = if self.is("-", 0) {
			self.next();
			self.unary().map(|v| Node::Neg(Box::new(v)))
		} else if self.is("+", 0) {
			self.next();
			self.unary()
		} else {
			self.power()
		};
		self.depth -= 1;
		out
	}
	fn power(&mut self) -> Res<Node> {
		let base = self.postfix()?;
		if self.is("**", 0) {
			self.next();
			let right = self.unary()?;
			return Ok(Node::Bin { op: "**", left: Box::new(base), right: Box::new(right) });
		}
		Ok(base)
	}
	fn postfix(&mut self) -> Res<Node> {
		let mut node = self.primary()?;
		loop {
			if self.is("(", 0) {
				self.next();
				let (pos, named) = self.args(")")?;
				node = Node::Call { func: Box::new(node), pos, named };
			} else if self.is(".", 0) {
				self.next();
				let t = self.next();
				let name: Rc<str> = match t.tok {
					Tok::Id(s) => s.into(),
					_ => return Err(ScriptError::new("a name comes after a dot", t.line)),
				};
				node = Node::Attr { of: Box::new(node), name };
			} else if self.is("[", 0) {
				self.next();
				let index = self.expr()?;
				self.expect("]")?;
				node = Node::Index { of: Box::new(node), index: Box::new(index) };
			} else {
				return Ok(node);
			}
		}
	}
	fn args(&mut self, close: &str) -> Res<(Vec<Node>, Vec<(Rc<str>, Node)>)> {
		let (mut pos, mut named) = (Vec::new(), Vec::new());
		while !self.is(close, 0) {
			if matches!(self.peek(0).tok, Tok::Nl) {
				self.next();
				continue;
			}
			if matches!(self.peek(0).tok, Tok::Id(_)) && self.is("=", 1) && !self.is("=", 2) {
				let name: Rc<str> = match self.next().tok {
					Tok::Id(s) => s.into(),
					_ => unreachable_name(),
				};
				self.next();
				named.push((name, self.expr()?));
			} else {
				pos.push(self.expr()?);
			}
			if !self.is(close, 0) {
				self.expect(",")?;
			}
		}
		self.expect(close)?;
		Ok((pos, named))
	}
	fn primary(&mut self) -> Res<Node> {
		let t = self.next();
		match &t.tok {
			Tok::Num(n) => return Ok(Node::Num(*n)),
			Tok::Str(s) => return Ok(Node::Str(s.as_str().into())),
			Tok::Id(id) => {
				return Ok(match id.as_str() {
					"True" | "true" => Node::Num(1.0),
					"False" | "false" => Node::Num(0.0),
					"None" | "null" => Node::None_,
					_ => Node::Name(id.as_str().into()),
				})
			}
			Tok::Op("(") => {
				if self.is(")", 0) {
					self.next();
					return Ok(Node::List(vec![]));
				}
				let first = self.expr()?;
				if self.is(")", 0) {
					self.next();
					return Ok(first);
				}
				let mut items = vec![first];
				while self.is(",", 0) {
					self.next();
					if self.is(")", 0) {
						break;
					}
					items.push(self.expr()?);
				}
				self.expect(")")?;
				return Ok(Node::List(items));
			}
			Tok::Op("[") => {
				if self.is("]", 0) {
					self.next();
					return Ok(Node::List(vec![]));
				}
				let first = self.expr()?;
				if self.is_id("for") {
					let mut loops = Vec::new();
					while self.is_id("for") {
						self.next();
						let v = self.next();
						let first_name: Rc<str> = match v.tok {
							Tok::Id(s) => s.into(),
							_ => return Err(ScriptError::new("a name comes after for", v.line)),
						};
						let mut names = vec![Some(first_name)];
						while self.is(",", 0) {
							self.next();
							let t = self.next();
							if self.past_end() {
								// a JS engine reads past the end of the tokens here and throws a TypeError
								return Err(ScriptError::new("expected in", t.line));
							}
							names.push(match t.tok {
								Tok::Id(s) | Tok::Str(s) => Some(s.into()),
								Tok::Op(o) => Some(o.into()),
								_ => None,
							});
						}
						if !self.is_id("in") {
							return Err(ScriptError::new("expected in", self.peek(0).line));
						}
						self.next();
						let over = self.compare()?;
						let mut cond = None;
						if self.is_id("if") {
							self.next();
							cond = Some(self.compare()?);
						}
						loops.push(Loop { names, over, cond });
					}
					self.expect("]")?;
					return Ok(Node::Comp { body: Box::new(first), loops });
				}
				let mut items = vec![first];
				while self.is(",", 0) {
					self.next();
					if self.is("]", 0) {
						break;
					}
					items.push(self.expr()?);
				}
				self.expect("]")?;
				return Ok(Node::List(items));
			}
			_ => {}
		}
		let what = match &t.tok {
			Tok::Eof => "end".to_string(),
			Tok::Nl => "line end".to_string(),
			other => tok_json(other),
		};
		Err(ScriptError::new(format!("unexpected {what}"), t.line))
	}
}

fn unreachable_name() -> Rc<str> {
	// The callers checked the token kind just before.
	Rc::from("")
}

/// box-script.mjs `parse`.
pub fn parse(source: &str) -> Res<Vec<Stmt>> {
	let toks = tokenize(source)?;
	Parser { toks, p: 0, depth: 0 }.statements()
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn numbers_names_and_pipes_tokenize_as_in_javascript() {
		let toks = tokenize("a = 1.5e2 | f(.5, 2.)\n  | g\n# c\nb='x\\'y'").unwrap();
		let kinds: Vec<_> = toks.iter().map(|t| t.tok.clone()).collect();
		assert_eq!(kinds[2], Tok::Num(150.0));
		assert!(kinds.contains(&Tok::Num(0.5)) && kinds.contains(&Tok::Num(2.0)));
		assert!(kinds.contains(&Tok::Str("x'y".into())));
		// the newline before "| g" is gone; the one before b stays
		assert_eq!(kinds.iter().filter(|t| **t == Tok::Nl).count(), 3);
	}

	#[test]
	fn errors_carry_the_line() {
		assert_eq!(parse("a = 1\nb = (2").unwrap_err(), ScriptError::new("expected \")\" but found \"a line end\"", 2));
		assert_eq!(parse("\n\nx = @").unwrap_err(), ScriptError::new("unexpected character \"@\"", 3));
		assert_eq!(parse("x = \"ab").unwrap_err(), ScriptError::new("a string is not closed", 1));
		assert_eq!(parse("x = \u{1f600}").unwrap_err().message, "unexpected character \"\\ud83d\"");
	}
}
