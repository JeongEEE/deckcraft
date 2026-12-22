//! Interface languages (#15). Strings in the code stay English and are the lookup keys; the
//! craft-i18n catalogs map them to display text when the UI is drawn. Command ids, labels the
//! engine returns, presentation text, file names, the control channel, the CLI and MCP never see
//! translated text, so scripts and agents are unaffected. A string without a translation shows in
//! English, so coverage can grow one entry at a time, and a missing translation never fails a
//! build, a test or a release.
//!
//! The catalogs live in [storytold/craft-i18n](https://github.com/storytold/craft-i18n)
//! (`locales/<locale>/common.tsv` and `deckcraft.tsv`), not in this repository. `build.rs` embeds
//! them from `CRAFT_I18N_DIR` (CI and releases check out the SHA in `craft-i18n.rev`); without it
//! the build is English only. Lookup, fallback (`de-at` → `de` → English, app rows over shared
//! ones), plurals, language names and locale matching are the `craft-i18n` crate's (craft-libs).
//!
//! The `language` setting is `auto` by default: the UI follows the operating system's language
//! (Windows display language, macOS preferred languages, `LANG`/`LC_*` elsewhere, the browser on
//! the web) when there is a catalog for it, and English otherwise. Preferences › Interface language and the
//! `app.language` command pick one by hand.
//!
//! # Adding or changing a translation
//! In craft-i18n: add rows to `locales/<locale>/deckcraft.tsv` (its `docs/integration.md`); they
//! show here once `craft-i18n.rev` moves to a commit that has them. A feature PR here adds the
//! English only.
//!
//! # Adding a language
//! 1. craft-i18n gets `locales/<code>/deckcraft.tsv` (its `common.tsv` already names the language).
//! 2. Add its code to [`LANGUAGES`].
//!
//! The Preferences dropdown, `app.language` and the system-language match pick it up from there.
//! Until then a catalog craft-i18n already has is embedded but not offered: the interface
//! doesn't show that language, and moving `craft-i18n.rev` past it changes nothing here.
//!
//! # Looking strings up
//! - [`tl!`](crate::tl) / [`t`]: a string in the current language. [`tr`]: in a given one.
//! - [`tc`]: worded for a context, for an English word with two meanings.
//! - [`location`]: a ribbon location such as `Home › Font`, segment by segment.
//! - [`fmt`]: fill `{name}` placeholders after a lookup; translators may reorder them.

use std::cell::Cell;
use std::sync::{Arc, LazyLock, OnceLock};

use craft_i18n::I18n;

pub use craft_i18n::{fmt, fmt_plain};

include!(concat!(env!("OUT_DIR"), "/craft_i18n.rs"));

/// The embedded catalogs, offering exactly the languages in [`LANGUAGES`]. Built on first use;
/// a locale is parsed on its first lookup.
static I18N: LazyLock<Arc<I18n>> = LazyLock::new(|| {
    let (i18n, problems) = I18n::new(CRAFT_I18N, &LANGUAGES);
    problems.iter().for_each(|p| log::warn!("interface catalogs: {p}"));
    Arc::new(i18n)
});

/// The embedded catalogs for the app's `Host` (`HostBuilder::i18n`): craft-ui shows its own words and the app's
/// `Word` labels through them, in the language [`host_lang`] gives the host.
pub fn host_i18n() -> Arc<I18n> {
    Arc::clone(&I18N)
}

/// `lang` as the host's catalogs know it (`Host::with_lang`); English for a test fixture's language.
pub fn host_lang(lang: Lang) -> craft_i18n::Lang {
    I18N.from_code(lang.code()).unwrap_or(craft_i18n::Lang::EN)
}

/// The `language` setting that follows the system.
pub const AUTO: &str = "auto";

/// The languages DeckCraft offers, as lowercase BCP 47 codes (also the `language` setting's value
/// and the craft-i18n locale), when their catalogs are embedded. English first: it is the source
/// language and the fallback. German (`de`) is neutral across Germany, Austria and Switzerland:
/// `de-DE`, `de-AT`, `de_CH.UTF-8` … resolve to it.
/// Slide adds Korean (`ko`), embedded from this repository by build.rs.
pub static LANGUAGES: [&str; 3] = ["en", "ko", "de"];

