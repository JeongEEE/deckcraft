//! Colour rows share the same conversion and delayed eyedropper route as ribbon menus.

use craft::behavior::Selection;
use craft::color_ui::ui::{ColorPick, ThemeColorMenu};
use craft::theme::Srgba;
use craft::ui::buttons::Button;
use craft::ui::choice::{SwatchSpacing, SwatchTable};
use craft::ui::contract::{Bind, BodyCx, FieldLayout, Gap, LeastWidth, Props as _, Show as _, ShowContainer as _, Trigger};
use craft::ui::controls::disclosure::DisclosureGlyph;
use craft::ui::display::{Divider, Text};
use craft::ui::form::Field;
use craft::ui::layout_components::{Row, Stack};
use craft::ui::menu::MenuItem;
use craft::ui::popover::Popover;
use craft::ui::primitives::IconSpec;
use craft::ui::runtime::access::PopupKind;
use craft::ui::runtime::env::{Env, Label, Word};
use craft::ui::style::TypeRole;
use craft::ui::text::HexField;
use deckcraft_color::{ColorScheme, Rgba, STANDARD_COLORS, SchemeSlot, VARIANT_ROWS, variants_of};
use deckcraft_model::ColorRef;
use egui::Ui;

use crate::SlideApp;
use crate::eyedropper::{self, Target};

craft::ui::words! {
    /// The accessible name of a colour opener beside its property label.
    struct ColorRowWords {
        /// `{label}` identifies the property whose colour will be edited.
        named: template "formatShape.namedColor" = "{label} color";
    }
}

fn color_ref(pick: ColorPick) -> Option<Option<ColorRef>> {
    match pick {
        ColorPick::Scheme { slot, mods, .. } => Some(Some(mods.into_iter().fold(ColorRef::scheme(slot), ColorRef::with))),
        ColorPick::Rgb(color) => Some(Some(ColorRef::rgb(color))),
        ColorPick::None => Some(None),
        _ => None,
    }
}

/// Shows the shared menu body and arms its keyed eyedropper request.
pub(crate) fn color_menu(app: &mut SlideApp, ui: &mut Ui, cx: &mut BodyCx<'_>, key: &str, none: Option<&str>) -> Option<Option<ColorRef>> {
    let scheme = app.color_scheme();
    let output = theme_color_menu(ui, cx, &scheme, none);
    if output.1 {
        eyedropper::arm(app, Target::Menu(key.to_owned()));
    }
    output.0.and_then(color_ref)
}

/// craft's `ThemeColorMenu` body with the swatches named in the current language: the library names them with the
/// English constants of `craft_drawingml`, which no catalogue reaches. Returns the pick and whether the eyedropper was asked.
fn theme_color_menu(ui: &mut Ui, cx: &mut BodyCx<'_>, scheme: &ColorScheme, none: Option<&str>) -> (Option<ColorPick>, bool) {
    let swatch = |c: Rgba| Srgba::from(craft::theme::Rgba([c.r, c.g, c.b, c.a]));
    let slots = [
        (SchemeSlot::Lt1, SchemeSlot::Bg1),
        (SchemeSlot::Dk1, SchemeSlot::Tx1),
        (SchemeSlot::Lt2, SchemeSlot::Bg2),
        (SchemeSlot::Dk2, SchemeSlot::Tx2),
        (SchemeSlot::Accent1, SchemeSlot::Accent1),
        (SchemeSlot::Accent2, SchemeSlot::Accent2),
        (SchemeSlot::Accent3, SchemeSlot::Accent3),
        (SchemeSlot::Accent4, SchemeSlot::Accent4),
        (SchemeSlot::Accent5, SchemeSlot::Accent5),
        (SchemeSlot::Accent6, SchemeSlot::Accent6),
    ];
    let mut theme: Vec<(Label, Srgba)> = Vec::new();
    let mut picks = Vec::new();
    for (slot, style) in slots {
        theme.push((tl!(slot.label()).into(), swatch(scheme.get(slot))));
        picks.push(ColorPick::scheme(style, Vec::new()));
    }
    for row in 0..VARIANT_ROWS {
        for (slot, style) in slots {
            let Some(variant) = variants_of(scheme.get(slot), None, true).into_iter().nth(row) else { continue };
            theme.push((format!("{}, {}", tl!(slot.label()), tl!(&variant.label)).into(), swatch(variant.color)));
            picks.push(ColorPick::scheme(style, variant.mods.unwrap_or_default()));
        }
    }
    let standard: Vec<(Label, Srgba)> = STANDARD_COLORS.iter().map(|(color, name)| (tl!(*name).into(), swatch(*color))).collect();
    let mut shown = Stack::new().id(cx.id.with("theme-color-menu")).gap(Gap::None).least_width(LeastWidth::Popup).show(ui, |ui, _| {
        let tables = Stack::new().gap(Gap::Tight).show(ui, |ui, _| {
            let mut table = |heading: &'static str, name: &'static str, swatches: &[(Label, Srgba)]| {
                let section = Stack::new().gap(Gap::None).show(ui, |ui, _| {
                    Text::new(tl!(heading)).role(TypeRole::BodyStrong).show(ui);
                    let table = SwatchTable::new(tl!(name), swatches)
                        .per_row(slots.len())
                        .selection(Bind::given(Selection::default()))
                        .tips(true)
                        .spacing(SwatchSpacing::Spaced)
                        .show_all(ui);
                    table.selected
                });
                section.inner.flatten()
            };
            let themed = table("Theme Colors", "Color theme colours", &theme).and_then(|at| picks.get(at).cloned());
            let standard = table("Standard Colors", "Color standard colours", &standard).and_then(|at| STANDARD_COLORS.get(at));
            standard.map(|(color, _)| ColorPick::Rgb(*color)).or(themed)
        });
        let mut pick = tables.inner.flatten();
        Divider::horizontal().show(ui);
        if let Some(none) = none
            && MenuItem::new(crate::i18n::t(none).to_owned()).show(ui).ran
        {
            pick = Some(ColorPick::None);
        }
        let more = tl!("More Colors…");
        let hex = Row::new().gap(Gap::Tight).show(ui, |ui, body| {
            Text::new(more).show(ui);
            body.labelled(ui, "hex", more.into(), HexField::hash_label(), HexField::hex(more, Bind::kept()).placeholder("RRGGBB"))
        });
        if let Some(hex) = hex.inner
            && hex.submitted
            && !hex.unparsed
            && let Some(color) = hex.shown.as_ref().and_then(|value| value.same())
        {
            let craft::theme::Rgba([r, g, b, a]) = **color;
            pick = Some(ColorPick::Rgb(Rgba { r, g, b, a }));
        }
        let tip = tl!("Click the slide to take the colour under the pointer");
        (pick, MenuItem::new(tl!("Eyedropper")).tooltip(tip).show(ui).ran)
    });
    // Only the real run reports; a rerun pass carries no pick forward.
    let (pick, eyedropper) = shown.settle(|_, result| std::mem::take(result)).unwrap_or_default();
    if pick.is_some() || eyedropper {
        cx.request_close();
    }
    (pick, eyedropper)
}

