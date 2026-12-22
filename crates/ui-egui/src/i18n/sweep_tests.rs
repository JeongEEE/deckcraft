//! Slide fork: opens the whole Korean interface (ribbon tabs and their menus, right-click menus,
//! dialogs with their tabs and lists, panes, the File pages, the slide show) and fails on English
//! left in the accessibility tree or in drawn text. The source audit can't see the words the
//! craft-ui framework brings itself (the question asked on quitting); this can.
//!
//! I18N_SWEEP_LIST=1 with --nocapture lists every finding with the screens it is on.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::collections::{BTreeMap, BTreeSet};

use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::NodeT as _;
use serde_json::{Value, json};

use crate::SlideApp;

type Window = Harness<'static, SlideApp>;

/// English found, with the screens it was found on.
#[derive(Default)]
struct Found(BTreeMap<String, BTreeSet<String>>);

/// Whether s has an English word: two or more ASCII letters in a row.
fn has_english(s: &str) -> bool {
    s.split(|c: char| !c.is_ascii_alphabetic()).any(|w| w.len() > 1)
}

/// Words that stay as they are in Korean: names of apps, companies, fonts, formats, keys and units.
const KEPT: &str = "Slide DeckCraft PowerPoint Microsoft GitHub Anthropic Claude Rust Hunspell PR PDF PNG JPEG GIF RTF ISO HD SmartArt AM PM
    hex in mm cm pt px ppi RRGGBB https st ac Cmd Option Shift Ctrl Alt Esc
    Inter Carlito Lato Merriweather Montserrat Poppins Roboto TrueType OpenType TT Aa AaBbCcDd Abc
    adn occured occurence occurred occurrence receive received recieve recieved separate seperate teh their thier";

/// Longer names with everyday words in them, which would hide an untranslated button if each word were kept.
const PHRASES: [&str; 23] = [
    "DeckCraft Presentation",
    "and the DeckCraft contributors",
    "ArtCraft Team",
    "MIT OR Apache-2.0",
    "Claude Fable",
    "Claude Opus",
    "Northern Lights",
    "en-US",
    "I. II. III.",
    "i. ii. iii.",
    "Open Sans",
    "Nunito Sans",
    "Playfair Display",
    "Caps Lock",
    "insert.photoAlbum",
    "그림.svg",
    "Letter (8.5",
    // What the document itself holds: object names, and the sample chart's series.
    "Rectangle 3",
    "Title 1",
    "Subtitle 2",
    "Audio 3",
    "Series ",
    "Recta…",
];

/// A whole text that is a key beside its command, the autocorrect table's own words, or the default author.
const ALONE: [&str; 5] = ["Delete", "Enter", "and", "the", "Presenter"];

/// Whether the English in `s` belongs there: what is left without the names above is a colour, a file name
/// or path, a contributor, a language under its own name, or egui's own debug warning.
fn allowed(s: &str) -> bool {
    // The date formats show today in English: "Tuesday, December 22, 2026", "22-Dec-26".
    let today = chrono::Local::now().format("%A %B %b").to_string();
    let kept = |w: &str| KEPT.split_whitespace().chain(today.split_whitespace()).any(|kept| kept == w);
    let language = |s: &str| {
        s == "English"
            || crate::canvas::squiggles::LANGS.iter().any(|(name, _)| s.strip_prefix(name).is_some_and(|rest| rest.is_empty() || !has_english(rest)))
    };
    if ALONE.contains(&s) || s.starts_with(['#', '@']) || s.starts_with("egui PERF WARNING") || language(s) {
        return true;
    }
    PHRASES
        .iter()
        .fold(s.to_owned(), |s, phrase| s.replace(phrase, " "))
        .split_whitespace()
        .filter(|part| !part.contains('/') && !part.trim_start_matches(['(', '*']).starts_with('.'))
        .all(|part| part.split(|c: char| !c.is_ascii_alphabetic()).filter(|w| w.len() > 1).all(&kept))
}

