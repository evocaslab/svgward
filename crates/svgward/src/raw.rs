//! What only the raw text shows, read once from start to end before the parser.

use crate::Refused;

/// Attributes on one element. The parser compares every two of them.
const ATTRIBUTE_LIMIT: usize = 1_000;

/// The part of `text` before `end`, and the rest after it; all of it when `end` is missing.
fn cut<'a>(text: &'a str, end: &str) -> (&'a str, &'a str) {
    text.split_once(end).unwrap_or((text, ""))
}

/// The length of the tag at the start of `text`, up to its `>` outside quotes, and how many attributes it has.
fn tag(text: &str) -> (usize, usize) {
    let mut quote = None;
    let mut attributes = 0;
    for (at, byte) in text.bytes().enumerate() {
        match (quote, byte) {
            (Some(open), _) if open == byte => quote = None,
            (None, b'"' | b'\'') => quote = Some(byte),
            (None, b'=') => attributes += 1,
            (None, b'>') => return (at + 1, attributes),
            _ => {}
        }
    }
    (text.len(), attributes)
}

/// What follows a doctype, whose internal subset has comments, instructions and quoted text of its own.
fn after_doctype(mut text: &str) -> &str {
    let mut subset = false;
    while let Some(at) = text.find(['"', '\'', '<', '[', ']', '>']) {
        let (mark, rest) = text[at..].split_at(1);
        text = match mark {
            "<" if rest.starts_with("!--") => cut(&rest[3..], "-->").1,
            "<" if rest.starts_with('?') => cut(rest, "?>").1,
            "\"" | "'" => cut(rest, mark).1,
            ">" if !subset => return rest,
            _ => rest,
        };
        subset = mark == "[" || (subset && mark != "]");
    }
    ""
}

/// Numbers from 0x80 to 0x9F name control characters in XML and other characters, as `€`, in HTML.
fn references(text: &str, found: &mut Vec<String>) {
    for part in text.split("&#").skip(1) {
        let Some((number, _)) = part.split_once(';') else { return };
        let code =
            number.strip_prefix('x').map_or_else(|| number.parse().ok(), |hex| u32::from_str_radix(hex, 16).ok());
        let Some(code) = code.filter(|code| (0x80..=0x9f).contains(code)) else { continue };
        let finding = format!("character reference &#x{code:X}; that HTML reads as another character");
        if !found.contains(&finding) {
            found.push(finding);
        }
    }
}

/// Every character reference that HTML reads as another character.
///
/// # Errors
/// [`Refused`] for an element with over 1000 attributes.
pub fn remapped_references(text: &str) -> Result<Vec<String>, Refused> {
    let mut found = Vec::new();
    let mut rest = text;
    while let Some((before, after)) = rest.split_once('<') {
        references(before, &mut found);
        rest = if let Some(comment) = after.strip_prefix("!--") {
            cut(comment, "-->").1
        } else if let Some(data) = after.strip_prefix("![CDATA[") {
            cut(data, "]]>").1
        } else if let Some(instruction) = after.strip_prefix('?') {
            cut(instruction, "?>").1
        } else if let Some(doctype) = after.strip_prefix('!') {
            after_doctype(doctype)
        } else {
            let (len, attributes) = tag(after);
            if attributes > ATTRIBUTE_LIMIT {
                return Err(Refused(format!("an element with over {ATTRIBUTE_LIMIT} attributes")));
            }
            let (tag, rest) = after.split_at(len);
            references(tag, &mut found);
            rest
        };
    }
    references(rest, &mut found);
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::remapped_references;

    #[test]
    fn a_doctype_does_not_hide_what_follows_it() {
        for doctype in
            ["<!DOCTYPE a>", "<!DOCTYPE a '<b \">'>", "<!DOCTYPE a [<!-- it's > ]> --><?b ' ?><!ATTLIST b c '>'>] >"]
        {
            let many = format!("{doctype}<g {}/>", "a='>'".repeat(1_001));
            assert!(remapped_references(&many).is_err(), "{doctype}");
            let found = remapped_references(&format!("{doctype}<g a='&#x80;'/>&#128;&#x9f;")).unwrap_or_default();
            assert_eq!(found.len(), 2, "{doctype}");
        }
    }
}
