//! How much a small file can grow when a browser draws it: `<use>` copies its target, and a pattern, mask, clip path
//! or marker is drawn for the elements that name it, so a few levels that each name the next one multiply.
//!
//! The count is an upper estimate. References are read as a browser reads them: the first element with an id wins, a
//! fragment is percent-decoded, and `url(#id)` is read as CSS, in attributes, animations, custom properties and
//! sheets. A rule of a sheet counts for every element its last simple selector takes ([`Target`]). A marker counts
//! once per vertex, a custom property once per `var()` in the file. A mask or a clip path counts again for every element
//! below that may take the value of its parent, and what is drawn elsewhere also gets what its own parents set.

use std::collections::{HashMap, HashSet};

use crate::css::{self, Decl, Target};
use crate::rules::XLINK;
use crate::tree::{Element, Node};
use crate::{PAINT_LIMIT, Refused, USE_LIMIT};

/// Nested calls of [`Graph::cost`]; a longer chain of references counts as over the limit. It stays above
/// [`crate::DEPTH_LIMIT`] and small enough for the 2 MB stack of a spawned thread in a debug build.
const CHAIN_LIMIT: usize = 1_024;
/// Links in one file, and links and children that both walks visit together; more counts as over the limit.
const WORK_LIMIT: usize = 250_000;

/// Elements that are drawn where another element names them in `url(#id)`.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Drawn {
    Pattern,
    Marker,
    /// A mask or a clip path.
    Cover,
}

/// How an element names another.
#[derive(Clone, Copy, PartialEq, Eq)]
enum How {
    /// `<use href>`.
    Copy,
    /// Drawn once: a clip path or a mask of this element, the template of a pattern.
    Once,
    /// `fill` and `stroke`, inherited by every element below.
    Paint,
    /// The first or the last marker of every shape below.
    End,
    /// Markers of every vertex below.
    Vertex,
    /// A custom property, or one that cannot be read: it may be used below for anything, as often as `var()` stands
    /// in the file.
    Custom,
}

impl How {
    fn of(property: &str) -> Self {
        match property {
            "fill" | "stroke" => Self::Paint,
            "marker-start" | "marker-end" => Self::End,
            "marker" | "marker-mid" => Self::Vertex,
            "mask" | "mask-image" | "-webkit-mask" | "-webkit-mask-image" | "clip-path" | "-webkit-clip-path" => {
                Self::Once
            }
            _ => Self::Custom,
        }
    }
}

/// The value may be that of the parent, for a property that is not inherited and draws something, or for one that
/// cannot be read.
fn takes(property: &str, value: &str) -> bool {
    let draws = property.starts_with("mask")
        || property.starts_with("-webkit-mask")
        || property.contains("clip-path")
        || property.starts_with("--")
        || matches!(property, "" | "all");
    draws && (value.contains('\\') || value.to_ascii_lowercase().contains("inherit"))
}

#[derive(Default)]
struct Flat {
    parent: Option<usize>,
    drawn: Option<Drawn>,
    /// It may have the mask or the clip path of its parent.
    takes: bool,
    children: Vec<usize>,
    links: Vec<(How, String)>,
    /// The same links by index, only those that draw something.
    targets: Vec<(How, usize)>,
    /// A shape that can have markers, and its vertices.
    shape: bool,
    vertices: usize,
}

/// What drawing an element costs, each at most one over the limit.
#[derive(Clone, Copy)]
struct Cost {
    elements: usize,
    shapes: usize,
    vertices: usize,
    /// The elements in it that may have the mask or the clip path of their parent.
    takers: usize,
    /// The most paint an element in it has, which a marker can take over (`context-fill`).
    paint: usize,
}

struct Graph {
    flat: Vec<Flat>,
    ids: HashMap<String, usize>,
    /// Animations with their parent: they act on their target.
    animations: Vec<(usize, Element)>,
    /// References in sheets, by the elements they are for.
    sheet: HashMap<Target, Vec<(How, String)>>,
    sheet_links: usize,
    /// The elements that may take the mask or the clip path of their parent by a sheet.
    sheet_takes: HashSet<Target>,
    /// Vertices any shape may get from a sheet or from its parent (`d: path(...)`).
    sheet_vertices: usize,
    /// An animation changes classes, so every rule may take every element.
    classes_change: bool,
    /// How often a custom property may stand in one value.
    uses: usize,
    context: bool,
}

/// One walk: which links it follows, and where it stops counting. `steps` goes on from the walk before.
struct Walk {
    paint: bool,
    limit: usize,
    steps: usize,
    /// The place on the path from the root of every element on it.
    path: HashMap<usize, usize>,
    memo: HashMap<usize, Cost>,
}

