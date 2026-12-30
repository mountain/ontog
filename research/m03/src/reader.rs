//! Single-file, uncompressed Metamath input. The two relations preserve source
//! order. Their consumer resolves labels and scopes, including unmatched braces.
use ontog_wd1::Table;
use std::{io, str::SplitAsciiWhitespace};

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.to_owned())
}

struct Tokens<'a>(SplitAsciiWhitespace<'a>);

impl<'a> Tokens<'a> {
    fn next(&mut self) -> io::Result<Option<&'a str>> {
        loop {
            match self.0.next() {
                Some("$(") => loop {
                    let token = self.0.next().ok_or_else(|| invalid("unclosed comment"))?;
                    if token == "$)" {
                        break;
                    }
                    if token.contains("$(") || token.contains("$)") {
                        return Err(invalid("nested or embedded comment delimiter"));
                    }
                },
                Some("$)") => return Err(invalid("unexpected comment terminator")),
                Some("$[" | "$]") => return Err(invalid("file inclusion is unsupported")),
                other => return Ok(other),
            }
        }
    }

    fn require(&mut self, message: &str) -> io::Result<&'a str> {
        self.next()?.ok_or_else(|| invalid(message))
    }
}

fn label(token: &str) -> io::Result<&str> {
    if token
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
    {
        Ok(token)
    } else {
        Err(invalid(&format!("invalid label {token}")))
    }
}

pub fn read_mm(text: &str) -> io::Result<(Table, Table)> {
    parse(text, false)
}

/// Keep compressed bodies as lexical tokens for an external instruction reader.
/// The strict M0.3 entry point continues to reject all compressed proofs.
pub fn read_proof_tokens(text: &str) -> io::Result<(Table, Table)> {
    parse(text, true)
}

fn parse(text: &str, encoded: bool) -> io::Result<(Table, Table)> {
    if !text
        .bytes()
        .all(|b| b.is_ascii_graphic() || b.is_ascii_whitespace())
    {
        return Err(invalid("expected printable ASCII and ASCII whitespace"));
    }
    let mut statements = Table::parse(
        "source.relation",
        "{marker:kind}｜{name:label}｜{sequence:body}",
    )?;
    let mut steps = Table::parse("proof.relation", "{name:theorem}｜{name:label}")?;
    let mut tokens = Tokens(text.split_ascii_whitespace());
    while let Some(first) = tokens.next()? {
        let (kind, name) = match first {
            "${" | "$}" => {
                statements
                    .rows
                    .push(vec![first.into(), "-".into(), "-".into()]);
                continue;
            }
            "$c" | "$v" | "$d" => (first, "-"),
            _ => {
                let name = label(first)?;
                let kind = tokens.require("missing statement after label")?;
                if !matches!(kind, "$f" | "$e" | "$a" | "$p") {
                    return Err(invalid("expected $f, $e, $a or $p after label"));
                }
                (kind, name)
            }
        };
        let end = if kind == "$p" { "$=" } else { "$." };
        let mut body = Vec::new();
        loop {
            let token = tokens.require("unterminated statement")?;
            if token == end {
                break;
            }
            if token.contains('$') {
                return Err(invalid(&format!(
                    "unexpected {token} in {kind}, expected {end}"
                )));
            }
            body.push(token);
        }
        if body.is_empty() || (kind == "$f" && body.len() != 2) || (kind == "$d" && body.len() < 2)
        {
            return Err(invalid(&format!("invalid {kind} statement length")));
        }
        statements
            .rows
            .push(vec![kind.into(), name.into(), body.join(" ")]);
        if kind == "$p" {
            let start = steps.rows.len();
            let mut compressed = false;
            loop {
                match tokens.require("unterminated proof")? {
                    "$." => break,
                    step if encoded
                        && (compressed || (steps.rows.len() == start && step == "(")) =>
                    {
                        if step.contains('$') {
                            return Err(invalid("unexpected keyword in proof"));
                        }
                        compressed = true;
                        steps.rows.push(vec![name.into(), step.into()]);
                    }
                    "(" => return Err(invalid("compressed proofs are unsupported")),
                    "?" => return Err(invalid("incomplete proofs are unsupported")),
                    step => steps.rows.push(vec![name.into(), label(step)?.into()]),
                }
            }
            if steps.rows.len() == start {
                return Err(invalid("empty proof"));
            }
        }
    }
    Ok((statements, steps))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preserves_declarations_and_repeated_references() {
        let (source, proof) = read_mm(
            "$c wff |- $. ${ $v x y $. $d x y $. h_1 $f wff x $. h-2 $e |- x $. \
             a $a |- x $. $} t.1 $p |-\n x $= h_1 $( $[ inert $] $) h_1 a $.",
        )
        .unwrap();
        assert_eq!(source.rows[1], ["${", "-", "-"]);
        assert_eq!(source.rows[3], ["$d", "-", "x y"]);
        assert_eq!(source.rows[7], ["$}", "-", "-"]);
        assert_eq!(source.rows[8], ["$p", "t.1", "|- x"]);
        assert_eq!(proof.rows, [["t.1", "h_1"], ["t.1", "h_1"], ["t.1", "a"]]);
    }

    #[test]
    fn rejects_malformed_or_unsupported_input() {
        for text in [
            "$[ a.mm $]",
            "$( open",
            "$( $( $) $)",
            "$)",
            "$c é $.",
            "$v x\0 $.",
            "a $v x $.",
            "$a x $.",
            "a!",
            "$d x $.",
            "f $f x $.",
            "$c x$.",
            "a $e $.",
            "a $p x $.",
            "a $p x $= $.",
            "a $p x $= ( b ) A $.",
            "a $p x $= ? $.",
            "a $p x $= b",
            "a $p x $= $v $.",
        ] {
            assert!(read_mm(text).is_err(), "{text:?}");
        }
    }
}
