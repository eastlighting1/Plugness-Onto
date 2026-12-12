//! Comment-preserving Turtle formatting, guarded by RDF graph equivalence.
use onto_graph::Error;

#[derive(Clone, Debug)]
struct Token {
    text: String,
    line: usize,
    own_line: bool,
}
fn tokens(source: &str) -> Vec<Token> {
    let b = source.as_bytes();
    let mut out = Vec::new();
    let (mut i, mut line) = (0, 1);
    while i < b.len() {
        if b[i].is_ascii_whitespace() {
            if b[i] == b'\n' {
                line += 1;
            }
            i += 1;
            continue;
        }
        let start = i;
        let start_line = line;
        let own_line = source[..i]
            .rsplit('\n')
            .next()
            .unwrap_or("")
            .trim()
            .is_empty();
        match b[i] {
            b'#' => {
                while i < b.len() && b[i] != b'\n' {
                    i += 1;
                }
            }
            b'<' => {
                i += 1;
                while i < b.len() {
                    let c = b[i];
                    i += 1;
                    if c == b'\\' && i < b.len() {
                        i += 1;
                    } else if c == b'>' {
                        break;
                    }
                }
            }
            q @ (b'\'' | b'"') => {
                let long = b.get(i..i + 3).is_some_and(|s| s == [q, q, q]);
                let width = if long { 3 } else { 1 };
                i += width;
                while i < b.len() {
                    if b[i] == b'\\' {
                        i = (i + 2).min(b.len());
                        continue;
                    }
                    if b[i] == b'\n' {
                        line += 1;
                    }
                    if b[i] == q && (!long || b.get(i..i + 3).is_some_and(|s| s == [q, q, q])) {
                        i += width;
                        break;
                    }
                    i += 1;
                }
            }
            b';' | b',' | b'[' | b']' | b'(' | b')' => {
                i += 1;
            }
            b'^' if b.get(i + 1) == Some(&b'^') => {
                i += 2;
            }
            b'.' if b
                .get(i + 1)
                .is_none_or(|c| c.is_ascii_whitespace() || *c == b'#') =>
            {
                i += 1;
            }
            _ => {
                i += 1;
                while i < b.len() && !b[i].is_ascii_whitespace() && !b";,[]()\"'<#^".contains(&b[i])
                {
                    if b[i] == b'.'
                        && b.get(i + 1)
                            .is_none_or(|c| c.is_ascii_whitespace() || *c == b'#')
                    {
                        break;
                    }
                    i += 1;
                }
            }
        }
        out.push(Token {
            text: source[start..i].trim_end_matches('\r').into(),
            line: start_line,
            own_line,
        });
    }
    out
}
fn semantic_key(statement: &[Token]) -> (u8, String, String) {
    let words: Vec<_> = statement
        .iter()
        .filter(|t| !t.text.starts_with('#'))
        .collect();
    if words.is_empty() {
        return (0, String::new(), String::new());
    }
    if words[0].text.eq_ignore_ascii_case("@prefix") || words[0].text.eq_ignore_ascii_case("PREFIX")
    {
        return (
            0,
            words.get(1).map_or("", |t| t.text.as_str()).into(),
            String::new(),
        );
    }
    if words[0].text.eq_ignore_ascii_case("@base") || words[0].text.eq_ignore_ascii_case("BASE") {
        return (0, String::new(), String::new());
    }
    let class = words
        .windows(2)
        .find(|pair| pair[0].text == "a")
        .map_or("", |p| p[1].text.as_str());
    let rank = if class.ends_with("Tool") {
        1
    } else if class.ends_with(":Domain") {
        2
    } else if class.ends_with(":Class") {
        3
    } else if class.ends_with(":Rule") {
        4
    } else {
        5
    };
    (rank, class.into(), words[0].text.clone())
}
fn write_space(out: &mut String) {
    if !out.ends_with([' ', '\n']) && !out.is_empty() {
        out.push(' ');
    }
}
fn new_line(out: &mut String, indent: usize) {
    while out.ends_with(' ') {
        out.pop();
    }
    if !out.ends_with('\n') {
        out.push('\n');
    }
    out.push_str(&"    ".repeat(indent));
}
fn normalize_literals(statement: &mut [Token]) {
    for token in statement {
        if !token.text.starts_with(['\"', '\'']) {
            continue;
        }
        let input = format!("<https://s> <https://p> {} .", token.text);
        let Ok(graph) = onto_graph::parse(input.as_bytes(), "literal", "https://base/") else {
            continue;
        };
        if let Some(onto_graph::Term::Literal { value, .. }) =
            graph.triples.iter().next().map(|t| &t.object)
        {
            token.text = if value.contains('\n') {
                format!(
                    "\"\"\"{}\"\"\"",
                    value
                        .replace('\\', "\\\\")
                        .replace('\"', "\\\"")
                        .replace('\r', "\\r")
                )
            } else {
                serde_json::to_string(value).expect("string serialization")
            };
        }
    }
}
fn order_predicates(statement: &mut Vec<Token>) {
    // Comments remain attached to their original predicate; sorting a comment
    // free statement never needs to infer an author's comment association.
    if statement.iter().any(|t| t.text.starts_with('#'))
        || statement.first().is_none_or(|t| t.text.starts_with('@'))
    {
        return;
    }
    let Some(end) = statement.iter().rposition(|t| t.text == ".") else {
        return;
    };
    if end < 3 {
        return;
    }
    let mut groups = Vec::new();
    let mut start = 1;
    let mut depth = 0;
    for (i, t) in statement.iter().enumerate().take(end).skip(1) {
        match t.text.as_str() {
            "[" | "(" => depth += 1,
            "]" | ")" => depth -= 1,
            ";" if depth == 0 => {
                if i > start {
                    groups.push(statement[start..i].to_vec());
                }
                start = i + 1;
            }
            _ => {}
        }
    }
    if start < end {
        groups.push(statement[start..end].to_vec());
    }
    let key = |group: &Vec<Token>| {
        let predicate = group[0].text.as_str();
        let local = predicate
            .rsplit([':', '#'])
            .next()
            .unwrap_or(predicate)
            .trim_end_matches('>');
        if predicate == "a" || local == "type" {
            return (0, 0, predicate.to_owned());
        }
        if local == "comment" {
            return (1, 0, predicate.to_owned());
        }
        let row = onto_project::mapping()
            .iter()
            .position(|row| {
                row["terms"]
                    .as_array()
                    .is_some_and(|a| a.iter().any(|v| v == local))
            })
            .unwrap_or(usize::MAX);
        (2, row, predicate.to_owned())
    };
    groups.sort_by_key(key);
    let mut result = vec![statement[0].clone()];
    for (index, group) in groups.into_iter().enumerate() {
        if index > 0 {
            let mut separator = statement[0].clone();
            separator.text = ";".into();
            result.push(separator);
        }
        result.extend(group);
    }
    result.extend_from_slice(&statement[end..]);
    *statement = result;
}
fn render(statement: &[Token]) -> String {
    let mut out = String::new();
    let (mut blank, mut list) = (0usize, 0usize);
    let mut previous = "";
    for (index, token) in statement.iter().enumerate() {
        let text = token.text.as_str();
        if text.starts_with('#') {
            if token.own_line {
                new_line(&mut out, usize::from(previous == ";") + blank);
            } else {
                write_space(&mut out);
            }
            out.push_str(text);
            new_line(&mut out, usize::from(previous == ";") + blank);
            continue;
        }
        match text {
            ";" => {
                write_space(&mut out);
                out.push(';');
                if list == 0 {
                    new_line(&mut out, 1 + blank);
                } else {
                    out.push(' ');
                }
            }
            "." => {
                write_space(&mut out);
                out.push('.');
            }
            "," => {
                while out.ends_with(' ') {
                    out.pop();
                }
                out.push_str(", ");
            }
            "[" => {
                write_space(&mut out);
                out.push_str("[ ");
                blank += 1;
            }
            "]" => {
                blank = blank.saturating_sub(1);
                write_space(&mut out);
                out.push(']');
            }
            "(" => {
                write_space(&mut out);
                out.push_str("( ");
                list += 1;
            }
            ")" => {
                list = list.saturating_sub(1);
                write_space(&mut out);
                out.push(')');
            }
            "^^" => {
                while out.ends_with(' ') {
                    out.pop();
                }
                out.push_str(text);
            }
            _ => {
                let suffix = previous == "^^"
                    || text.starts_with('@') && index > 0 && previous.starts_with(['\"', '\'']);
                if !suffix {
                    write_space(&mut out);
                }
                out.push_str(text);
            }
        }
        previous = text;
    }
    out.trim().to_owned() + "\n"
}
pub fn format(bytes: &[u8], file: &str) -> Result<(String, bool), Error> {
    let original = std::str::from_utf8(bytes).map_err(|e| {
        Error::new(
            "PLG-2007",
            format!("invalid UTF-8 at {}", e.valid_up_to()),
            0,
            0,
        )
    })?;
    let source = original.strip_prefix('\u{feff}').unwrap_or(original);
    let before = onto_graph::parse(bytes, file, "https://plugness.local/format/")?;
    let all = tokens(source);
    let (mut level, mut last) = (0isize, "");
    for token in &all {
        if token.text.starts_with('#') {
            // A comment alone inside a collection/object is not anchored to a
            // statement/predicate. Do not guess where the author meant it.
            if token.own_line && level > 0 && last != ";" {
                return Ok((original.into(), true));
            }
        } else {
            match token.text.as_str() {
                "[" | "(" => level += 1,
                "]" | ")" => level -= 1,
                _ => {}
            }
            last = &token.text;
        }
    }
    let mut statements: Vec<Vec<Token>> = Vec::new();
    let mut current = Vec::new();
    level = 0;
    let mut end_line = None;
    for token in all {
        if let Some(line) = end_line {
            if token.text.starts_with('#') && token.line == line && !token.own_line {
                current.push(token);
                statements.push(std::mem::take(&mut current));
                end_line = None;
                continue;
            }
            statements.push(std::mem::take(&mut current));
            end_line = None;
        }
        match token.text.as_str() {
            "[" | "(" => level += 1,
            "]" | ")" => level -= 1,
            "." if level == 0 => end_line = Some(token.line),
            _ => {}
        }
        current.push(token);
    }
    if !current.is_empty() {
        statements.push(current);
    }
    for statement in &mut statements {
        normalize_literals(statement);
        order_predicates(statement);
    }
    // Repeated/base directives can change relative-name meaning. Their lexical
    // order is significant, so only sort ordinary prefix/resource documents.
    let mut prefixes = std::collections::BTreeSet::new();
    let sortable = statements.iter().all(|s| {
        let t: Vec<_> = s.iter().filter(|t| !t.text.starts_with('#')).collect();
        if t.is_empty() {
            return false;
        }
        if ["@base", "BASE", "PREFIX"].contains(&t[0].text.as_str()) {
            return false;
        }
        if t[0].text == "@prefix" {
            return prefixes.insert(t.get(1).map(|t| t.text.clone()).unwrap_or_default());
        }
        true
    });
    if sortable {
        statements.sort_by_key(|s| semantic_key(s));
    }
    let formatted = statements
        .iter()
        .map(|s| render(s))
        .collect::<Vec<_>>()
        .join("\n");
    let after = onto_graph::parse(formatted.as_bytes(), file, "https://plugness.local/format/")?;
    if onto_graph::canonical::canonicalize(&before)?.triples
        != onto_graph::canonical::canonicalize(&after)?.triples
    {
        return Err(Error::new(
            "PLG-2101",
            "formatter changed RDF meaning",
            0,
            0,
        ));
    }
    Ok((formatted, false))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preserves_comments_iris_literals_and_is_idempotent() {
        let source=b"@prefix p:<https://plugness.dev/onto/core#>.\r\n@prefix ex:<https://ex/>.\r\n# purpose\r\nex:b a p:Blueprint; # class note\r\n# instruction note\r\np:instructions \"hash #; [ . literal\";p:uses(ex:read ex:write). # end\r\n";
        let (formatted, warning) = format(source, "test.ttl").unwrap();
        assert!(!warning);
        assert!(!formatted.contains('\r'));
        for comment in ["# purpose", "# class note", "# instruction note", "# end"] {
            assert_eq!(formatted.matches(comment).count(), 1);
        }
        assert_eq!(
            format(formatted.as_bytes(), "test.ttl").unwrap(),
            (formatted, false)
        );
    }
    #[test]
    fn unsupported_comment_is_byte_preserved_with_warning() {
        let source =
            b"@prefix ex: <https://ex/> . ex:s ex:p (\n# between list items\n ex:a ex:b) .\r\n";
        assert_eq!(
            format(source, "test.ttl").unwrap(),
            (String::from_utf8(source.to_vec()).unwrap(), true)
        );
    }
}
