//! How much a small file can grow when a browser draws it: `<use>` copies its target, and a pattern, mask, clip path
//! or marker is drawn for the elements that name it, so a few levels that each name the next one multiply.
//!
//! References are read as a browser reads them: the first element with an id wins, a fragment is percent-decoded, and
//! `url(#id)` is read as CSS. References from a `<style>` sheet are not counted (that needs selector matching).

use std::collections::{HashMap, HashSet};

use crate::css;
use crate::rules::XLINK;
use crate::tree::{Element, Node};
use crate::{PAINT_LIMIT, Refused, USE_LIMIT};

/// Nested calls of [`Graph::size`]; a longer chain of references counts as over the limit.
const CHAIN_LIMIT: usize = 2_048;

/// Elements that are drawn where another element names them in `url(#id)`.
const DRAWN: [&str; 4] = ["pattern", "mask", "clipPath", "marker"];

enum Link {
    /// `<use href>`.
    Copy(String),
    /// Drawn once: a clip path or a mask of this element, the template of a pattern.
    Once(String),
    /// Inherited, so drawn for every element below too: fill, stroke, markers.
    Each(String),
}

struct Flat {
    drawn: bool,
    children: Vec<usize>,
    links: Vec<Link>,
}

#[derive(Default)]
struct Graph {
    flat: Vec<Flat>,
    ids: HashMap<String, usize>,
}

/// One walk: which links it follows, and where it stops counting.
struct Walk {
    paint: bool,
    limit: usize,
    stack: HashSet<usize>,
    memo: HashMap<usize, usize>,
}

/// The id a same-document reference names, before percent-decoding.
fn fragment(url: &str) -> Option<String> {
    let url: String = url.chars().filter(|c| !matches!(c, '\t' | '\n' | '\r')).collect();
    url.trim_matches(|c| c <= ' ').strip_prefix('#').map(str::to_owned)
}

fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while let Some(&byte) = bytes.get(i) {
        let code = text.get(i + 1..i + 3).filter(|h| byte == b'%' && h.bytes().all(|b| b.is_ascii_hexdigit()));
        if let Some(code) = code.and_then(|h| u8::from_str_radix(h, 16).ok()) {
            out.push(code);
            i += 3;
        } else {
            out.push(byte);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn links(e: &Element) -> Vec<Link> {
    let mut links = Vec::new();
    let href = e.get("href").filter(|h| !h.is_empty()).or_else(|| e.get_ns(XLINK, "href")).and_then(fragment);
    if let Some(id) = href {
        match e.local.as_str() {
            "use" => links.push(Link::Copy(id)),
            "pattern" => links.push(Link::Once(id)),
            _ => {}
        }
    }
    for a in e.attrs.iter().filter(|a| a.ns.is_empty() && a.value.contains('(')) {
        let value = a.value.to_ascii_lowercase();
        let inherited = match a.local.as_str() {
            "fill" | "stroke" | "marker-start" | "marker-mid" | "marker-end" => true,
            // An escape could spell any property.
            "style" => ["fill", "stroke", "marker", "\\"].iter().any(|p| value.contains(p)),
            _ => false,
        };
        let ids = css::scan(&a.value).refs.into_iter().filter_map(|url| fragment(&url));
        links.extend(ids.map(|id| if inherited { Link::Each(id) } else { Link::Once(id) }));
    }
    links
}

impl Graph {
    /// Comments count as one each.
    fn add(&mut self, e: &Element) -> usize {
        let index = self.flat.len();
        self.flat.push(Flat { drawn: DRAWN.contains(&e.local.as_str()), children: Vec::new(), links: links(e) });
        if let Some(id) = e.get("id").filter(|id| !id.is_empty()) {
            self.ids.entry(id.to_owned()).or_insert(index);
        }
        let mut children = Vec::new();
        for child in &e.children {
            match child {
                Node::Element(c) => children.push(self.add(c)),
                Node::Comment(_) => {
                    children.push(self.flat.len());
                    self.flat.push(Flat { drawn: false, children: Vec::new(), links: Vec::new() });
                }
                Node::Text(_) => {}
            }
        }
        self.flat[index].children = children;
        index
    }

    fn target(&self, id: &str) -> Option<usize> {
        self.ids.get(id).or_else(|| self.ids.get(&percent_decode(id))).copied()
    }

    /// The elements drawn for `key`, at most one over the limit; a cycle counts as over it.
    fn size(&self, key: usize, walk: &mut Walk) -> usize {
        let over = walk.limit + 1;
        if walk.stack.contains(&key) || walk.stack.len() > CHAIN_LIMIT {
            return over;
        }
        if let Some(&known) = walk.memo.get(&key) {
            return known;
        }
        walk.stack.insert(key);
        let flat = &self.flat[key];
        let mut total: usize = 1;
        for &child in &flat.children {
            total = total.saturating_add(self.size(child, walk));
        }
        let mut each: usize = 1;
        for link in &flat.links {
            let (Link::Copy(id) | Link::Once(id) | Link::Each(id)) = link;
            let Some(target) = self.target(id) else { continue };
            let followed = matches!(link, Link::Copy(_)) || (walk.paint && self.flat[target].drawn);
            if !followed {
                continue;
            }
            let size = self.size(target, walk);
            if matches!(link, Link::Each(_)) {
                each = each.saturating_add(size);
            } else {
                total = total.saturating_add(size);
            }
        }
        walk.stack.remove(&key);
        let capped = total.saturating_mul(each).min(over);
        walk.memo.insert(key, capped);
        capped
    }

    fn within(&self, paint: bool, limit: usize) -> bool {
        let mut walk = Walk { paint, limit, stack: HashSet::new(), memo: HashMap::new() };
        self.size(0, &mut walk) <= limit
    }
}

/// Refuse a file whose references expand to over [`USE_LIMIT`] elements, or to over [`PAINT_LIMIT`] drawn ones.
pub fn check(root: &Element) -> Result<(), Refused> {
    let mut graph = Graph::default();
    graph.add(root);
    if graph.flat.len() > USE_LIMIT || !graph.within(false, USE_LIMIT) {
        return Err(Refused(format!("<use> expands to over {USE_LIMIT} elements")));
    }
    if !graph.within(true, PAINT_LIMIT) {
        return Err(Refused(format!("patterns, masks, clip paths and markers expand to over {PAINT_LIMIT} elements")));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{fragment, percent_decode};

    #[test]
    fn a_fragment_is_read_like_a_url() {
        assert_eq!(fragment(" #\na ").as_deref(), Some("a"));
        assert_eq!(fragment("https://e/#a"), None);
        assert_eq!(percent_decode("%61%4E%zz%é%"), "aN%zz%é%");
    }
}
