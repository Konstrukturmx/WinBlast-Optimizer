//! Command palette (Ctrl+K): accent/diacritic-insensitive, ranked search over every view and a
//! few shell actions. A non-empty query also offers "search tweaks for <query>", which the
//! Slint side hands to the Advanced Matrix search.

use slint::SharedString;

use crate::app::pages::OLD_VIEWS;
use crate::app::ActiveView;
use crate::core::i18n::{I18n, Language};

use super::i18n::lookup;
use super::PaletteItem;

/// (action id, icon, label key). Executed by `ui/shell/command_palette.slint`.
pub const ACTIONS: [(&str, &str, &str); 3] = [
    ("scan", "scan", "ScanSystem"),
    ("theme", "theme", "PaletteToggleTheme"),
    ("motion", "motion", "PaletteToggleMotion"),
];

/// Maximum number of view/action rows shown (the tweak-search row comes on top of this).
pub const MAX_RESULTS: usize = 10;

/// Strip a leading symbol that some labels carry; the palette has its own icon column.
fn clean_label(s: &str) -> String {
    s.trim_start_matches(|c: char| !c.is_alphanumeric()).trim().to_string()
}

/// 0 = a word starts with the query, 1 = substring of label or id, None = no match.
fn rank(query: &str, label: &str, id: &str) -> Option<u8> {
    if query.is_empty() {
        return Some(1);
    }
    let folded = I18n::fold_search_str(label);
    if folded.starts_with(query) || folded.split(|c: char| !c.is_alphanumeric()).any(|w| w.starts_with(query)) {
        return Some(0);
    }
    if folded.contains(query) || I18n::fold_search_str(&id.replace('_', " ")).contains(query) {
        return Some(1);
    }
    None
}

fn item(kind: &str, id: &str, icon: &str, label: String, hint: String) -> PaletteItem {
    PaletteItem {
        kind: kind.into(),
        id: id.into(),
        icon: icon.into(),
        label: SharedString::from(label),
        hint: SharedString::from(hint),
    }
}

/// Ranked results for `query` in `lang`.
pub fn search(lang: Language, query: &str) -> Vec<PaletteItem> {
    let raw = query.trim();
    let q = I18n::fold_search_str(raw);
    let mut scored: Vec<(u8, usize, PaletteItem)> = Vec::new();
    for (order, view) in ActiveView::ALL_VIEWS.into_iter().enumerate() {
        let label = clean_label(&lookup(lang, view.label_key()));
        let page = clean_label(&lookup(lang, view.page().label_key()));
        // Also found by the name of its page, and by the name of a page 2.0 merged into it.
        let old = OLD_VIEWS.iter().filter(|(.., v)| *v == view && !q.is_empty());
        let r = std::iter::once(rank(&q, &label, view.name()))
            .chain([rank(&q, &page, view.page().id()).map(|r| r + 2)])
            .chain(old.map(|(id, key, _)| rank(&q, &clean_label(&lookup(lang, key)), id).map(|r| r + 2)))
            .flatten()
            .min();
        if let Some(r) = r {
            scored.push((r, order, item("view", view.name(), view.page().id(), label, page)));
        }
    }
    for (order, (id, icon, key)) in ACTIONS.iter().enumerate() {
        let label = clean_label(&lookup(lang, key));
        if let Some(r) = rank(&q, &label, id) {
            // Actions first when browsing, interleaved by rank when searching.
            let order = if q.is_empty() { order } else { ActiveView::ALL_VIEWS.len() + order };
            scored.push((r, order, item("action", id, icon, label, "↵".to_string())));
        }
    }
    if q.is_empty() {
        // Browsing: actions, then views in page order.
        scored.sort_unstable_by_key(|(_, order, it)| (it.kind != "action", *order));
    } else {
        scored.sort_by_key(|(r, order, _)| (*r, *order));
    }
    let mut out: Vec<PaletteItem> = scored.into_iter().take(MAX_RESULTS).map(|(_, _, it)| it).collect();
    if !q.is_empty() {
        let label = format!("{} “{}”", lookup(lang, "PaletteSearchTweaks"), raw);
        let hint = clean_label(&lookup(lang, "NavFpsOptimization"));
        out.push(item("tweaks", raw, "search", label, hint));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui_slint::i18n::is_known_key;
    use crate::ui_slint::shell::view_from_name;

    #[test]
    fn every_view_and_page_has_a_name_and_is_found_by_it() {
        for v in ActiveView::ALL_VIEWS {
            assert!(is_known_key(v.label_key()), "unknown label key {}", v.label_key());
            assert!(is_known_key(v.page().label_key()), "unknown page key {}", v.page().label_key());
            let r = search(Language::English, &clean_label(&lookup(Language::English, v.label_key())));
            assert_eq!(r.iter().filter(|i| i.id == v.name()).count(), 1, "{v:?} is not found by its own name");
            assert_eq!(view_from_name(v.name()), Some(v));
        }
        for (_, _, key) in ACTIONS {
            assert!(is_known_key(key), "unknown action key {key}");
        }
    }

    /// Pages that 2.0 took out are still found by their old names, in every language.
    #[test]
    fn old_page_names_lead_to_the_view_that_replaced_them() {
        for lang in Language::ALL {
            for (id, key, view) in OLD_VIEWS {
                assert!(is_known_key(key), "{key}");
                let r = search(lang, &clean_label(&lookup(lang, key)));
                assert!(r.iter().any(|i| i.kind == "view" && i.id == view.name()), "{lang:?} {id}");
            }
        }
    }

    #[test]
    fn a_page_name_lists_its_tabs() {
        let r = search(Language::English, "cooling");
        let views: Vec<&str> = r.iter().filter(|i| i.kind == "view").map(|i| i.id.as_str()).collect();
        assert_eq!(views, ["thermal", "cpu_parking"]);
    }

    #[test]
    fn empty_query_lists_actions_first_without_tweak_row() {
        let r = search(Language::English, "");
        assert_eq!(r.len(), MAX_RESULTS);
        assert_eq!(r[0].kind.as_str(), "action");
        assert!(r.iter().all(|i| i.kind.as_str() != "tweaks"));
    }

    #[test]
    fn query_matches_are_ranked_and_end_with_tweak_search() {
        let r = search(Language::English, "  thermal ");
        assert_eq!(r.first().map(|i| i.id.as_str()), Some("thermal"));
        let last = r.last().expect("tweak row");
        assert_eq!(last.kind.as_str(), "tweaks");
        assert_eq!(last.id.as_str(), "thermal");
    }

    #[test]
    fn search_is_accent_insensitive_and_localized() {
        // German "Thermik"/"Thermal" style labels still match a plain ASCII query via the view id.
        let r = search(Language::German, "parking");
        assert!(r.iter().any(|i| i.id.as_str() == "cpu_parking"));
        let none = search(Language::English, "zzzz-no-such-view");
        assert_eq!(none.len(), 1, "only the tweak-search row remains");
    }
}
