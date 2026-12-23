//! Class profiles: rules chosen by the kind of SVG, on top of the safety allowlist. A rule for logos (a name, a
//! colour that follows the page) is wrong for a generated diagram or a decorative icon.
//!
//! The behaviour spec is `tests/profiles.json` (`crates/svgward/tests/profiles.rs`); the table is in
//! `docs/profiles.md`.

use std::path::Path;

use crate::motion;
use crate::rules::{SVG, head};
use crate::tree::{Element, Node};
use crate::{Refused, inspect_tree_allowing};

/// Cycle lengths an animation may use when the repo lists none, in milliseconds.
pub const DURATIONS_MS: [f64; 12] =
    [100.0, 150.0, 200.0, 300.0, 400.0, 500.0, 1000.0, 1500.0, 2000.0, 3000.0, 4000.0, 5000.0];

/// The class of an SVG file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Profile {
    /// Brand mark or lockup.
    Logo,
    /// UI icon.
    Icon,
    /// A larger drawing.
    Illustration,
    /// Generated diagram.
    Diagram,
    /// A file a user sent.
    Upload,
    /// Any SVG that moves.
    Animated,
}

impl Profile {
    /// Every profile, in the order the documentation lists them.
    pub const ALL: [Self; 6] =
        [Self::Logo, Self::Icon, Self::Illustration, Self::Diagram, Self::Upload, Self::Animated];

    /// The name on the command line and in `svgward.toml`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Logo => "logo",
            Self::Icon => "icon",
            Self::Illustration => "illustration",
            Self::Diagram => "diagram",
            Self::Upload => "upload",
            Self::Animated => "animated",
        }
    }

    /// The profile called `name`.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|p| p.name() == name)
    }

    /// The size budget in bytes.
    #[must_use]
    pub const fn max_bytes(self) -> usize {
        match self {
            Self::Logo => 10 * 1024,
            Self::Icon => 2 * 1024,
            Self::Illustration => 50 * 1024,
            Self::Diagram => 100 * 1024,
            Self::Upload => 1024 * 1024,
            Self::Animated => 15 * 1024,
        }
    }
}

/// What a repo may change about a profile.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Options {
    /// A size budget instead of the profile's.
    pub max_bytes: Option<usize>,
    /// The file is only ever shown as an image, so a `diagram` may keep its `<script>`.
    pub served_as_image: bool,
    /// Allowed animation cycle lengths in milliseconds instead of [`DURATIONS_MS`].
    pub durations_ms: Option<Vec<f64>>,
}

fn any_element(e: &Element, test: &impl Fn(&Element) -> bool) -> bool {
    test(e) || e.children.iter().any(|c| matches!(c, Node::Element(c) if any_element(c, test)))
}

fn style_contains(root: &Element, needle: &str) -> bool {
    any_element(root, &|e| {
        let sheet = (e.local == "style").then(|| e.own_text().to_ascii_lowercase());
        sheet.is_some_and(|s| s.contains(needle))
            || e.attrs.iter().any(|a| a.value.to_ascii_lowercase().contains(needle))
    })
}

fn has_text_child(root: &Element, tag: &str) -> bool {
    root.children
        .iter()
        .any(|c| matches!(c, Node::Element(c) if c.ns == SVG && c.local == tag && !c.own_text().trim().is_empty()))
}

fn view_box_problem(root: &Element) -> Option<&'static str> {
    let Some(value) = root.get("viewBox") else { return Some("no viewBox") };
    let numbers: Option<Vec<f64>> = value
        .split(|c: char| c.is_whitespace() || c == ',')
        .filter(|p| !p.is_empty())
        .map(|p| p.parse::<f64>().ok().filter(|n| n.is_finite()))
        .collect();
    let good = numbers.is_some_and(|n| n.len() == 4 && n[2] > 0.0 && n[3] > 0.0);
    (!good).then_some("viewBox is not four numbers with a positive size")
}

