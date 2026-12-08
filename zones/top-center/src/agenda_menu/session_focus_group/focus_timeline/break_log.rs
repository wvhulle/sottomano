use sottomano_surfaces::hover_cards::{
    hover_card_body::{Caption, SectionBody, SectionContent, dictionary_table},
    value_cells::{LabeledValue, ValueCell},
};
use sottomano_system_readings::login_session_presence::focus_time_ledger::Accounting;

pub struct BreakLog<'view> {
    pub accounting: Accounting<'view>,
}

impl BreakLog<'_> {
    pub fn focus_settings(&self) -> SectionBody {
        let config = self.accounting.config;
        SectionBody {
            caption: Caption::Captioned(
                "Turning the screen off or suspending always counts as a break, however short. \
                 Alerts count from the end of the last break."
                    .to_owned(),
            ),
            content: SectionContent::Table(dictionary_table([
                LabeledValue::new(
                    "Idle after no input for",
                    ValueCell::duration(config.idle_detection_delay),
                ),
                LabeledValue::new(
                    "Idle pause becomes a break after",
                    ValueCell::duration(config.idle_after),
                ),
                LabeledValue::new("Snooze lasts", ValueCell::duration(config.warning_snooze)),
            ])),
        }
    }
}