impl Walk {
    /// Count one visit; false when there are none left.
    const fn step(&mut self) -> bool {
        self.steps += 1;
        self.steps <= WORK_LIMIT
    }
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

/// The first link of an element that is not empty, as a browser picks it.
fn href(e: &Element) -> Option<String> {
    e.get("href").filter(|h| !h.is_empty()).or_else(|| e.get_ns(XLINK, "href")).and_then(fragment)
}

/// At most how many vertices path data or a list of points gives: the numbers one vertex takes, by command.
fn vertices(data: &str) -> usize {
    let (mut total, mut numbers, mut per_vertex) = (0_usize, 0_usize, 2);
    let (mut in_number, mut has_dot) = (false, false);
    let mut last = ' ';
    for c in data.chars() {
        let exponent = in_number && matches!(c, 'e' | 'E');
        if exponent {
            has_dot = true; // a `.` after an exponent starts a number
        } else if c.is_ascii_digit() {
            numbers += usize::from(!in_number);
            in_number = true;
        } else if matches!(c, '+' | '-') && in_number && matches!(last, 'e' | 'E') {
            // the sign of the exponent
        } else if matches!(c, '+' | '-' | '.') {
            let inside = in_number && ((c == '.' && !has_dot) || matches!(last, '+' | '-'));
            numbers += usize::from(!inside);
            in_number = true;
            has_dot = c == '.';
        } else {
            in_number = false;
            if c.is_ascii_alphabetic() {
                total += numbers.div_ceil(per_vertex) + 1;
                numbers = 0;
                per_vertex = match c.to_ascii_lowercase() {
                    'm' | 'l' | 't' => 2,
                    's' | 'q' => 4,
                    // the two flags of an arc may be written as one number with the next
                    'a' => 5,
                    'c' => 6,
                    _ => 1,
                };
            }
        }
        if !in_number {
            has_dot = false;
        }
        last = c;
    }
    total + numbers.div_ceil(per_vertex)
}

/// Vertices a style may give a shape with `d: path(...)`, in an estimate that also holds for escapes.
fn style_vertices(style: &str) -> usize {
    if style.contains('\\') || style.to_ascii_lowercase().contains("path(") {
        style.split(|c: char| !c.is_ascii_digit()).filter(|n| !n.is_empty()).count()
            + style.chars().filter(char::is_ascii_alphabetic).count()
    } else {
        0
    }
}

fn links(e: &Element) -> Vec<(How, String)> {
    let mut links = Vec::new();
    if matches!(e.local.as_str(), "use" | "pattern") {
        let how = if e.local == "use" { How::Copy } else { How::Once };
        links.extend(href(e).map(|id| (how, id)));
    }
    for a in e.attrs.iter().filter(|a| a.ns.is_empty() && a.value.contains('(')) {
        let decls = css::scan(&a.value).decls;
        if a.local == "style" {
            links.extend(decls.iter().flat_map(named));
        } else {
            let how = Some(How::of(&a.local)).filter(|how| *how != How::Custom).unwrap_or(How::Once);
            links.extend(decls.iter().flat_map(|d| &d.refs).filter_map(|url| Some((how, fragment(url)?))));
        }
    }
    links
}

/// An attribute or the style of the element may take the mask or the clip path of its parent.
fn takes_from_parent(e: &Element) -> bool {
    e.attrs.iter().filter(|a| a.ns.is_empty()).any(|a| {
        if a.local == "style" {
            css::scan(&a.value).decls.iter().any(|decl| takes(&decl.property, &decl.value))
        } else {
            takes(&a.local, &a.value)
        }
    })
}

/// The references of one declaration.
fn named(decl: &Decl) -> impl Iterator<Item = (How, String)> {
    let how = How::of(&decl.property);
    decl.refs.iter().filter_map(move |url| Some((how, fragment(url)?)))
}

impl Graph {
    fn new(root: &Element) -> Result<Self, Refused> {
        let mut graph = Self {
            flat: Vec::new(),
            ids: HashMap::new(),
            animations: Vec::new(),
            sheet: HashMap::new(),
            sheet_links: 0,
            sheet_takes: HashSet::new(),
            sheet_vertices: 0,
            classes_change: false,
            uses: 2, // a property that cannot be read may be both fill and stroke
            context: false,
        };
        let mut targets = Vec::new();
        graph.add(root, 0, &mut targets);
        graph.animate();
        graph.resolve(&targets)?;
        Ok(graph)
    }