/// Takes one answer for this opener after its popover has closed.
pub(crate) fn take_color_answer(app: &mut SlideApp, key: &str) -> Option<Option<ColorRef>> {
    ThemeColorMenu::take_answer(&mut app.host_answers, key).and_then(color_ref)
}

/// Shows a labelled colour opener for a semantic target/property key scoped to the active document.
pub(crate) fn color_row(
    app: &mut SlideApp,
    ui: &mut Ui,
    key: &str,
    label: &str,
    none: Option<&str>,
    on_pick: impl FnOnce(&mut SlideApp, Option<ColorRef>),
) {
    color_row_named(app, ui, key, label, label == "Color", none, on_pick);
}

/// Like [`color_row`], with the opener showing `current` as a chip in place of its word: a colour that is always set
/// (a pattern's foreground and background).
pub(crate) fn color_row_showing(
    app: &mut SlideApp,
    ui: &mut Ui,
    key: &str,
    label: &str,
    current: Srgba,
    on_pick: impl FnOnce(&mut SlideApp, Option<ColorRef>),
) {
    color_opener(app, ui, key, label, Face::Chip(current), on_pick);
}

/// Like [`color_row`], with the opener named by its label alone (`plain`) or as "{label} color".
pub(crate) fn color_row_named(
    app: &mut SlideApp,
    ui: &mut Ui,
    key: &str,
    label: &str,
    plain: bool,
    none: Option<&str>,
    on_pick: impl FnOnce(&mut SlideApp, Option<ColorRef>),
) {
    color_opener(app, ui, key, label, Face::Word { plain, none }, on_pick);
}

/// What a colour opener shows.
#[derive(Clone, Copy)]
enum Face<'a> {
    /// The word "Color", the opener named by its label alone (`plain`) or as "{label} color"; the menu offers `none`.
    Word { plain: bool, none: Option<&'a str> },
    /// The current colour as a chip, the opener named "{label} color".
    Chip(Srgba),
}

fn color_opener(app: &mut SlideApp, ui: &mut Ui, key: &str, label: &str, face: Face<'_>, on_pick: impl FnOnce(&mut SlideApp, Option<ColorRef>)) {
    let Some(uid) = app.session.active().map(|st| st.uid) else { return };
    let key = format!("fmt-color:{uid}:{key}");
    let (plain, none) = match face {
        Face::Word { plain, none } => (plain, none),
        Face::Chip(_) => (false, None),
    };
    let name = if plain {
        Label::from(Word::plain(tl!("Color")))
    } else {
        Label::from(Env::of(ui).words::<ColorRowWords>().named.fill(&[("label", crate::i18n::t(label))]))
    };
    let mut field = Field::new(crate::i18n::t(label).to_owned()).layout(FieldLayout::Beside).id_salt(&key).show(ui, |ui, _| {
        let button = Button::new(name.clone()).keeps_name(true).trailing_icon(DisclosureGlyph::dropdown()).popup(PopupKind::Dialog);
        match face {
            Face::Chip(color) => button.icon(IconSpec::swatch(color)).painted(Label::Empty),
            Face::Word { .. } => button.painted(Word::plain(tl!("Color"))),
        }
        .show(ui)
    });
    field.settle(|_, output| {
        let mut popup = Popover::new(Word::plain("Color"), Bind::kept().reset(false))
            .id_salt(format!("{key}:menu"))
            .overlay(|overlay| overlay.opened_by(&output.response, Trigger::Click))
            .show(ui, |ui, cx| color_menu(app, ui, cx, &key, none));
        let picked = popup.settle(|_, pick| pick.take()).flatten();
        let answer = take_color_answer(app, &key);
        if let Some(pick) = picked.or(answer) {
            on_pick(app, pick);
        }
    });
}