/// A language the UI can be shown in: English, or an offered language whose catalogs are embedded.
#[derive(Clone, Copy)]
pub struct Lang {
    lang: craft_i18n::Lang,
    /// The catalogs it is looked up in: the embedded ones ([`I18N`]), or a test fixture's.
    catalogs: Option<&'static I18n>,
}

impl std::fmt::Debug for Lang {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Lang({})", self.code())
    }
}

impl PartialEq for Lang {
    fn eq(&self, other: &Self) -> bool {
        self.code() == other.code()
    }
}

impl Eq for Lang {}

impl Lang {
    pub const EN: Lang = Lang { lang: craft_i18n::Lang::EN, catalogs: None };

    fn i18n(self) -> &'static I18n {
        self.catalogs.unwrap_or_else(|| LazyLock::force(&I18N).as_ref())
    }

    pub fn code(self) -> &'static str {
        self.i18n().code(self.lang)
    }

    /// The language's name in itself (its `@id language.name` row), shown in the Preferences list.
    pub fn name(self) -> &'static str {
        self.i18n().name(self.lang)
    }

    /// A language by its exact code (any case): one of [`LANGUAGES`] whose catalogs are embedded.
    pub fn from_code(code: &str) -> Option<Lang> {
        let code = LANGUAGES.iter().find(|l| l.eq_ignore_ascii_case(code.trim()))?;
        #[cfg(test)]
        if let Some(l) = FIXTURE.get().filter(|l| l.code() == *code) {
            return Some(l);
        }
        I18N.from_code(code).map(|lang| Lang { lang, catalogs: None })
    }

    /// Resolve the `language` setting: a language code, or [`AUTO`] (and anything unknown, e.g. a
    /// code from a newer version) to follow the system.
    pub fn from_pref(pref: &str) -> Lang {
        Lang::from_code(pref).unwrap_or_else(system_lang)
    }

    /// Every language the interface can be shown in: [`LANGUAGES`] in order, those with embedded
    /// catalogs (English only in a build without craft-i18n).
    pub fn all() -> impl Iterator<Item = Lang> {
        LANGUAGES.iter().filter_map(|l| Lang::from_code(l))
    }
}

/// The canonical `language` setting for user input: [`AUTO`] or an offered code (any case).
/// `None` for anything else, so callers keep the current setting.
pub fn normalize_pref(pref: &str) -> Option<&'static str> {
    if pref.trim().eq_ignore_ascii_case(AUTO) {
        return Some(AUTO);
    }
    Lang::from_code(pref).map(Lang::code)
}

/// The offered language for a locale tag such as `de_DE.UTF-8` or `de-AT`; `None` when there is
/// no catalog for it. `C`/`POSIX` mean English.
pub fn lang_from_tag(tag: &str) -> Option<Lang> {
    I18N.match_tag(tag).and_then(|lang| Lang::from_code(I18N.code(lang)))
}

/// The first of the system's preferred languages DeckCraft has, in the user's order: someone
/// who prefers French, then German, gets German rather than English.
pub fn first_supported<'a>(tags: impl IntoIterator<Item = &'a str>) -> Option<Lang> {
    tags.into_iter().find_map(lang_from_tag)
}

/// The system language (looked up once). English when it can't be determined or isn't offered.
pub fn system_lang() -> Lang {
    // Tests drive the UI by its English labels whatever the machine's language is.
    if cfg!(test) {
        return Lang::EN;
    }
    static SYSTEM: OnceLock<Lang> = OnceLock::new();
    *SYSTEM.get_or_init(detect_system_lang)
}

fn detect_system_lang() -> Lang {
    // An explicit override, then the platform's preferred UI languages.
    if let Some(l) = std::env::var("DECKCRAFT_LANGUAGE").ok().and_then(|v| lang_from_tag(&v)) {
        return l;
    }
    let tags: Vec<String> = sys_locale::get_locales().take(16).collect();
    first_supported(tags.iter().map(String::as_str)).unwrap_or(Lang::EN)
}

