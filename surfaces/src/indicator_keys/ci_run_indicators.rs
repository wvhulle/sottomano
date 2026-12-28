use std::fmt::{Display, Formatter, Result as FmtResult};

use serde::{Deserialize, Serialize};

use crate::glyph_icons::{
    icon_glyph::IconGlyph,
    phosphor::{Phosphor, Weight},
    simple_icons::SimpleIcon,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum CiRunnerKind {
    Woodpecker,
    Forgejo,
}

impl CiRunnerKind {
    #[must_use]
    pub const fn runner_icon(self) -> IconGlyph {
        match self {
            CiRunnerKind::Woodpecker => IconGlyph::Phosphor(Phosphor::Bird(Weight::Regular)),
            CiRunnerKind::Forgejo => IconGlyph::SimpleIcon(SimpleIcon::Forgejo),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum CiRunSubject {
    RunnerFailure,
    Task { title: String },
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct CiRunKey {
    pub runner_kind: CiRunnerKind,
    pub runner_label: String,
    pub subject: CiRunSubject,
}

impl Display for CiRunKey {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FmtResult {
        formatter.write_str(match &self.subject {
            CiRunSubject::RunnerFailure => &self.runner_label,
            CiRunSubject::Task { title } => title,
        })
    }
}
