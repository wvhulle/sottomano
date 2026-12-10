use std::collections::{BTreeMap, BTreeSet};

use sottomano_compositor_model::{
    compositor_styling_model::title_without_status_prefix, compositor_window_facts::WindowTitle,
    compositor_window_state::CompositorWindowState,
};

#[derive(Debug, Default)]
pub struct ShownWindowTitles {
    pub titles_by_window: BTreeMap<u64, BTreeSet<String>>,
}

impl ShownWindowTitles {
    pub fn observe(&mut self, compositor: &CompositorWindowState) {
        self.titles_by_window
            .retain(|window_id, _| compositor.windows.contains_key(window_id));
        compositor.windows.values().for_each(|window| {
            let WindowTitle::Titled(title) = &window.title else {
                return;
            };
            let shown_title = title_without_status_prefix(title);
            if shown_title.is_empty() {
                return;
            }
            self.titles_by_window
                .entry(window.id)
                .or_default()
                .insert(shown_title.to_owned());
        });
    }
}

#[cfg(test)]
mod shown_window_titles_tests;