fn drawn(shape: &egui::Shape, out: &mut BTreeSet<String>) {
    match shape {
        egui::Shape::Vec(shapes) => shapes.iter().for_each(|s| drawn(s, out)),
        egui::Shape::Text(text) => {
            out.insert(text.galley.text().to_owned());
        }
        _ => {}
    }
}

/// Every text on screen, for people and for screen readers.
fn texts(h: &Window) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for node in h.root().children_recursive() {
        let node = node.accesskit_node();
        out.extend([node.label(), node.value(), node.description(), node.placeholder().map(str::to_owned)].into_iter().flatten());
    }
    h.output().shapes.iter().for_each(|s| drawn(&s.shape, &mut out));
    out
}

fn note(h: &Window, screen: &str, found: &mut Found) {
    for text in texts(h).into_iter().filter(|s| has_english(s)) {
        found.0.entry(text).or_default().insert(screen.to_owned());
    }
}

fn ids(h: &Window, pick: impl Fn(Role, bool) -> bool) -> Vec<(String, String)> {
    h.root()
        .children_recursive()
        .filter(|n| {
            let n = n.accesskit_node();
            !n.is_disabled() && pick(n.role(), n.has_popup().is_some())
        })
        .map(|n| (format!("{:?}", n.accesskit_node().id()), n.accesskit_node().label().unwrap_or_default()))
        .collect()
}

fn click(h: &mut Window, id: &str) -> bool {
    let clicked = {
        let node = h.root().children_recursive().find(|n| format!("{:?}", n.accesskit_node().id()) == id);
        node.map(|n| n.click()).is_some()
    };
    h.run_steps(4);
    clicked
}

fn escape(h: &mut Window) {
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
}

/// The controls that open a menu or a list; a split button's arrow says so by its name only.
fn openers(h: &Window) -> Vec<(String, String)> {
    let arrow = crate::i18n::fmt(crate::i18n::t("{name} options"), &[("name", "")]);
    let all = ids(h, |role, popup| popup || matches!(role, Role::ComboBox | Role::Button)).into_iter();
    let opens: BTreeSet<String> = ids(h, |role, popup| popup || role == Role::ComboBox).into_iter().map(|(id, _)| id).collect();
    all.filter(|(id, name)| opens.contains(id) || name.ends_with(&arrow)).collect()
}

/// Opens every menu and list among the controls that aren't in before, and their submenus.
fn popups(h: &mut Window, screen: &str, before: &BTreeSet<String>, found: &mut Found) {
    for (id, name) in openers(h).into_iter().filter(|(id, _)| !before.contains(id)) {
        let closed: BTreeSet<String> = ids(h, |_, _| true).into_iter().map(|(id, _)| id).collect();
        if !click(h, &id) {
            continue;
        }
        let at = format!("{screen} > {name}");
        note(h, &at, found);
        let inner: Vec<_> = ids(h, |_, popup| popup).into_iter().filter(|(id, _)| !closed.contains(id)).collect();
        for (sub, name) in inner {
            if click(h, &sub) {
                note(h, &format!("{at} > {name}"), found);
            }
        }
        let mut tries = 0;
        while tries < 3 && ids(h, |_, _| true).iter().any(|(id, _)| !closed.contains(id)) {
            escape(h);
            tries += 1;
        }
    }
}

fn open(session: deckcraft_engine::Session) -> Window {
    let mut h = crate::test_harness::harness(session, crate::Services::default());
    h.ctx.set_missing_glyph_policy(egui::MissingGlyphPolicy::Tofu);
    h.state_mut().ui.language = "ko".into();
    h.run_steps(4);
    h
}

fn picture() -> String {
    let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="80" height="60"><rect width="80" height="60" fill="red"/></svg>"#;
    deckcraft_engine::cmd::base64_encode(svg.as_bytes())
}

