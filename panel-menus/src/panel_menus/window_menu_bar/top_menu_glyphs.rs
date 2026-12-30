use sottomano_surfaces::glyph_icons::phosphor::{Phosphor, Weight};

struct TopMenuKeywordGlyph {
    keywords: &'static [&'static str],
    glyph: Phosphor,
}

impl TopMenuKeywordGlyph {
    const fn new(keywords: &'static [&'static str], glyph: Phosphor) -> Self {
        Self { keywords, glyph }
    }
}

#[must_use]
pub fn top_menu_glyph(top_menu_label: &str) -> Phosphor {
    let keyword_glyphs = [
        TopMenuKeywordGlyph::new(&["file"], Phosphor::Folder(Weight::Regular)),
        TopMenuKeywordGlyph::new(&["edit"], Phosphor::PencilSimple(Weight::Regular)),
        TopMenuKeywordGlyph::new(&["view"], Phosphor::Eye(Weight::Regular)),
        TopMenuKeywordGlyph::new(
            &["settings", "preferences", "options"],
            Phosphor::Gear(Weight::Regular),
        ),
        TopMenuKeywordGlyph::new(&["help"], Phosphor::Question(Weight::Regular)),
        TopMenuKeywordGlyph::new(&["tools"], Phosphor::Wrench(Weight::Regular)),
        TopMenuKeywordGlyph::new(&["window"], Phosphor::AppWindow(Weight::Regular)),
        TopMenuKeywordGlyph::new(&["go", "navigate"], Phosphor::Compass(Weight::Regular)),
        TopMenuKeywordGlyph::new(&["bookmarks"], Phosphor::BookmarkSimple(Weight::Regular)),
        TopMenuKeywordGlyph::new(
            &["history"],
            Phosphor::ClockCounterClockwise(Weight::Regular),
        ),
        TopMenuKeywordGlyph::new(&["insert"], Phosphor::PlusSquare(Weight::Regular)),
        TopMenuKeywordGlyph::new(&["format"], Phosphor::TextAa(Weight::Regular)),
        TopMenuKeywordGlyph::new(&["image"], Phosphor::Image(Weight::Regular)),
        TopMenuKeywordGlyph::new(
            &["select", "selection"],
            Phosphor::Selection(Weight::Regular),
        ),
    ];
    let label_words: Vec<String> = top_menu_label
        .split(|label_char: char| !label_char.is_alphanumeric())
        .filter(|label_word| !label_word.is_empty())
        .map(str::to_lowercase)
        .collect();
    keyword_glyphs
        .iter()
        .find(|keyword_glyph| {
            keyword_glyph
                .keywords
                .iter()
                .any(|keyword| label_words.iter().any(|label_word| label_word == keyword))
        })
        .map_or(Phosphor::ListDashes(Weight::Regular), |keyword_glyph| {
            keyword_glyph.glyph
        })
}