    /// Comments count as one each.
    fn add(&mut self, e: &Element, parent: usize, targets: &mut Vec<HashSet<Target>>) -> usize {
        let index = self.flat.len();
        let drawn = match e.local.as_str() {
            "pattern" => Some(Drawn::Pattern),
            "marker" => Some(Drawn::Marker),
            "mask" | "clipPath" => Some(Drawn::Cover),
            _ => None,
        };
        let shape =
            matches!(e.local.as_str(), "path" | "line" | "polyline" | "polygon" | "rect" | "circle" | "ellipse");
        let points = match e.local.as_str() {
            "path" => e.get("d").map_or(0, vertices),
            "polyline" | "polygon" => e.get("points").map_or(0, vertices),
            _ => 0,
        };
        let styled = style_vertices(e.get("style").unwrap_or_default());
        if !shape {
            // A shape below may take it.
            let data = e.get("d").map_or(0, vertices);
            self.sheet_vertices = self.sheet_vertices.saturating_add(styled).saturating_add(data);
        }
        self.flat.push(Flat {
            parent: (index > 0).then_some(parent),
            drawn,
            takes: takes_from_parent(e),
            links: links(e),
            shape,
            vertices: if shape { points.max(5) + styled } else { 0 },
            ..Flat::default()
        });
        targets.push(Target::of(e));
        for a in e.attrs.iter().filter(|a| a.ns.is_empty()) {
            self.count_uses(&a.value, a.local == "style");
        }
        if e.local == "style" {
            self.add_sheet(&e.own_text());
        }
        if e.get("attributeName").is_some() {
            let bare = Element { children: Vec::new(), ..e.clone() };
            self.animations.push((parent, bare));
        }
        if let Some(id) = e.get("id").filter(|id| !id.is_empty()) {
            self.ids.entry(id.to_owned()).or_insert(index);
        }
        let mut children = Vec::new();
        for child in &e.children {
            match child {
                Node::Element(c) => children.push(self.add(c, index, targets)),
                Node::Comment(_) => {
                    children.push(self.flat.len());
                    self.flat.push(Flat::default());
                    targets.push(HashSet::new());
                }
                Node::Text(_) => {}
            }
        }
        self.flat[index].children = children;
        index
    }

    /// Count the places where a custom property may be put in. One made of others can double at every step, so with
    /// such a one every count is over the limit.
    fn count_uses(&mut self, css: &str, declares: bool) {
        let lower = css.to_ascii_lowercase();
        self.context |= lower.contains("context-") || lower.contains('\\');
        let uses = |text: &str| ["var(", "inherit(", "\\"].iter().map(|name| text.matches(name).count()).sum::<usize>();
        let count = uses(&lower);
        self.uses = self.uses.saturating_add(count);
        if declares
            && count > 0
            && css::scan(&lower).decls.iter().any(|d| d.property.starts_with("--") && uses(&d.value) > 0)
        {
            self.uses = usize::MAX;
        }
    }

    fn add_sheet(&mut self, sheet: &str) {
        self.count_uses(sheet, true);
        self.sheet_vertices = self.sheet_vertices.saturating_add(style_vertices(sheet));
        let decls = css::scan(sheet).decls;
        for decl in decls.iter().filter(|decl| takes(&decl.property, &decl.value)) {
            self.sheet_takes.extend(decl.targets.iter().cloned());
        }
        for decl in decls.iter().filter(|decl| !decl.refs.is_empty()) {
            for target in decl.targets.iter() {
                self.sheet_links += decl.refs.len();
                if self.sheet_links <= WORK_LIMIT {
                    self.sheet.entry(target.clone()).or_default().extend(named(decl));
                }
            }
        }
    }

    /// Give what an animation names to the element it changes.
    fn animate(&mut self) {
        for (parent, e) in std::mem::take(&mut self.animations) {
            let target = href(&e).and_then(|id| self.target(&id)).unwrap_or(parent);
            let name = e.get("attributeName").unwrap_or_default().trim().to_ascii_lowercase();
            self.classes_change |= name == "class" || name == "id";
            let single = ["from", "to", "by"].into_iter().filter_map(|part| e.get(part));
            let list = e.get("values").into_iter().flat_map(|value| value.split(';'));
            for value in single.chain(list) {
                let refs = css::scan(value).decls.into_iter().flat_map(|decl| decl.refs);
                let links = refs.filter_map(|url| Some((How::of(&name), fragment(&url)?)));
                self.flat[target].links.extend(links);
                self.flat[target].takes |= takes(&name, value);
                if name != "d" && name != "points" {
                    continue;
                }
                if self.flat[target].shape {
                    self.flat[target].vertices += vertices(value);
                } else {
                    self.sheet_vertices = self.sheet_vertices.saturating_add(vertices(value));
                }
            }
        }
    }