thread_local! {
    // Per thread: parallel test harnesses must not change each other's language.
    static CURRENT: Cell<Lang> = const { Cell::new(Lang::EN) };
}

/// Set the language the UI is drawn in (the app does this every frame from its setting).
pub fn set_current(lang: Lang) {
    CURRENT.set(lang);
}

/// The language the UI is drawn in.
pub fn current() -> Lang {
    CURRENT.get()
}

/// Does `lang` have a translation for this string? (English never does: it is the source.)
pub fn has(lang: Lang, s: &str) -> bool {
    lang.i18n().get(lang.lang, "", s).is_some()
}

/// `s` in the current language ([`tr`] with [`current`]).
pub fn t(s: &str) -> &str {
    tr(current(), s)
}

/// `s` in `lang`; strings without a translation come back unchanged.
pub fn tr(lang: Lang, s: &str) -> &str {
    lang.i18n().t(lang.lang, s)
}

/// `s` in the current language as worded for `context`, falling back to the plain translation and
/// then to English.
pub fn tc<'a>(context: &str, s: &'a str) -> &'a str {
    let lang = current();
    lang.i18n().tc(lang.lang, context, s)
}

/// `one` or `other` (English forms with `{n}`) for `n` in the current language's plural form.
pub fn tn(n: u64, one: &str, other: &str) -> String {
    let lang = current();
    lang.i18n().trn(lang.lang, n, one, other)
}

/// A ribbon caption whose line break was saved as a space (a Quick Access Toolbar label such as
/// `New Slide`, from `New\nSlide`) in the current language, on one line.
pub fn t_flat(s: &str) -> String {
    let lang = current();
    if has(lang, s) {
        return t(s).replace('\n', " ");
    }
    // Try the break at each space: captions have one at most.
    let found = s.match_indices(' ').map(|(i, _)| format!("{}\n{}", &s[..i], &s[i + 1..])).find(|k| has(lang, k));
    found.map_or_else(|| s.to_string(), |k| t(&k).replace('\n', " "))
}

/// Whether `code` is shaped like a language code (`fr`, `pt-br`, `zh_Hans`), offered or not.
/// A saved setting of that shape is kept when this build doesn't offer it, so switching between
/// a release and a build without catalogs doesn't lose the choice.
pub fn well_formed_code(code: &str) -> bool {
    let mut parts = code.split(['-', '_']);
    let primary = parts.next().unwrap_or("");
    (2..=3).contains(&primary.len())
        && primary.bytes().all(|b| b.is_ascii_alphabetic())
        && parts.all(|p| (1..=8).contains(&p.len()) && p.bytes().all(|b| b.is_ascii_alphanumeric()))
}

/// A ribbon location (`Home › Font`) in the current language, segment by segment.
pub fn location(loc: &str) -> String {
    loc.split(" › ").map(t).collect::<Vec<_>>().join(" › ")
}

/// A test language whose DeckCraft catalog is `source` (catalog format), so tests of lookup code
/// don't depend on the embedded catalogs' wording.
#[cfg(test)]
pub(crate) fn fixture_lang(code: &'static str, source: &'static str) -> Lang {
    let embedded: &'static craft_i18n::Embedded = Box::leak(Box::new([(code, "", source)]));
    let (i18n, _) = I18n::new(embedded, &[code]);
    let i18n: &'static I18n = Box::leak(Box::new(i18n));
    let lang = i18n.from_code(code).unwrap_or(craft_i18n::Lang::EN);
    Lang { lang, catalogs: Some(i18n) }
}

#[cfg(test)]
thread_local! {
    // A fixture language standing in for the embedded catalogs of its code (see `use_fixture`).
    static FIXTURE: Cell<Option<Lang>> = const { Cell::new(None) };
}

/// Make `code` (one of [`LANGUAGES`]) resolve to a fixture with `source` as its catalog on this
/// thread, so app tests can switch the interface whether or not craft-i18n was embedded.
#[cfg(test)]
pub(crate) fn use_fixture(code: &'static str, source: &'static str) -> Lang {
    let lang = fixture_lang(code, source);
    FIXTURE.set(Some(lang));
    lang
}