fn name_problem(root: &Element, profile: Profile) -> Option<&'static str> {
    if root.get("aria-hidden") == Some("true") {
        return None;
    }
    let labelled = ["aria-label", "aria-labelledby"].iter().any(|a| root.get(a).is_some_and(|v| !v.trim().is_empty()));
    let named = labelled || has_text_child(root, "title");
    if profile == Profile::Icon {
        return (!named).then_some("no <title>, aria-label or aria-hidden=\"true\"");
    }
    if !named || root.get("role") != Some("img") {
        return Some("needs role=\"img\" with a <title>, or aria-hidden=\"true\"");
    }
    (profile == Profile::Diagram && !has_text_child(root, "desc")).then_some("no <desc>")
}

/// A file made for one background (`logo-dark.svg`, `mark-on-light.svg`) keeps its fixed colours.
fn is_one_background_variant(path: &Path) -> bool {
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or_default().to_ascii_lowercase();
    stem.split(['-', '_', '.']).any(|part| part == "dark" || part == "light")
}

fn colour_problem(root: &Element, profile: Profile, path: &Path) -> Option<&'static str> {
    let current = style_contains(root, "currentcolor");
    let scheme = style_contains(root, "prefers-color-scheme");
    match profile {
        Profile::Icon => (!current).then_some("colour does not follow the page: use currentColor"),
        Profile::Logo | Profile::Animated => (!current && !scheme && !is_one_background_variant(path))
            .then_some("no prefers-color-scheme rule or currentColor"),
        Profile::Diagram => (!current && !scheme && !style_contains(root, "var(--"))
            .then_some("no theme: a custom property, prefers-color-scheme or currentColor"),
        Profile::Illustration | Profile::Upload => None,
    }
}

fn fixed_size(root: &Element, attr: &str) -> bool {
    root.get(attr).is_some_and(|v| {
        let v = v.trim();
        !v.ends_with('%') && v != "auto"
    })
}

/// Every finding of one SVG text checked as `profile`.
///
/// The safety findings of [`crate::inspect`] come first, then the profile's own, each starting with `<profile>:`.
/// `path` only tells a one-background colour variant by its name.
///
/// # Errors
/// [`Refused`], as [`crate::inspect`].
pub fn check_profile(text: &str, path: &Path, profile: Profile, options: &Options) -> Result<Vec<String>, Refused> {
    let allow_script = profile == Profile::Diagram && options.served_as_image;
    let (mut findings, root) = inspect_tree_allowing(text, allow_script)?;
    let mut found: Vec<String> = Vec::new();
    let mut add = |problem: &str| found.push(problem.to_owned());

    let budget = options.max_bytes.unwrap_or_else(|| profile.max_bytes());
    if text.len() > budget {
        add(&format!("{} bytes, over the budget of {budget}", text.len()));
    }
    if profile != Profile::Upload {
        let page = [view_box_problem(&root), name_problem(&root, profile), colour_problem(&root, profile, path)];
        page.into_iter().flatten().for_each(&mut add);
    }
    if matches!(profile, Profile::Logo | Profile::Icon) {
        mark_problems(&root).iter().for_each(|problem| add(problem));
    }
    if profile != Profile::Upload {
        let durations = options.durations_ms.as_deref().unwrap_or(&DURATIONS_MS);
        motion::findings(&root, durations).iter().for_each(|problem| add(problem));
    }
    findings.extend(found.into_iter().map(|problem| format!("{}: {problem}", profile.name())));
    Ok(findings)
}

/// What only a mark or an icon may not have: a fixed size, live text, a raster.
fn mark_problems(root: &Element) -> Vec<String> {
    let mut found: Vec<String> = ["width", "height"]
        .into_iter()
        .filter(|attr| fixed_size(root, attr))
        .map(|attr| format!("fixed {attr} {} on the root", head(root.get(attr).unwrap_or_default(), 20)))
        .collect();
    if any_element(root, &|e| e.ns == SVG && e.local == "text") {
        found.push("<text>: convert it to paths".to_owned());
    }
    if any_element(root, &|e| e.ns == SVG && e.local == "image") {
        found.push("<image>: no raster inside a mark".to_owned());
    }
    found
}