    /// Find the element behind every link, those of the sheets included.
    fn resolve(&mut self, targets: &[HashSet<Target>]) -> Result<(), Refused> {
        let any_takes = self.classes_change && !self.sheet_takes.is_empty();
        for (flat, own) in self.flat.iter_mut().zip(targets) {
            flat.takes |= any_takes || own.iter().any(|target| self.sheet_takes.contains(target));
        }
        let index = |links: &[(How, String)]| -> Vec<(How, usize)> {
            let found = links.iter().filter_map(|(how, id)| Some((*how, self.target(id)?)));
            found.filter(|(how, to)| *how == How::Copy || self.flat[*to].drawn.is_some()).collect()
        };
        let sheet = self.sheet.iter().map(|(target, links)| (target, index(links)));
        let sheet: HashMap<_, _> = sheet.filter(|(_, links)| !links.is_empty()).collect();
        let mut total = self.sheet_links.saturating_sub(WORK_LIMIT).saturating_mul(WORK_LIMIT + 1);
        let mut found = Vec::with_capacity(self.flat.len());
        for (flat, own) in self.flat.iter().zip(targets) {
            let mut links = index(&flat.links);
            let rules: Vec<_> = if self.classes_change {
                sheet.values().collect()
            } else {
                own.iter().filter_map(|target| sheet.get(target)).collect()
            };
            total += links.len() + rules.iter().map(|rule| rule.len()).sum::<usize>();
            if total > WORK_LIMIT {
                return Err(too_many_links());
            }
            links.extend(rules.into_iter().flatten().copied());
            found.push(links);
        }
        let above = self.links_above(&found, total)?;
        for ((flat, links), above) in self.flat.iter_mut().zip(found).zip(above) {
            flat.targets = links;
            flat.targets.extend(above);
            flat.vertices = flat.vertices.saturating_add(if flat.shape { self.sheet_vertices } else { 0 });
        }
        Ok(())
    }

    /// What each pattern, mask, clip path and marker gets from the elements around it: it is drawn elsewhere, but its
    /// content has the inherited values of its own place. `total` counts the links so far.
    fn links_above(&self, found: &[Vec<(How, usize)>], mut total: usize) -> Result<Vec<Vec<(How, usize)>>, Refused> {
        let takes = self.flat.iter().any(|flat| flat.takes);
        let passes = |how: How| how != How::Copy && (takes || how != How::Once);
        let mut all = Vec::with_capacity(self.flat.len());
        for flat in &self.flat {
            let mut links = Vec::new();
            let mut at = flat.parent.filter(|_| flat.drawn.is_some());
            while let Some(above) = at {
                let before = links.len();
                links.extend(found[above].iter().copied().filter(|(how, _)| passes(*how)));
                total += links.len() - before;
                if total > WORK_LIMIT {
                    return Err(too_many_links());
                }
                at = self.flat[above].parent;
            }
            all.push(links);
        }
        Ok(all)
    }

    fn target(&self, id: &str) -> Option<usize> {
        self.ids.get(id).or_else(|| self.ids.get(&percent_decode(id))).copied()
    }

