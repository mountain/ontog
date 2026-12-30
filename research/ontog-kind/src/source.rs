//! Framing for explicitly loaded program sources. The WD1 reader still owns
//! record boundaries, comments inside definitions and the meaning of slots.
use std::{
    collections::{BTreeMap, BTreeSet},
    io,
};

#[derive(Debug, Default)]
pub struct Source {
    pub imports: Vec<String>,
    pub definitions: BTreeMap<String, String>,
}

// WD1 N1. Imports are local module names, never filesystem paths.
pub fn valid_atom(s: &str) -> bool {
    s.split('-').all(|part| {
        !part.is_empty()
            && part
                .bytes()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
    }) && !matches!(s, "con" | "prn" | "aux" | "nul")
        && !matches!(
            s.as_bytes(),
            [b'c', b'o', b'm', b'1'..=b'9'] | [b'l', b'p', b't', b'1'..=b'9']
        )
}

fn margin(line: &str) -> &str {
    &line[..line.len() - line.trim_start_matches([' ', '\t']).len()]
}

fn ignored(line: &str) -> bool {
    let text = line.trim_start_matches([' ', '\t']);
    text.trim().is_empty() || text.starts_with("# ") || text.starts_with("#\t")
}

fn body(lines: &[&str]) -> Option<String> {
    // Compare raw prefixes. A tab is not a prescribed number of spaces.
    let indent = lines
        .iter()
        .filter(|s| !ignored(s))
        .map(|s| margin(s))
        .reduce(|a, b| &a[..a.bytes().zip(b.bytes()).take_while(|(x, y)| x == y).count()])?;
    let mut out = String::new();
    for &line in lines {
        let text = line.strip_prefix(indent).unwrap_or(line);
        let leading = margin(text);
        let rest = &text[leading.len()..];
        // A bare brace can also be a mathematical constant. Only remove
        // one escape on a line made entirely of backslashes and a brace.
        if rest.starts_with('\\')
            && rest.trim_start_matches('\\').trim_end_matches([' ', '\t']) == "}"
        {
            out.push_str(leading);
            out.push_str(&rest[1..]);
        } else {
            out.push_str(text);
        }
        out.push('\n');
    }
    Some(out)
}

pub fn parse(text: &str) -> io::Result<Source> {
    let mut source = Source::default();
    let mut imported = BTreeSet::new();
    let mut lines = text
        .strip_prefix('\u{feff}')
        .unwrap_or(text)
        .lines()
        .enumerate();
    while let Some((i, line)) = lines.next() {
        if ignored(line) {
            continue;
        }
        let error = |msg: &str| {
            io::Error::new(io::ErrorKind::InvalidData, format!("line {}: {msg}", i + 1))
        };
        let head = line.trim_matches([' ', '\t']);
        if let Some(name) = head.strip_prefix('{').and_then(|s| s.strip_suffix('}')) {
            if !name.strip_suffix(".ontog").is_some_and(valid_atom) {
                return Err(error("expected {module.ontog}"));
            }
            if !imported.insert(name) {
                return Err(error(&format!("duplicate import {name}")));
            }
            source.imports.push(name.to_owned());
            continue;
        }
        let name = head
            .strip_suffix('{')
            .filter(|s| s.ends_with([' ', '\t']))
            .ok_or_else(|| error("expected instance.kind {"))?
            .trim_end_matches([' ', '\t']);
        if !name
            .split_once('.')
            .is_some_and(|(a, b)| valid_atom(a) && valid_atom(b) && b != "ontog")
        {
            return Err(error(&format!("invalid definition {name}")));
        }
        if source.definitions.contains_key(name) {
            return Err(error(&format!("duplicate definition {name}")));
        }
        // Only a closing brace aligned with the opening declaration ends a
        // definition. Never count braces in templates, formulas or SVG.
        let opening = margin(line);
        let mut raw = Vec::new();
        loop {
            let (_, next) = lines
                .next()
                .ok_or_else(|| error(&format!("unclosed definition {name}")))?;
            if next
                .strip_prefix(opening)
                .is_some_and(|s| s.trim_end_matches([' ', '\t']) == "}")
            {
                break;
            }
            raw.push(next);
        }
        let data = body(&raw).ok_or_else(|| error(&format!("empty definition {name}")))?;
        source.definitions.insert(name.to_owned(), data);
    }
    if source.definitions.is_empty() && source.imports.is_empty() {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "empty module"));
    }
    Ok(source)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_leaves_wd1_content_intact() {
        let source = parse("\u{feff}# first\r\n {b.ontog}\r\n{a.ontog}\r\n\
            a-b.schemeta {\r\n\t{relation:choice}｜{template:identity}\r\n\r\n# note\r\n\talternatives\r\n\t{occurrence:index}\r\n}\r\n\
            ink.relation {\n    {text:line}\n\n    \\# title\n\n      #123  \n\n    {a.ontog}\n}\n").unwrap();
        assert_eq!(source.imports, ["b.ontog", "a.ontog"]);
        assert_eq!(
            source.definitions["a-b.schemeta"],
            "{relation:choice}｜{template:identity}\n\n# note\nalternatives\n{occurrence:index}\n"
        );
        assert_eq!(
            source.definitions["ink.relation"],
            "{text:line}\n\n\\# title\n\n  #123  \n\n{a.ontog}\n"
        );
    }

    #[test]
    fn no_brace_counting() {
        let src = parse(" forms.relation {\n    {symbol:symbol}\n\n    {\n\n    }\n\n    $}\n\n    {{p}-city:c}\n }\t").unwrap();
        assert_eq!(
            src.definitions["forms.relation"],
            "{symbol:symbol}\n\n{\n\n}\n\n$}\n\n{{p}-city:c}\n"
        );
        for count in 0..8 {
            let slashes = "\\".repeat(count);
            let source = parse(&format!(
                "symbols.relation {{\n{{symbol:s}}\n\n\\{slashes}}}\n}}"
            ))
            .unwrap();
            assert_eq!(
                source.definitions["symbols.relation"],
                format!("{{symbol:s}}\n\n{slashes}}}\n")
            );
        }
    }

    #[test]
    fn reject_invalid_layout_and_names() {
        for input in [
            "# nothing",
            "#not-a-comment",
            "{../a.ontog}",
            "{a.b.ontog}",
            "{a.ontog}\n{a.ontog}",
            "a.ontog {\n{text:t}\n}",
            "Foo.type {\n{text:t}\n}",
            "a.aux {\n{text:t}\n}",
            "a--b.type {\n{text:t}\n}",
            "x.kind {\n# empty\n}",
            "a.b {\n{text:t}\n  }",
            "a.b {\n{text:t}\n}\na.b {\n{text:t}\n}",
            "}",
            "a.b {\n{text:t}\n}\ntrailing",
        ] {
            assert!(parse(input).is_err(), "accepted {input:?}");
        }
    }
}