// ---- Slide (personal fork): Korean on top of upstream's interface languages ----
//
// Upstream's catalogs come from craft-i18n (CRAFT_I18N_DIR); Slide's Korean catalogs
// (`i18n/ko/{common,deckcraft}.tsv`) are embedded by build.rs whatever that holds, so a release
// built without craft-i18n is still Korean. Status sentences stay English in `app.status` and
// are shown through [`t_dynamic`].

/// The language for a `language` setting ([`Lang::from_pref`]), kept for the fork's callers.
pub fn resolve(pref: &str) -> Lang {
    Lang::from_pref(pref)
}

/// Whether the UI is drawn in Korean.
pub fn is_korean() -> bool {
    current().code() == "ko"
}

/// A message made at run time (an engine error, a status sentence with a file name or a count in
/// it) in the current language. Its plain row if it has one; otherwise the catalogs' rows with
/// `{name}` placeholders are templates: the one whose fixed text matches `s` piece by piece (the
/// longest fixed text when several do) is translated and its values put back in. A value in a
/// wording placeholder ([`WORDING`]) is a message itself (a disabled command's reason in
/// "command `{0}` is not available right now: {1}") and is translated too, its plain row or its
/// template one level deep; every other value (a command id, a file or font name) stays as
/// written. Without a matching template the message stays English, whole.
pub fn t_dynamic(s: &str) -> std::borrow::Cow<'_, str> {
    dynamic(s, true)
}

/// [`t_dynamic`]; with `nested`, a wording value is itself a message and gets one more
/// [`t_dynamic`] ("no slide 3" as a disabled command's reason), whose own values only a plain row.
/// One level only: a message is never looked up inside itself again.
fn dynamic(s: &str, nested: bool) -> std::borrow::Cow<'_, str> {
    use std::borrow::Cow;
    if current() == Lang::EN {
        return Cow::Borrowed(s);
    }
    let plain = t(s);
    if plain != s {
        return Cow::Borrowed(plain);
    }
    let lang = current();
    let found: Vec<(&Template, Vec<(&str, &str)>)> =
        TEMPLATES.iter().filter(|tpl| has(lang, &tpl.source)).filter_map(|tpl| tpl.capture(s).map(|values| (tpl, values))).collect();
    // A sentence around a message ("Couldn't open {name}: {e}") is the sentence, not part of a
    // template that starts with a value: its message "{name}: not a presentation DeckCraft can
    // read" would take "Couldn't open …" as its name. Otherwise the longest fixed text.
    let wrapped = found.iter().any(|(tpl, _)| tpl.wraps_a_message());
    let best = found.into_iter().filter(|(tpl, _)| !wrapped || tpl.starts_fixed()).max_by_key(|(tpl, _)| tpl.fixed_len);
    let Some((tpl, values)) = best else { return Cow::Borrowed(s) };
    let shown: Vec<(&str, Cow<str>)> = values
        .iter()
        .map(|&(name, value)| {
            let value = match (WORDING.contains(&name), nested) {
                (true, true) => dynamic(value, false),
                (true, false) => Cow::Borrowed(t(value)),
                (false, _) => Cow::Borrowed(value),
            };
            (name, value)
        })
        .collect();
    let args: Vec<(&str, &str)> = shown.iter().map(|(name, value)| (*name, value.as_ref())).collect();
    Cow::Owned(fmt_plain(t(&tpl.source), &args))
}

/// A presentation's name on screen: [`deckcraft_engine::DocState::title`], except that an
/// unsaved one's default name "Presentation{n}" (the engine's, also the Save dialog's file name and
/// what the control channel reports) shows in the current language.
pub fn doc_title(d: &deckcraft_engine::DocState) -> String {
    let title = d.title();
    match title.strip_prefix("Presentation") {
        Some(n) if d.path.is_none() && !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()) => fmt_plain(t("Presentation{n}"), &[("n", n)]),
        _ => title,
    }
}