    /// The cost of drawing `key`, and the highest place on the path that a cycle in it goes back to. A `<use>` cycle
    /// counts as over the limit; a browser leaves out a pattern, mask, clip path or marker inside itself.
    fn cost(&self, key: usize, walk: &mut Walk) -> (Cost, usize) {
        let over = walk.limit + 1;
        let endless = Cost { elements: over, shapes: over, vertices: over, takers: over, paint: over };
        if !walk.step() || walk.path.contains_key(&key) || walk.path.len() > CHAIN_LIMIT {
            return (endless, usize::MAX);
        }
        if let Some(&known) = walk.memo.get(&key) {
            return (known, usize::MAX);
        }
        let place = walk.path.len();
        walk.path.insert(key, place);
        let flat = &self.flat[key];
        let mut back = usize::MAX;
        let mut sum = Cost {
            elements: 1,
            shapes: usize::from(flat.shape),
            vertices: flat.vertices,
            takers: usize::from(flat.takes),
            paint: 1,
        };
        let copies = flat.targets.iter().filter(|(how, _)| *how == How::Copy).map(|(_, to)| to);
        for &part in flat.children.iter().chain(copies) {
            if walk.steps > WORK_LIMIT {
                return (endless, usize::MAX);
            }
            let (cost, to) = self.cost(part, walk);
            back = back.min(to);
            sum.elements = sum.elements.saturating_add(cost.elements);
            sum.shapes = sum.shapes.saturating_add(cost.shapes);
            sum.vertices = sum.vertices.saturating_add(cost.vertices);
            sum.takers = sum.takers.saturating_add(cost.takers);
            sum.paint = sum.paint.max(cost.paint);
        }
        let (mut paint, mut marks) = (1_usize, 0_usize);
        for &(how, to) in &flat.targets {
            if !walk.step() {
                return (endless, usize::MAX);
            }
            let Some(drawn) = self.flat[to].drawn.filter(|_| walk.paint && how != How::Copy) else { continue };
            let custom = how == How::Custom;
            let follows = match drawn {
                Drawn::Pattern => custom || how == How::Paint || how == How::Once,
                Drawn::Marker => custom || how == How::End || how == How::Vertex,
                Drawn::Cover => custom || how == How::Once,
            };
            if !follows {
                continue;
            }
            if let Some(&at) = walk.path.get(&to) {
                back = back.min(at);
                continue;
            }
            let (cost, at) = self.cost(to, walk);
            back = back.min(at);
            let elements = cost.elements.saturating_mul(if custom { self.uses } else { 1 });
            match (drawn, how) {
                (Drawn::Marker, How::End) => marks = marks.saturating_add(elements.saturating_mul(sum.shapes)),
                (Drawn::Marker, _) => marks = marks.saturating_add(elements.saturating_mul(sum.vertices)),
                (_, How::Once) => {
                    let times = sum.takers.saturating_add(1);
                    sum.elements = sum.elements.saturating_add(elements.saturating_mul(times));
                }
                _ => paint = paint.saturating_add(elements),
            }
        }
        sum.paint = sum.paint.saturating_mul(paint).min(over);
        let marks = marks.saturating_mul(if self.context { sum.paint } else { paint });
        sum.elements = sum.elements.saturating_mul(paint).saturating_add(marks).min(over);
        sum.shapes = sum.shapes.min(over);
        sum.vertices = sum.vertices.min(over);
        sum.takers = sum.takers.min(over);
        walk.path.remove(&key);
        if back >= place {
            walk.memo.insert(key, sum); // nothing was left out because of where the walk came from
            back = usize::MAX;
        }
        (sum, back)
    }

    /// `steps` counts the visits of every walk over the file.
    fn within(&self, paint: bool, limit: usize, steps: &mut usize) -> bool {
        let mut walk = Walk { paint, limit, steps: *steps, path: HashMap::new(), memo: HashMap::new() };
        let elements = self.cost(0, &mut walk).0.elements;
        *steps = walk.steps;
        elements <= limit
    }
}

fn too_many_links() -> Refused {
    Refused(format!("over {WORK_LIMIT} references to patterns, masks, clip paths and markers"))
}

/// Refuse a file of over [`USE_LIMIT`] elements, one whose `<use>` expands to over that, or one whose patterns, masks,
/// clip paths and markers expand to over [`PAINT_LIMIT`].
pub fn check(root: &Element) -> Result<(), Refused> {
    let graph = Graph::new(root)?;
    if graph.flat.len() > USE_LIMIT {
        return Err(Refused(format!("holds over {USE_LIMIT} elements")));
    }
    let mut steps = 0;
    if !graph.within(false, USE_LIMIT, &mut steps) {
        return Err(Refused(format!("<use> expands to over {USE_LIMIT} elements")));
    }
    if !graph.within(true, PAINT_LIMIT, &mut steps) {
        return Err(Refused(format!("patterns, masks, clip paths and markers expand to over {PAINT_LIMIT} elements")));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{fragment, percent_decode, vertices};

    #[test]
    fn a_fragment_is_read_like_a_url() {
        assert_eq!(fragment(" #\na ").as_deref(), Some("a"));
        assert_eq!(fragment("https://e/#a"), None);
        assert_eq!(percent_decode("%61%4E%zz%é%"), "aN%zz%é%");
    }

    #[test]
    fn vertices_are_never_counted_too_low() {
        for (data, least) in [
            ("M0 0h1h1h1", 4),
            ("M0 0h1 1-1-1.5.5.5", 8),
            ("M0,0 1,1 2,2z", 4),
            ("M0 0h1e-5-1e+5.5", 4),
            ("M0 0a1 1 0 0110 5 1 1 0 0110 5", 3),
            ("0,0 1,1 2,2", 3),
            ("M0 0h-.5.5+1", 4),
        ] {
            let got = vertices(data);
            assert!((least..=least * 3).contains(&got), "{data}: {got}");
        }
    }
}
