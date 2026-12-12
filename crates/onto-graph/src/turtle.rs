use crate::{Error, Graph, Position, RDF, Term, Triple, XSD};
use std::collections::BTreeMap;
#[derive(Clone, Debug)]
struct Token {
    kind: Kind,
    line: usize,
    column: usize,
}
#[derive(Clone, Debug, PartialEq)]
enum Kind {
    Iri(String),
    Word(String),
    String(String),
    Mark(char),
    Type,
    Eof,
}
struct Lexer<'a> {
    text: &'a str,
    index: usize,
    line: usize,
    column: usize,
}
impl Lexer<'_> {
    fn peek(&self) -> Option<char> {
        self.text[self.index..].chars().next()
    }
    fn take(&mut self) -> Option<char> {
        let c = self.peek()?;
        self.index += c.len_utf8();
        if c == '\n' {
            self.line += 1;
            self.column = 1
        } else {
            self.column += 1
        }
        Some(c)
    }
    fn err(&self, msg: &str) -> Error {
        Error::new("PLG-2101", msg, self.line, self.column)
    }
    fn escape(&mut self, iri: bool) -> Result<char, Error> {
        let c = self.take().ok_or_else(|| self.err("incomplete escape"))?;
        match c {
            'u' | 'U' => {
                let count = if c == 'u' { 4 } else { 8 };
                let mut value = 0;
                for _ in 0..count {
                    let d = self
                        .take()
                        .and_then(|c| c.to_digit(16))
                        .ok_or_else(|| self.err("invalid Unicode escape"))?;
                    value = value * 16 + d;
                }
                char::from_u32(value).ok_or_else(|| self.err("invalid Unicode scalar"))
            }
            't' if !iri => Ok('\t'),
            'n' if !iri => Ok('\n'),
            'r' if !iri => Ok('\r'),
            'b' if !iri => Ok('\u{8}'),
            'f' if !iri => Ok('\u{c}'),
            '"' | '\'' | '\\' if !iri => Ok(c),
            _ => Err(self.err("invalid escape")),
        }
    }
    fn next(&mut self) -> Result<Token, Error> {
        loop {
            while self.peek().is_some_and(char::is_whitespace) {
                self.take();
            }
            if self.peek() == Some('#') {
                while self.peek().is_some_and(|c| c != '\n') {
                    self.take();
                }
            } else {
                break;
            }
        }
        let line = self.line;
        let column = self.column;
        let Some(c) = self.take() else {
            return Ok(Token {
                kind: Kind::Eof,
                line,
                column,
            });
        };
        let kind = match c {
            '<' => {
                let mut s = String::new();
                loop {
                    match self.take() {
                        Some('>') => break,
                        Some('\\') => s.push(self.escape(true)?),
                        Some(c)
                            if !c.is_control()
                                && !c.is_whitespace()
                                && !['<', '"', '{', '}', '|', '^', '`'].contains(&c) =>
                        {
                            s.push(c)
                        }
                        _ => return Err(self.err("invalid IRI reference")),
                    }
                }
                if s.len() > 2048 {
                    return Err(Error::new(
                        "PLG-2006",
                        "IRI length exceeds 2048 bytes",
                        line,
                        column,
                    ));
                }
                Kind::Iri(s)
            }
            '"' | '\'' => {
                let mut s = String::new();
                let triple =
                    self.peek() == Some(c) && self.text[self.index + c.len_utf8()..].starts_with(c);
                if triple {
                    self.take();
                    self.take();
                }
                loop {
                    let n = self.take().ok_or_else(|| self.err("unterminated string"))?;
                    if n == c {
                        if !triple {
                            break;
                        }
                        if self.peek() == Some(c)
                            && self.text[self.index + c.len_utf8()..].starts_with(c)
                        {
                            self.take();
                            self.take();
                            break;
                        }
                        s.push(n);
                    } else if n == '\\' {
                        s.push(self.escape(false)?);
                    } else if !triple && (n == '\n' || n == '\r') {
                        return Err(self.err("newline in short literal"));
                    } else {
                        s.push(n);
                    }
                    if s.len() > 131072 {
                        return Err(Error::new(
                            "PLG-2006",
                            "literal exceeds 131072 bytes",
                            line,
                            column,
                        ));
                    }
                }
                Kind::String(s)
            }
            '^' => {
                if self.take() != Some('^') {
                    return Err(self.err("expected ^^"));
                }
                Kind::Type
            }
            ';' | ',' | '[' | ']' | '(' | ')' => Kind::Mark(c),
            '.' if !self.peek().is_some_and(|c| c.is_ascii_digit()) => Kind::Mark('.'),
            _ => {
                let mut s = String::from(c);
                while let Some(n) = self.peek() {
                    if n.is_whitespace()
                        || [';', ',', '[', ']', '(', ')', '<', '>', '"', '\'', '^', '#']
                            .contains(&n)
                    {
                        break;
                    }
                    if n == '.' {
                        let rest = &self.text[self.index + 1..];
                        if rest.is_empty()
                            || rest.chars().next().is_some_and(|c| {
                                c.is_whitespace() || [';', ',', ']', ')', '#'].contains(&c)
                            })
                        {
                            break;
                        }
                    }
                    self.take();
                    if n == '\\' {
                        if matches!(self.peek(), Some('u' | 'U')) {
                            s.push(self.escape(true)?);
                            continue;
                        }
                        let escaped = self
                            .take()
                            .ok_or_else(|| self.err("incomplete local-name escape"))?;
                        if !"_~.-!$&'()*+,;=/?#@%".contains(escaped) {
                            return Err(self.err("invalid local-name escape"));
                        }
                        s.push(escaped);
                    } else {
                        s.push(n);
                    }
                }
                Kind::Word(s)
            }
        };
        Ok(Token { kind, line, column })
    }
}
struct Parser<'a> {
    lexer: Lexer<'a>,
    token: Token,
    prefixes: BTreeMap<String, String>,
    base: String,
    source: String,
    graph: Graph,
    blank: usize,
    depth: usize,
}
impl Parser<'_> {
    fn error(&self, msg: &str) -> Error {
        Error::new("PLG-2101", msg, self.token.line, self.token.column)
    }
    fn advance(&mut self) -> Result<Token, Error> {
        let next = self.lexer.next()?;
        Ok(std::mem::replace(&mut self.token, next))
    }
    fn mark(&mut self, c: char) -> Result<(), Error> {
        if self.token.kind != Kind::Mark(c) {
            return Err(self.error("expected punctuation"));
        }
        self.advance()?;
        Ok(())
    }
    fn absolute(&self, iri: &str) -> Result<String, Error> {
        resolve(&self.base, iri).ok_or_else(|| self.error("relative IRI has no absolute base"))
    }
    fn word_iri(&self, word: &str) -> Result<String, Error> {
        let (p, local) = word
            .split_once(':')
            .ok_or_else(|| self.error("expected prefixed IRI"))?;
        let prefix = self
            .prefixes
            .get(p)
            .ok_or_else(|| self.error("undefined prefix"))?;
        if local
            .chars()
            .any(|c| c.is_control() || ['{', '}', '|', '`'].contains(&c))
        {
            return Err(self.error("invalid prefixed name"));
        }
        let value = format!("{prefix}{local}");
        if value.len() > 2048 {
            return Err(Error::new(
                "PLG-2006",
                "IRI length exceeds 2048 bytes",
                self.token.line,
                self.token.column,
            ));
        }
        Ok(value)
    }
    fn blank(&mut self) -> Result<Term, Error> {
        self.blank += 1;
        if self.blank > 50000 {
            return Err(Error::new(
                "PLG-2006",
                "blank node limit exceeded",
                self.token.line,
                self.token.column,
            ));
        }
        Ok(Term::Blank(format!(
            "{}:generated:{}",
            self.source, self.blank
        )))
    }
    fn insert(
        &mut self,
        s: Term,
        p: String,
        o: Term,
        line: usize,
        column: usize,
    ) -> Result<(), Error> {
        self.graph.insert(
            Triple {
                subject: s,
                predicate: p,
                object: o,
            },
            Some(Position {
                source: self.source.clone(),
                line,
                column,
            }),
        );
        if self.graph.triples.len() > 200000 {
            return Err(Error::new(
                "PLG-2006",
                "triple limit exceeded",
                line,
                column,
            ));
        }
        Ok(())
    }
    fn term(&mut self, object: bool) -> Result<Term, Error> {
        if self.depth >= 32 && matches!(self.token.kind, Kind::Mark('[' | '(')) {
            return Err(Error::new(
                "PLG-2006",
                "collection nesting exceeds 32",
                self.token.line,
                self.token.column,
            ));
        }
        let token = self.token.clone();
        match token.kind {
            Kind::Iri(s) => {
                self.advance()?;
                Ok(Term::Iri(self.absolute(&s)?))
            }
            Kind::Word(s) if s.starts_with("_:") => {
                self.advance()?;
                if s.len() == 2 {
                    return Err(self.error("empty blank node label"));
                }
                Ok(Term::Blank(format!("{}:label:{}", self.source, &s[2..])))
            }
            Kind::Word(s) if s.contains(':') => {
                let iri = self.word_iri(&s)?;
                self.advance()?;
                Ok(Term::Iri(iri))
            }
            Kind::Word(s) if object => {
                self.advance()?;
                let datatype = if s == "true" || s == "false" {
                    "boolean"
                } else if valid_integer(&s) {
                    "integer"
                } else if valid_decimal(&s) {
                    "decimal"
                } else if valid_double(&s) {
                    "double"
                } else {
                    return Err(self.error("invalid RDF object"));
                };
                Ok(Term::literal(s, format!("{XSD}{datatype}")))
            }
            Kind::String(value) if object => {
                self.advance()?;
                let mut datatype = format!("{XSD}string");
                let mut language = None;
                if self.token.kind == Kind::Type {
                    self.advance()?;
                    datatype = self
                        .term(false)?
                        .as_iri()
                        .ok_or_else(|| self.error("datatype must be IRI"))?
                        .into();
                } else if let Kind::Word(tag) = &self.token.kind {
                    if let Some(tag) = tag.strip_prefix('@') {
                        if tag.is_empty()
                            || !tag.split('-').enumerate().all(|(i, p)| {
                                !p.is_empty()
                                    && p.chars().all(|c| {
                                        if i == 0 {
                                            c.is_ascii_alphabetic()
                                        } else {
                                            c.is_ascii_alphanumeric()
                                        }
                                    })
                            })
                        {
                            return Err(self.error("invalid language tag"));
                        }
                        language = Some(tag.to_ascii_lowercase());
                        datatype = format!("{RDF}langString");
                        self.advance()?;
                    }
                }
                Ok(Term::Literal {
                    value,
                    datatype,
                    language,
                })
            }
            Kind::Mark('[') => {
                self.advance()?;
                let node = self.blank()?;
                self.depth += 1;
                if self.token.kind != Kind::Mark(']') {
                    self.predicates(&node)?;
                }
                self.mark(']')?;
                self.depth -= 1;
                Ok(node)
            }
            Kind::Mark('(') => {
                self.advance()?;
                self.depth += 1;
                let mut values = Vec::new();
                while self.token.kind != Kind::Mark(')') {
                    if values.len() >= 4096 {
                        return Err(Error::new(
                            "PLG-2006",
                            "list exceeds 4096 items",
                            token.line,
                            token.column,
                        ));
                    }
                    values.push(self.term(true)?);
                }
                self.mark(')')?;
                self.depth -= 1;
                let mut tail = Term::iri(format!("{RDF}nil"));
                for value in values.into_iter().rev() {
                    let node = self.blank()?;
                    self.insert(
                        node.clone(),
                        format!("{RDF}first"),
                        value,
                        token.line,
                        token.column,
                    )?;
                    self.insert(
                        node.clone(),
                        format!("{RDF}rest"),
                        tail,
                        token.line,
                        token.column,
                    )?;
                    tail = node;
                }
                Ok(tail)
            }
            _ => Err(self.error("expected RDF term")),
        }
    }
    fn predicates(&mut self, subject: &Term) -> Result<(), Error> {
        loop {
            let token = self.token.clone();
            let predicate = if token.kind == Kind::Word("a".into()) {
                self.advance()?;
                format!("{RDF}type")
            } else {
                self.term(false)?
                    .as_iri()
                    .ok_or_else(|| self.error("predicate must be IRI"))?
                    .into()
            };
            loop {
                let object = self.term(true)?;
                self.insert(
                    subject.clone(),
                    predicate.clone(),
                    object,
                    token.line,
                    token.column,
                )?;
                if self.token.kind != Kind::Mark(',') {
                    break;
                }
                self.advance()?;
            }
            if self.token.kind != Kind::Mark(';') {
                break;
            }
            while self.token.kind == Kind::Mark(';') {
                self.advance()?;
            }
            if matches!(self.token.kind, Kind::Mark('.') | Kind::Mark(']')) {
                break;
            }
        }
        Ok(())
    }
    fn run(mut self) -> Result<Graph, Error> {
        while self.token.kind != Kind::Eof {
            if let Kind::Word(directive) = self.token.kind.clone() {
                if ["@prefix", "PREFIX", "@base", "BASE"].contains(&directive.as_str()) {
                    self.advance()?;
                    if directive.ends_with("prefix") || directive == "PREFIX" {
                        let Kind::Word(name) = self.advance()?.kind else {
                            return Err(self.error("expected prefix label"));
                        };
                        let Some(name) = name.strip_suffix(':') else {
                            return Err(self.error("expected prefix colon"));
                        };
                        if name.contains(':') {
                            return Err(self.error("invalid prefix"));
                        }
                        let Kind::Iri(iri) = self.advance()?.kind else {
                            return Err(self.error("expected prefix IRI"));
                        };
                        let iri = self.absolute(&iri)?;
                        self.prefixes.insert(name.into(), iri);
                    } else {
                        let Kind::Iri(iri) = self.advance()?.kind else {
                            return Err(self.error("expected base IRI"));
                        };
                        self.base = self.absolute(&iri)?;
                    }
                    if directive.starts_with('@') {
                        self.mark('.')?;
                    }
                    continue;
                }
            }
            let subject = self.term(false)?;
            if self.token.kind != Kind::Mark('.') {
                self.predicates(&subject)?;
            } else if !matches!(subject, Term::Blank(_)) {
                return Err(self.error("subject requires predicate"));
            }
            self.mark('.')?;
        }
        Ok(self.graph)
    }
}
fn signed(s: &str) -> &str {
    s.strip_prefix('+')
        .or_else(|| s.strip_prefix('-'))
        .unwrap_or(s)
}
fn valid_integer(s: &str) -> bool {
    let s = signed(s);
    !s.is_empty() && s.bytes().all(|c| c.is_ascii_digit())
}
fn valid_decimal(s: &str) -> bool {
    let s = signed(s);
    s.split_once('.').is_some_and(|(a, b)| {
        a.bytes().all(|c| c.is_ascii_digit())
            && !b.is_empty()
            && b.bytes().all(|c| c.is_ascii_digit())
    })
}
fn valid_double(s: &str) -> bool {
    let Some((m, e)) = s.split_once(['e', 'E']) else {
        return false;
    };
    let m = signed(m);
    valid_integer(e)
        && ((!m.is_empty() && m.bytes().all(|c| c.is_ascii_digit()))
            || m.split_once('.').is_some_and(|(a, b)| {
                (!a.is_empty() || !b.is_empty())
                    && a.bytes().all(|c| c.is_ascii_digit())
                    && b.bytes().all(|c| c.is_ascii_digit())
            }))
}
/// Resolve relative references without network access, removing dot segments.
fn resolve(base: &str, reference: &str) -> Option<String> {
    if reference.split_once(':').is_some_and(|(scheme, _)| {
        !scheme.is_empty()
            && scheme.chars().enumerate().all(|(i, c)| {
                if i == 0 {
                    c.is_ascii_alphabetic()
                } else {
                    c.is_ascii_alphanumeric() || ['+', '-', '.'].contains(&c)
                }
            })
    }) {
        return Some(reference.into());
    }
    let (scheme, rest) = base.split_once(':')?;
    if reference.starts_with("//") {
        return Some(format!("{scheme}:{reference}"));
    }
    let clean = base.split('#').next()?;
    if reference.starts_with('#') {
        return Some(format!("{clean}{reference}"));
    }
    let clean = clean.split('?').next()?;
    if reference.starts_with('?') {
        return Some(format!("{clean}{reference}"));
    }
    if reference.is_empty() {
        return Some(clean.into());
    }
    let origin = if let Some(rest) = rest.strip_prefix("//") {
        let authority = rest.split('/').next()?;
        format!("{scheme}://{authority}")
    } else {
        format!("{scheme}:")
    };
    let joined = if reference.starts_with('/') {
        format!("{origin}{reference}")
    } else {
        format!(
            "{}{reference}",
            clean
                .rsplit_once('/')
                .map(|(p, _)| format!("{p}/"))
                .unwrap_or_else(|| format!("{clean}/"))
        )
    };
    let suffix = joined.strip_prefix(&origin)?;
    let mut parts = Vec::new();
    for part in suffix.split('/') {
        match part {
            "." => {}
            ".." => {
                parts.pop();
            }
            _ => parts.push(part),
        }
    }
    Some(format!("{origin}{}", parts.join("/")))
}
pub fn parse(bytes: &[u8], source: &str, base: &str) -> Result<Graph, Error> {
    if bytes.len() > 4194304 {
        return Err(Error::new("PLG-1005", "file exceeds 4194304 bytes", 1, 1));
    }
    let bytes = bytes.strip_prefix(&[239, 187, 191]).unwrap_or(bytes);
    let text = std::str::from_utf8(bytes).map_err(|e| {
        let prefix = &bytes[..e.valid_up_to()];
        let line = prefix.iter().filter(|b| **b == b'\n').count() + 1;
        let column = prefix
            .iter()
            .rposition(|b| *b == b'\n')
            .map_or(prefix.len() + 1, |p| prefix.len() - p);
        Error::new(
            "PLG-2007",
            format!("invalid UTF-8 at byte offset {}", e.valid_up_to()),
            line,
            column,
        )
    })?;
    if text
        .chars()
        .any(|c| c.is_control() && !['\t', '\n', '\r'].contains(&c))
    {
        return Err(Error::new("PLG-2007", "forbidden control character", 1, 1));
    }
    let mut lexer = Lexer {
        text,
        index: 0,
        line: 1,
        column: 1,
    };
    let token = lexer.next()?;
    Parser {
        lexer,
        token,
        prefixes: BTreeMap::new(),
        base: base.into(),
        source: source.into(),
        graph: Graph::default(),
        blank: 0,
        depth: 0,
    }
    .run()
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn turtle_terms_lists_and_positions() {
        let graph = parse(
            br#"@prefix ex: <https://example.test/> .
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .
ex:a ex:p [ ex:q "long"@en-US ]; ex:list (1 true "a"^^xsd:string); ex:num 1.2e3 ."#,
            "a.ttl",
            "https://example.test/",
        )
        .unwrap();
        assert_eq!(graph.triples.len(), 10);
        let subject = Term::iri("https://example.test/a");
        let head = graph
            .objects(&subject, "https://example.test/list")
            .next()
            .unwrap();
        assert_eq!(graph.list(head).unwrap().len(), 3);
        assert!(graph.positions.values().all(|p| p.line > 0 && p.column > 0));
    }
    #[test]
    fn scoped_bnodes_and_relative_bases() {
        let text = br#"@base <https://example.test/a/b> . @prefix : <../ns#> . _:x :p <../c> ."#;
        let a = parse(text, "one", "https://example.test/").unwrap();
        let b = parse(text, "two", "https://example.test/").unwrap();
        assert_ne!(a.triples, b.triples);
        assert_eq!(
            a.triples.first().unwrap().object,
            Term::iri("https://example.test/c")
        );
    }
    #[test]
    fn unsupported_syntax_and_truncated_input_fail() {
        for text in [
            "<< <a> <b> <c> >> <p> <o> .",
            "VERSION \"1.2\"",
            "@prefix x: <urn:x> . x:a x:p [",
            "@prefix x: <urn:x> . x:a x:p (1 .",
            "@prefix x: <urn:x> . x:a x:p \"unterminated",
            "@prefix x: <urn:x> . x:a x:p \"x\"@-bad .",
        ] {
            assert!(parse(text.as_bytes(), "x", "https://x/").is_err(), "{text}");
        }
    }
}