/// A short silent recording.
fn wav() -> Vec<u8> {
    let data = [0_u8; 1600];
    let mut out = b"RIFF".to_vec();
    out.extend((36 + data.len() as u32).to_le_bytes());
    out.extend(b"WAVEfmt \x10\0\0\0\x01\0\x01\0\x40\x1f\0\0\x80\x3e\0\0\x02\0\x10\0data");
    out.extend((data.len() as u32).to_le_bytes());
    out.extend(data);
    out
}

/// One presentation per kind of selected object; its own words are Korean, so what is English is the app's.
fn selections() -> Vec<(&'static str, Vec<(&'static str, Value)>)> {
    let rect = json!([300, 200, 400, 240]);
    vec![
        ("slide", vec![]),
        ("shape", vec![("shape.insert", json!({"preset": "rect", "rect": rect}))]),
        (
            "two shapes",
            vec![
                ("shape.insert", json!({"preset": "rect", "rect": rect})),
                ("shape.insert", json!({"preset": "rect", "rect": rect})),
                ("edit.selectAll", json!({})),
            ],
        ),
        ("picture", vec![("insert.picture", json!({"data": picture(), "name": "그림.svg", "rect": rect}))]),
        ("table", vec![("insert.table", json!({"rows": 2, "cols": 2, "rect": rect}))]),
        ("chart", vec![("insert.chart", json!({"type": "column", "title": "제목", "rect": rect}))]),
        ("smartart", vec![("insert.smartArt", json!({"items": ["하나", "둘"]}))]),
        ("audio", vec![("insert.audio", json!({"name": "소리.wav", "data": deckcraft_engine::cmd::base64_encode(&wav())}))]),
        ("slide master", vec![("view.slideMaster", json!({}))]),
        ("notes master", vec![("view.notesMaster", json!({}))]),
        ("handout master", vec![("view.handoutMaster", json!({}))]),
    ]
}

fn window(steps: &[(&str, Value)]) -> Window {
    let mut session = deckcraft_engine::Session::with_new();
    for (id, params) in steps {
        if let Err(e) = session.execute(id, params) {
            panic!("{id}: {e}");
        }
    }
    open(session)
}

fn right_click(h: &mut Window, pos: egui::Pos2) {
    h.hover_at(pos);
    h.run_steps(2);
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton { pos, button: egui::PointerButton::Secondary, pressed, modifiers: egui::Modifiers::NONE });
        h.run_steps(2);
    }
    h.run_steps(2);
}

fn ribbon(found: &mut Found) {
    for (name, steps) in selections() {
        let mut h = window(&steps);
        note(&h, name, found);
        // The ribbon's own tabs are walked once; other selections only add their contextual tabs.
        let tabs: Vec<_> =
            ids(&h, |role, _| role == Role::Tab).into_iter().skip(if name == "slide" { 0 } else { crate::ribbon::TABS.len() }).collect();
        for (id, tab) in tabs {
            click(&mut h, &id);
            let at = format!("{name} > {tab}");
            note(&h, &at, found);
            popups(&mut h, &at, &BTreeSet::new(), found);
        }
    }
}