/// The placeholders whose value is itself the app's or the engine's English wording, so
/// [`t_dynamic`] translates it when it has a row: `{1}` a disabled command's reason or an internal
/// error's message, `{msg}` a parameter error's message, `{e}`/`{err}` an error's sentence
/// ("{name} was not applied: {e}"), `{reason}` an update failure, `{label}` a field's name
/// ("{label} must be a number"), `{colour}` a theme colour slot, `{page}` a File page, `{action}`
/// a command's name. The rest (`{name}`, `{a}`…`{c}` font names, `{path}`, `{0}` ids, counts)
/// are the user's or the document's and stay as written: a font named "Symbol" is not 기호.
const WORDING: [&str; 9] = ["1", "msg", "e", "err", "reason", "label", "colour", "page", "action"];

/// The placeholders whose value is an id (a command id, a slide number): no spaces, no backticks,
/// so never the fixed text after them.
const IDS: [&str; 2] = ["cmd", "0"];

/// The placeholders whose value is one word: a command id `{cmd}`, an object id or slide number
/// `{id}` or a count `{n}`. A short template with one ("no slide {id}", "{n} bytes") then doesn't
/// swallow a sentence it isn't ("no slide to mark" stays English instead of reading
/// "슬라이드가 없습니다: to mark"). Not `{0}`: the engine's `{0}` is a command id in some sentences
/// and a whole reason in others ("not a PPTX file: {0}").
const ONE_WORD: [&str; 3] = ["cmd", "id", "n"];

/// A catalog row with `{name}` placeholders, split into its fixed text and placeholder names.
struct Template {
    source: String,
    /// The fixed text before the first placeholder, then after each one.
    fixed: Vec<String>,
    names: Vec<String>,
    fixed_len: usize,
}

impl Template {
    /// `source` as a template, when it has a placeholder, some fixed text, and fixed text between
    /// every two placeholders (`{a}{b}` can't be told apart).
    fn parse(source: &str) -> Option<Template> {
        let (mut fixed, mut names) = (Vec::new(), Vec::new());
        let mut rest = source;
        while let Some((before, after)) = rest.split_once('{') {
            let (name, after) = after.split_once('}')?;
            fixed.push(before.to_string());
            names.push(name.to_string());
            rest = after;
        }
        fixed.push(rest.to_string());
        let fixed_len = fixed.iter().map(String::len).sum();
        let inner_empty = fixed.get(1..fixed.len().saturating_sub(1)).is_some_and(|m| m.iter().any(String::is_empty));
        (!names.is_empty() && fixed_len > 0 && !inner_empty).then(|| Template { source: source.to_string(), fixed, names, fixed_len })
    }

    /// Whether it starts with fixed text, not a value.
    fn starts_fixed(&self) -> bool {
        self.fixed.first().is_some_and(|f| !f.is_empty())
    }

    /// Whether it starts with fixed text and ends with a message placeholder ([`WORDING`]), as
    /// "Couldn't open {name}: {e}" does: a sentence that another message sits inside.
    fn wraps_a_message(&self) -> bool {
        self.starts_fixed() && self.fixed.last().is_some_and(String::is_empty) && self.names.last().is_some_and(|n| WORDING.contains(&n.as_str()))
    }

