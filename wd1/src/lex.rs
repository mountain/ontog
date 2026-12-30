//! Physical line framing shared by headers and records. No template syntax is
//! interpreted here. A comment starts with "# " or "#\t" after indentation.
pub fn blocks(src: &str) -> Vec<Vec<(usize, String)>> {
    let mut out = Vec::new();
    let mut block = Vec::new();
    let src = src.strip_prefix('\u{feff}').unwrap_or(src);
    for (index, line) in src.lines().enumerate() {
        if line.trim().is_empty() {
            if !block.is_empty() {
                out.push(std::mem::take(&mut block));
            }
            continue;
        }
        let content = line.trim_start_matches([' ', '\t']);
        if content.starts_with("# ") || content.starts_with("#\t") {
            continue;
        }
        let mut value = line.to_owned();
        // Before a leading hash, n + 1 backslashes encode n literal ones.
        // Delete exactly one and never reinterpret the result as a comment.
        if content.starts_with('\\') && content.trim_start_matches('\\').starts_with('#') {
            value.remove(line.len() - content.len());
        }
        block.push((index + 1, value));
    }
    if !block.is_empty() {
        out.push(block);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::blocks;

    #[test]
    fn comments_are_transparent_and_coordinates_are_physical() {
        let src = "\u{feff}# note\r\n \t\r\n{city:c}\r\n\r\n杭州\r\n  #\t中文\r\n\tHangzhou  \r\n# comment\r\n\r\n\r\n宁波\r\n# end";
        assert_eq!(
            blocks(src),
            vec![
                vec![(3, "{city:c}".into())],
                vec![(5, "杭州".into()), (7, "\tHangzhou  ".into())],
                vec![(11, "宁波".into())],
            ]
        );
        assert!(blocks("\n# comment\n\n \t#\t\n\t").is_empty());
        assert!(blocks("").is_empty());
    }

    #[test]
    fn hashes_in_content_are_preserved() {
        let lines = [
            "#",
            "#1",
            "#1b3548",
            "#天气",
            r##"<path stroke="#1b3548"/>"##,
            "  /199#",
            "1#00",
            "keep # the rest",
            r"inline \# here",
            r"  \path",
            "\u{feff}# not the first line",
        ];
        let input = lines.join("\n");
        let expected: Vec<_> = lines
            .iter()
            .enumerate()
            .map(|(i, s)| (i + 1, s.to_string()))
            .collect();
        assert_eq!(blocks(&input), vec![expected]);
    }

    #[test]
    fn leading_hash_escape_round_trips() {
        for n in 0..10 {
            for body in ["# heading", "#", "#1b3548", "#\t标题"] {
                let literal = format!(" \t{}{body}  ", "\\".repeat(n));
                let encoded = format!(" \t{}{body}  ", "\\".repeat(n + 1));
                assert_eq!(blocks(&encoded), vec![vec![(1, literal)]]);
            }
        }
    }
}