fn context_menus(found: &mut Found) {
    for (name, steps) in selections() {
        let mut h = window(&steps);
        let before: BTreeSet<String> = ids(&h, |_, _| true).into_iter().map(|(id, _)| id).collect();
        let at = h.state().canvas_view.to_screen(craft::behavior::kurbo::Point::new(480.0, 300.0));
        right_click(&mut h, at);
        let screen = format!("right-click {name}");
        assert!(ids(&h, |role, _| role == Role::MenuItem).iter().any(|(id, _)| !before.contains(id)), "{screen} opened no menu");
        note(&h, &screen, found);
        popups(&mut h, &screen, &before, found);
    }
    let mut h = window(&[
        ("shape.insert", json!({"preset": "rect", "rect": [300, 200, 400, 240]})),
        ("animation.add", json!({"effect": "fade"})),
        ("section.add", json!({"name": "구역"})),
    ]);
    for part in ["thumbs", "thumbs-section"] {
        h.state_mut().pane_menu = Some((part.into(), 0));
        h.run_steps(5);
        let screen = format!("menu {part}");
        note(&h, &screen, found);
        popups(&mut h, &screen, &BTreeSet::new(), found);
        escape(&mut h);
    }
    // These two lists open their menus from the pointer alone.
    for (part, row) in [("animation", "Rectangle 3"), ("sorter-section", "구역")] {
        if part == "animation" {
            h.state_mut().ui.pane = Some("animation".into());
        } else {
            h.state_mut().ui.pane = None;
            h.state_mut().ui.view = crate::ViewMode::Sorter;
        }
        h.run_steps(5);
        let rows: Vec<egui::Pos2> = h
            .root()
            .children_recursive()
            .filter(|n| n.accesskit_node().label().is_some_and(|label| label.contains(row)))
            .map(|n| n.rect().center())
            .collect();
        let items = |h: &Window| ids(h, |role, _| role == Role::MenuItem).len();
        let closed = items(&h);
        let opened = rows.into_iter().any(|at| {
            right_click(&mut h, at);
            let opened = items(&h) > closed;
            if !opened {
                escape(&mut h);
            }
            opened
        });
        assert!(opened, "{part} opened no menu");
        note(&h, &format!("menu {part}"), found);
        escape(&mut h);
    }
    for (x, y) in [(700.0, 15.0), (700.0, 60.0), (300.0, 110.0), (200.0, 890.0), (900.0, 890.0)] {
        right_click(&mut h, egui::pos2(x, y));
        note(&h, &format!("right-click {x},{y}"), found);
        escape(&mut h);
    }
}

fn dialogs(found: &mut Found) {
    let typed =
        ["paragraph", "tabs", "hyperlink", "customShow", "spelling", "accessibility", "find", "about", "preferences", "autocorrect", "quit", "close"];
    let all = crate::dialogs::FORMS.iter().map(|(id, _)| *id).chain(typed);
    for id in all {
        let object = match id {
            "chartData" => "chart",
            "altText" => "picture",
            _ => "shape",
        };
        let steps = selections().into_iter().find(|(name, _)| *name == object).unwrap().1;
        let mut h = window(&steps);
        let before: BTreeSet<String> = ids(&h, |_, _| true).into_iter().map(|(id, _)| id).collect();
        h.state_mut().open_dialog(id, json!({}));
        h.run_steps(5);
        let screen = format!("dialog {id}");
        let fresh = ids(&h, |_, _| true).into_iter().any(|(id, _)| !before.contains(&id));
        if !fresh {
            panic!("{screen} did not open: {:?}", h.state().status);
        }
        note(&h, &screen, found);
        popups(&mut h, &screen, &before, found);
        let pages: Vec<_> =
            ids(&h, |role, _| matches!(role, Role::Tab | Role::ListItem | Role::TreeItem | Role::ListBoxOption | Role::DisclosureTriangle))
                .into_iter()
                .filter(|(id, _)| !before.contains(id))
                .take(24)
                .collect();
        for (page, name) in pages {
            if click(&mut h, &page) {
                let at = format!("{screen} > {name}");
                note(&h, &at, found);
                popups(&mut h, &at, &before, found);
            }
        }
    }
}

