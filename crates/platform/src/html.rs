//! The Windows "HTML Format" wraps HTML in a header with byte offsets.

pub fn unwrap(raw: &str) -> Option<String> {
    let at = |key: &str| {
        raw.lines()
            .find_map(|l| l.strip_prefix(key))?
            .trim()
            .parse::<usize>()
            .ok()
    };
    raw.get(at("StartFragment:")?..at("EndFragment:")?).map(Into::into)
}

pub fn wrap(html: &str) -> String {
    let (head, tail) = ("<html><body><!--StartFragment-->", "<!--EndFragment--></body></html>");
    let header = |a: usize, b: usize, c: usize, d: usize| {
        format!(
            "Version:0.9\r\nStartHTML:{a:010}\r\nEndHTML:{b:010}\r\nStartFragment:{c:010}\r\nEndFragment:{d:010}\r\n"
        )
    };
    let start = header(0, 0, 0, 0).len();
    let from = start + head.len();
    let to = from + html.len();
    format!("{}{head}{html}{tail}", header(start, to + tail.len(), from, to))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wrapped_html_comes_back_unchanged() {
        for s in ["<b>hi</b>", "", "<i>é 漢字</i>"] {
            assert_eq!(unwrap(&wrap(s)).as_deref(), Some(s));
        }
    }

    #[test]
    fn bad_offsets_are_ignored() {
        assert_eq!(unwrap("StartFragment:5\r\nEndFragment:9999\r\n"), None);
        assert_eq!(unwrap("StartFragment:50\r\nEndFragment:3\r\n<b>"), None);
        assert_eq!(unwrap("<b>no header</b>"), None);
    }
}