    /// The values `s` has for the placeholders, when its fixed text matches in order and every
    /// value is non-empty (and the same each time a name repeats).
    fn capture<'s>(&self, s: &'s str) -> Option<Vec<(&str, &'s str)>> {
        let (first, last) = (self.fixed.first()?, self.fixed.last()?);
        let mut rest = s.strip_prefix(first.as_str())?.strip_suffix(last.as_str())?;
        let mut values: Vec<(&str, &'s str)> = Vec::with_capacity(self.names.len());
        for (i, name) in self.names.iter().enumerate() {
            let value = match self.fixed.get(i + 1).filter(|_| i + 1 < self.names.len()) {
                Some(next) => {
                    // The value has at least one character: start looking after it. Before the
                    // last value, the last match: "{name}: {app} can't open…" with a name
                    // "a: b.pptx" splits after the name, not inside it. An id ([`IDS`]) never
                    // holds the fixed text, so it ends at the first match: the message after
                    // "invalid parameters for `{cmd}`: " may hold "`: " itself. So does a value
                    // before a message ([`WORDING`]): an error is likelier to hold ": " than a
                    // file name ("Couldn't open {name}: {e}" with "deck.key: not a presentation…").
                    let skip = rest.chars().next()?.len_utf8();
                    let after = rest.get(skip..)?;
                    let before_message = self.names.get(i + 1).is_some_and(|n| WORDING.contains(&n.as_str()));
                    let last = i + 2 == self.names.len() && !IDS.contains(&name.as_str()) && !before_message;
                    let found = if last { after.rfind(next.as_str()) } else { after.find(next.as_str()) };
                    let at = found? + skip;
                    let value = rest.get(..at)?;
                    rest = rest.get(at + next.len()..)?;
                    value
                }
                None => std::mem::take(&mut rest),
            };
            if value.is_empty()
                || values.iter().any(|(n, v)| *n == name.as_str() && *v != value)
                || (ONE_WORD.contains(&name.as_str()) && value.contains(char::is_whitespace))
            {
                return None;
            }
            values.push((name, value));
        }
        Some(values)
    }
}

/// The catalogs' plain rows with placeholders, read once. The rows are read as craft-i18n reads
/// them (a leading BOM, `\r\n`, exactly three columns, `\n` `\t` `\\` escapes read left to right);
/// a row it rejected isn't loaded there, so [`t_dynamic`] also skips any template without a
/// translation in the current language.
static TEMPLATES: LazyLock<Vec<Template>> = LazyLock::new(|| {
    let mut seen = std::collections::HashSet::new();
    CRAFT_I18N
        .iter()
        .flat_map(|(_, common, app)| [app, common])
        .flat_map(|text| text.strip_prefix('\u{feff}').unwrap_or(text).split('\n'))
        .map(|line| line.strip_suffix('\r').unwrap_or(line))
        .filter(|line| !line.starts_with('#'))
        .filter_map(|line| match line.split('\t').collect::<Vec<_>>().as_slice() {
            ["", source, _] if source.contains('{') => unescape(source),
            _ => None,
        })
        .filter(|source| seen.insert(source.clone()))
        .filter_map(|source| Template::parse(&source))
        .collect()
});

/// A catalog column's text: `\n`, `\t` and `\\` undone; `None` for another escape.
fn unescape(text: &str) -> Option<String> {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        out.push(match chars.next()? {
            'n' => '\n',
            't' => '\t',
            '\\' => '\\',
            _ => return None,
        });
    }
    Some(out)
}

/// Names egui itself gives widgets for screen readers (a panel's resize handle, a window's close
/// button), English in egui's code. [`EguiNames`] translates them in each frame's output.
const EGUI_NAMES: [&str; 2] = ["Resize panel", "Close window"];

/// An egui plugin that shows [`EGUI_NAMES`] in the current language in the accessibility tree.
pub struct EguiNames;

impl egui::Plugin for EguiNames {
    fn debug_name(&self) -> &'static str {
        "i18n::EguiNames"
    }

    fn output_hook(&mut self, _ctx: &egui::Context, output: &mut egui::FullOutput) {
        if current() == Lang::EN {
            return;
        }
        let Some(update) = output.platform_output.accesskit_update.as_mut() else { return };
        for (_, node) in &mut update.nodes {
            if let Some(name) = node.label().and_then(|l| EGUI_NAMES.into_iter().find(|n| *n == l)) {
                node.set_label(t(name));
            }
        }
    }
}

/// Whether the Korean catalogs have a plain row for `s`.
pub fn has_ko(s: &str) -> bool {
    Lang::from_code("ko").is_some_and(|ko| has(ko, s))
}

#[cfg(test)]
pub(crate) mod audit;
#[cfg(test)]
mod fork_tests;
#[cfg(test)]
mod sweep_tests;
#[cfg(test)]
mod tests;