fn panes_and_pages(found: &mut Found) {
    let shape = ("shape.insert", json!({"preset": "rect", "rect": [300, 200, 400, 240]}));
    for pane in ["format", "background", "animation", "selection", "comments", "designer", "smartart", "thesaurus", "revisions"] {
        let mut h = window(&[shape.clone(), ("animation.add", json!({"effect": "fade"}))]);
        let before: BTreeSet<String> = ids(&h, |_, _| true).into_iter().map(|(id, _)| id).collect();
        h.state_mut().ui.pane = Some(pane.into());
        h.run_steps(5);
        let screen = format!("pane {pane}");
        note(&h, &screen, found);
        popups(&mut h, &screen, &before, found);
        for (id, name) in ids(&h, |role, _| matches!(role, Role::Tab | Role::DisclosureTriangle)).into_iter().filter(|(id, _)| !before.contains(id)) {
            if click(&mut h, &id) {
                let at = format!("{screen} > {name}");
                note(&h, &at, found);
                popups(&mut h, &at, &before, found);
            }
        }
    }
    for page in ["home", "new", "open", "info", "saveAs", "print", "export", "about"] {
        let mut h = window(std::slice::from_ref(&shape));
        h.state_mut().open_backstage(crate::backstage::Page::parse(page).unwrap());
        h.run_steps(5);
        let screen = format!("file {page}");
        note(&h, &screen, found);
        popups(&mut h, &screen, &BTreeSet::new(), found);
    }
    for view in [crate::ViewMode::Outline, crate::ViewMode::Sorter, crate::ViewMode::NotesPage, crate::ViewMode::Reading] {
        let mut h = window(std::slice::from_ref(&shape));
        h.state_mut().ui.view = view;
        h.run_steps(5);
        note(&h, "views", found);
    }
    let mut h = window(std::slice::from_ref(&shape));
    h.state_mut().palette_open = true;
    h.run_steps(5);
    note(&h, "palette", found);
    for presenter in [crate::show::PresenterStart::Setting, crate::show::PresenterStart::Forced] {
        let mut h = window(&[]);
        h.state_mut().start_show_with(0, false, presenter);
        h.run_steps(5);
        note(&h, "show", found);
        right_click(&mut h, egui::pos2(600.0, 400.0));
        note(&h, "show menu", found);
        popups(&mut h, "show menu", &BTreeSet::new(), found);
    }
}

/// What the app and the engine say after an action, composed at run time: the status bar, notices and
/// dialogs show these through t_dynamic, which needs a template row for each.
#[test]
fn messages_are_shown_in_korean() {
    crate::i18n::set_current(crate::i18n::Lang::from_code("ko").expect("Korean"));
    let left: Vec<&str> = [
        "Couldn't save 발표.pptx: Permission denied",
        "Couldn't save 발표.pptx: the picker did not return a save result",
        "Couldn't open 발표.key: not a presentation DeckCraft can read",
        "발표 is already open",
        "Slide can't find “단어”.",
        "Match 1 of 3 on slide 2.",
        "Replaced 3 occurrence(s).",
        "There are no slides to export",
        "소리.txt is not a supported audio file (text/plain)",
        "영상.wmv was inserted, but it can't be played (Windows Media Video (WMV) isn't supported yet)",
        "“가” isn't a valid slide range: use numbers and ranges such as 1-3, 5",
        "the presentation has 3 slides; “9” is outside them",
        "“Arial” isn't used explicitly.",
        "나눔고딕 isn't installed on this computer. Text that uses it is shown in a similar font.",
        "가 and 나 aren't installed on this computer. Text that uses them is shown in a similar font.",
        "Saved /tmp/발표.pptx",
        "the presentation is password-protected",
    ]
    .into_iter()
    .filter(|message| crate::i18n::t_dynamic(message) == *message)
    .collect();
    assert!(left.is_empty(), "no Korean template for {left:#?}");
}

#[test]
fn the_korean_interface_shows_no_english() {
    let mut found = Found::default();
    ribbon(&mut found);
    context_menus(&mut found);
    dialogs(&mut found);
    panes_and_pages(&mut found);
    found.0.retain(|text, _| !allowed(text));
    if std::env::var_os("I18N_SWEEP_LIST").is_some() {
        for (text, screens) in &found.0 {
            eprintln!("FOUND\t{text:?}\t{}\t{:?}", screens.len(), screens.iter().take(3).collect::<Vec<_>>());
        }
    }
    let left: Vec<_> = found.0.iter().map(|(text, screens)| (text, screens.iter().next())).collect();
    assert!(left.is_empty(), "English in the Korean interface (a row in i18n/ko/deckcraft.tsv, or t() where it is drawn): {left:#?}");
}
