use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct ClipboardSharing {
    pub toast_preview_lines: usize,
    pub share_commands: Vec<ShareCommand>,
}

impl Default for ClipboardSharing {
    fn default() -> Self {
        Self {
            toast_preview_lines: 6,
            share_commands: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ShareCommand {
    pub label: String,
    pub glyph: ShareCommandGlyph,
    pub command: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ShareCommandGlyph {
    Note,
    Terminal,
    Robot,
    Chat,
    Envelope,
    Bookmark,
    Translate,
    Code,
    Phone,
    Cloud,
}
