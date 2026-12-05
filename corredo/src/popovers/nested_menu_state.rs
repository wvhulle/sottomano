#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum NestedMenuLayout {
    #[default]
    Cascading,
    Accordion,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum NestedMenuOpenTrigger {
    Hover,
    #[default]
    Press,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum OpenGroupLimit {
    One,
    #[default]
    Several,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SubmenuConnector {
    #[default]
    Hidden,
    Shown,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct NestedMenuPresentation {
    pub layout: NestedMenuLayout,
    pub open_trigger: NestedMenuOpenTrigger,
    pub accordion_open_limit: OpenGroupLimit,
    pub submenu_connector: SubmenuConnector,
}

impl NestedMenuPresentation {
    #[must_use]
    pub const fn open_group_limit(self) -> OpenGroupLimit {
        match self.layout {
            NestedMenuLayout::Cascading => OpenGroupLimit::One,
            NestedMenuLayout::Accordion => self.accordion_open_limit,
        }
    }

    #[must_use]
    pub const fn with_layout_toggled(self) -> Self {
        Self {
            layout: match self.layout {
                NestedMenuLayout::Cascading => NestedMenuLayout::Accordion,
                NestedMenuLayout::Accordion => NestedMenuLayout::Cascading,
            },
            ..self
        }
    }

    #[must_use]
    pub const fn with_open_trigger_toggled(self) -> Self {
        Self {
            open_trigger: match self.open_trigger {
                NestedMenuOpenTrigger::Hover => NestedMenuOpenTrigger::Press,
                NestedMenuOpenTrigger::Press => NestedMenuOpenTrigger::Hover,
            },
            ..self
        }
    }

    #[must_use]
    pub const fn with_submenu_connector_toggled(self) -> Self {
        Self {
            submenu_connector: match self.submenu_connector {
                SubmenuConnector::Hidden => SubmenuConnector::Shown,
                SubmenuConnector::Shown => SubmenuConnector::Hidden,
            },
            ..self
        }
    }

    #[must_use]
    pub const fn with_open_limit_toggled(self) -> Self {
        Self {
            accordion_open_limit: match self.accordion_open_limit {
                OpenGroupLimit::One => OpenGroupLimit::Several,
                OpenGroupLimit::Several => OpenGroupLimit::One,
            },
            ..self
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct NestedMenuState<SubmenuKey> {
    pub open_submenus: Vec<SubmenuKey>,
    scrolled_px: Vec<f32>,
}

impl<SubmenuKey> Default for NestedMenuState<SubmenuKey> {
    fn default() -> Self {
        Self {
            open_submenus: Vec::new(),
            scrolled_px: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum NestedMenuAction<SubmenuKey> {
    Opened(Vec<SubmenuKey>),
    Scrolled { depth: usize, scrolled_px: f32 },
}

impl<SubmenuKey: Clone + PartialEq> NestedMenuState<SubmenuKey> {
    pub fn perform(&mut self, action: NestedMenuAction<SubmenuKey>) {
        match action {
            NestedMenuAction::Opened(open_submenus) => {
                let kept_depths = self
                    .open_submenus
                    .iter()
                    .zip(&open_submenus)
                    .take_while(|(earlier, later)| earlier == later)
                    .count();
                self.scrolled_px.truncate(kept_depths + 1);
                self.open_submenus = open_submenus;
            }
            NestedMenuAction::Scrolled { depth, scrolled_px } => {
                if self.scrolled_px.len() <= depth {
                    self.scrolled_px.resize(depth + 1, 0.0);
                }
                self.scrolled_px[depth] = scrolled_px;
            }
        }
    }

    pub fn close(&mut self) {
        *self = Self::default();
    }

    pub fn adopt(&mut self, presentation: NestedMenuPresentation) {
        if presentation.open_group_limit() == OpenGroupLimit::One {
            self.open_submenus.truncate(1);
        }
    }

    #[must_use]
    pub fn scrolled_px(&self, depth: usize) -> f32 {
        self.scrolled_px.get(depth).copied().unwrap_or_default()
    }

    pub(crate) fn toggling(
        &self,
        submenu_path: &[SubmenuKey],
        open_limit: OpenGroupLimit,
    ) -> NestedMenuAction<SubmenuKey> {
        let Some((toggled, ancestors)) = submenu_path.split_last() else {
            return NestedMenuAction::Opened(self.open_submenus.clone());
        };
        let open_submenus = if self.open_submenus.contains(toggled) {
            match open_limit {
                OpenGroupLimit::One => ancestors.to_vec(),
                OpenGroupLimit::Several => self
                    .open_submenus
                    .iter()
                    .filter(|open| *open != toggled)
                    .cloned()
                    .collect(),
            }
        } else {
            match open_limit {
                OpenGroupLimit::One => submenu_path.to_vec(),
                OpenGroupLimit::Several => self
                    .open_submenus
                    .iter()
                    .cloned()
                    .chain([toggled.clone()])
                    .collect(),
            }
        };
        NestedMenuAction::Opened(open_submenus)
    }
}
