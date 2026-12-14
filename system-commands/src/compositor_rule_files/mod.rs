use std::{
    error::Error,
    fmt, io, mem,
    path::{Path, PathBuf},
};

use sottomano_compositor_model::compositor_styling_model::{
    CompositorRulesRendering, CompositorStyling, CompositorStylingFacts, EdgeShadowLook,
    ModifierBindSupport, SwitchHeat,
};
use sottomano_toml_config::group_menus::MenuHintTrigger;
use tokio::fs;

#[cfg(test)]
mod compositor_rule_files_tests;

#[derive(Debug, Clone)]
enum WriteSlot {
    Idle,
    Writing { rules: String },
    WritingThenNext { rules: String, next_rules: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum StylingReadiness {
    AwaitingStyling,
    Loaded,
}

#[derive(Debug)]
pub struct RulesWrite {
    path: PathBuf,
    rules: String,
}

impl RulesWrite {
    pub async fn run(self) -> Result<(), io::ErrorKind> {
        replace(&self.path, &self.rules)
            .await
            .map_err(|write_error| write_error.kind())
    }
}

#[derive(Debug)]
pub enum SaveStep {
    NothingInFlight,
    WriteInFlight,
    StartWrite(RulesWrite),
    Render(CompositorRulesRendering),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RulesSaveError {
    StylingNotLoaded,
    Rendering(String),
}

impl Error for RulesSaveError {}

impl fmt::Display for RulesSaveError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::StylingNotLoaded => write!(formatter, "the stored styling is not loaded yet"),
            Self::Rendering(render_error) => write!(formatter, "rendering failed: {render_error}"),
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct UnwritableRules<'path> {
    pub path: &'path Path,
    pub kind: io::ErrorKind,
}

impl sottomano_system_readings::ShellSource for UnwritableRules<'_> {}

#[derive(Debug, Clone)]
enum WrittenRules {
    NothingWritten,
    Written(String),
}

#[derive(Debug, Clone, Copy)]
enum WriteHealth {
    Writable,
    Unwritable(io::ErrorKind),
}

#[derive(Debug, Clone)]
pub struct CompositorRulesFile {
    pub config_home: PathBuf,
    pub facts: CompositorStylingFacts,
    pub path: PathBuf,
    readiness: StylingReadiness,
    written: WrittenRules,
    write_health: WriteHealth,
    write_slot: WriteSlot,
    switch_heat: SwitchHeat,
    edge_shadow_look: EdgeShadowLook,
    modifier_bind_support: ModifierBindSupport,
    hint_trigger: MenuHintTrigger,
    control_program: PathBuf,
}

impl CompositorRulesFile {
    #[must_use]
    pub fn new(
        config_home: &Path,
        facts: CompositorStylingFacts,
        control_program: PathBuf,
    ) -> Self {
        Self {
            config_home: config_home.to_path_buf(),
            facts,
            path: config_home.join("sottomano").join(facts.rules_file_name),
            readiness: StylingReadiness::AwaitingStyling,
            written: WrittenRules::NothingWritten,
            write_health: WriteHealth::Writable,
            write_slot: WriteSlot::Idle,
            switch_heat: SwitchHeat::default(),
            edge_shadow_look: EdgeShadowLook::default(),
            modifier_bind_support: ModifierBindSupport::default(),
            hint_trigger: MenuHintTrigger::default(),
            control_program,
        }
    }

    #[must_use]
    pub fn unwritable(&self) -> Option<UnwritableRules<'_>> {
        let WriteHealth::Unwritable(kind) = self.write_health else {
            return None;
        };
        Some(UnwritableRules {
            path: &self.path,
            kind,
        })
    }

    pub fn styling_loaded(
        &mut self,
        styling: CompositorStyling,
    ) -> Result<SaveStep, RulesSaveError> {
        self.readiness = StylingReadiness::Loaded;
        self.save(styling)
    }

    pub fn reheat(
        &mut self,
        styling: CompositorStyling,
        switch_heat: SwitchHeat,
        edge_shadow_look: EdgeShadowLook,
    ) -> Result<SaveStep, RulesSaveError> {
        if switch_heat == self.switch_heat && edge_shadow_look == self.edge_shadow_look {
            return Ok(self.current_step());
        }
        self.switch_heat = switch_heat;
        self.edge_shadow_look = edge_shadow_look;
        self.save(styling)
    }

    pub fn adopt_hint_trigger(
        &mut self,
        styling: CompositorStyling,
        hint_trigger: MenuHintTrigger,
    ) -> Result<SaveStep, RulesSaveError> {
        if hint_trigger == self.hint_trigger {
            return Ok(self.current_step());
        }
        self.hint_trigger = hint_trigger;
        self.save(styling)
    }

    pub fn adopt_modifier_bind_support(
        &mut self,
        styling: CompositorStyling,
        modifier_bind_support: ModifierBindSupport,
    ) -> Result<SaveStep, RulesSaveError> {
        if modifier_bind_support == self.modifier_bind_support {
            return Ok(self.current_step());
        }
        self.modifier_bind_support = modifier_bind_support;
        self.save(styling)
    }

    pub fn save(&mut self, styling: CompositorStyling) -> Result<SaveStep, RulesSaveError> {
        if self.readiness == StylingReadiness::AwaitingStyling {
            return Err(RulesSaveError::StylingNotLoaded);
        }
        Ok(SaveStep::Render(CompositorRulesRendering {
            styling,
            switch_heat: self.switch_heat.clone(),
            edge_shadow_look: self.edge_shadow_look,
            modifier_bind_support: self.modifier_bind_support,
            hint_trigger: self.hint_trigger,
            control_program: self.control_program.clone(),
        }))
    }

    pub fn adopt_rendered(
        &mut self,
        rendered: Result<String, String>,
    ) -> Result<SaveStep, RulesSaveError> {
        let rules = rendered.map_err(RulesSaveError::Rendering)?;
        if self.newest_rules() == Some(rules.as_str()) {
            return Ok(self.current_step());
        }
        Ok(match mem::replace(&mut self.write_slot, WriteSlot::Idle) {
            WriteSlot::Idle => self.start_write(rules),
            WriteSlot::Writing { rules: in_flight }
            | WriteSlot::WritingThenNext {
                rules: in_flight, ..
            } => {
                self.write_slot = WriteSlot::WritingThenNext {
                    rules: in_flight,
                    next_rules: rules,
                };
                SaveStep::WriteInFlight
            }
        })
    }

    pub fn finish_write(&mut self, written: Result<(), io::ErrorKind>) -> SaveStep {
        let (finished_rules, waiting_rules) =
            match mem::replace(&mut self.write_slot, WriteSlot::Idle) {
                WriteSlot::Idle => return SaveStep::NothingInFlight,
                WriteSlot::Writing { rules } => (rules, None),
                WriteSlot::WritingThenNext { rules, next_rules } => (rules, Some(next_rules)),
            };
        match written {
            Ok(()) => {
                self.written = WrittenRules::Written(finished_rules);
                self.write_health = WriteHealth::Writable;
            }
            Err(kind) => self.write_health = WriteHealth::Unwritable(kind),
        }
        waiting_rules.map_or(SaveStep::NothingInFlight, |rules| self.start_write(rules))
    }

    fn start_write(&mut self, rules: String) -> SaveStep {
        let path = self.path.clone();
        self.write_slot = WriteSlot::Writing {
            rules: rules.clone(),
        };
        SaveStep::StartWrite(RulesWrite { path, rules })
    }

    fn current_step(&self) -> SaveStep {
        match self.write_slot {
            WriteSlot::Idle => SaveStep::NothingInFlight,
            WriteSlot::Writing { .. } | WriteSlot::WritingThenNext { .. } => {
                SaveStep::WriteInFlight
            }
        }
    }

    fn newest_rules(&self) -> Option<&str> {
        match &self.write_slot {
            WriteSlot::WritingThenNext { next_rules, .. } => Some(next_rules),
            WriteSlot::Writing { rules } => Some(rules),
            WriteSlot::Idle => match &self.written {
                WrittenRules::Written(rules) => Some(rules),
                WrittenRules::NothingWritten => None,
            },
        }
    }
}

async fn replace(path: &Path, contents: &str) -> io::Result<()> {
    if let Some(directory) = path.parent() {
        fs::create_dir_all(directory).await?;
    }
    let mut staged_name = path.file_name().unwrap_or_default().to_owned();
    staged_name.push(".staged");
    let staged = path.with_file_name(staged_name);
    fs::write(&staged, contents).await?;
    fs::rename(&staged, path).await
}
