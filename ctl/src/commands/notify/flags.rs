use clap::{Args, ValueEnum};
use jiff::SignedDuration;
use sottomano_bus_contract::window_notifications::{
    BodyFormat, FocusedWindowPolicy, NotificationActionChoice, NotificationSeverity, NotifyRequest,
    TitledWindow, ToastCategory, ToastExpiry, ToastProgress, ToastReplacement, ToastReply,
    ToastSound, ToastTag, ToastWindowTarget, WindowNotification,
    action_meanings::ActionMeaningSource,
};

fn expiry_millis(written_length: &str) -> Result<u32, String> {
    let requested: SignedDuration = written_length
        .parse()
        .map_err(|unreadable: jiff::Error| unreadable.to_string())?;
    match u32::try_from(requested.as_millis()) {
        Ok(0) | Err(_) => Err("must be between 1ms and about 49 days".to_owned()),
        Ok(millis) => Ok(millis),
    }
}

#[derive(Debug, Args)]
#[group(id = "notify_flags", multiple = true)]
pub struct NotifyFlags {
    #[arg(
        long,
        required_unless_present = "json",
        help = "First line of the toast."
    )]
    summary: Option<String>,
    #[arg(
        long,
        required_unless_present = "json",
        help = "Program whose icon the toast shows, such as claude or cargo."
    )]
    program: Option<String>,
    #[arg(long, help = "Body of the toast, read according to --format.")]
    body: Option<String>,
    #[arg(
        short,
        long,
        value_enum,
        default_value_t = BodyFormatChoice::Literal,
        requires = "body",
        help = "How to read the body: literal text, toast HTML markup, or Markdown."
    )]
    format: BodyFormatChoice,
    #[arg(long, value_enum, default_value_t = SeverityChoice::Normal)]
    severity: SeverityChoice,
    #[arg(
        long,
        value_enum,
        default_value_t = WhenFocused::Show,
        help = "Whether to show the toast while its window is focused."
    )]
    when_focused: WhenFocused,
    #[arg(
        long,
        num_args = 2,
        value_names = ["KEY", "LABEL"],
        help = "An action button; repeatable. The keys move and quit act on the window."
    )]
    action: Vec<String>,
    #[arg(
        long,
        requires = "window_title_part",
        help = "Anchor to a window of this app id instead of the one running this command."
    )]
    window_app_id: Option<String>,
    #[arg(
        long,
        requires = "window_app_id",
        help = "Part of the title of the window named by --window-app-id."
    )]
    window_title_part: Option<String>,
    #[arg(
        long,
        help = "Replace the toast of the same program that carries this tag, and let \
                `sottomanoctl close --tag` close it."
    )]
    tag: Option<String>,
    #[arg(
        long,
        value_parser = clap::value_parser!(u8).range(0..=100),
        help = "Progress bar filled to this percentage."
    )]
    progress: Option<u8>,
    #[arg(
        long,
        value_name = "PLACEHOLDER",
        help = "Offer a reply field with this placeholder; with --choice print the reply prints \
                as `reply` followed by its text."
    )]
    reply: Option<String>,
    #[arg(
        long,
        help = "What happened, as a freedesktop category such as transfer.complete or a vendor \
                category such as x-agent.finished; the bar picks the sound for it."
    )]
    category: Option<String>,
    #[arg(
        long,
        value_name = "NAME",
        conflicts_with_all = ["sound_file", "silent"],
        help = "Play this sound from the bar's sound theme instead of the category's sound."
    )]
    sound: Option<String>,
    #[arg(
        long,
        value_name = "PATH",
        conflicts_with = "silent",
        help = "Play this sound file instead of the category's sound."
    )]
    sound_file: Option<String>,
    #[arg(long, help = "Show the toast without a sound.")]
    silent: bool,
    #[arg(
        long,
        value_name = "DURATION",
        value_parser = expiry_millis,
        help = "Close the toast after this long, such as 5s, instead of after the bar's timeout \
                for its severity."
    )]
    expire_after: Option<u32>,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum BodyFormatChoice {
    Literal,
    Html,
    Markdown,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum SeverityChoice {
    Quiet,
    Normal,
    Critical,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum WhenFocused {
    Show,
    Skip,
}

impl From<NotifyFlags> for NotifyRequest {
    fn from(flags: NotifyFlags) -> Self {
        let actions = flags
            .action
            .as_chunks::<2>()
            .0
            .iter()
            .map(|[key, label]| NotificationActionChoice {
                key: key.clone(),
                label: label.clone(),
                meaning: ActionMeaningSource::Inferred,
            })
            .collect();
        let window = match flags.window_app_id {
            Some(app_id) => ToastWindowTarget::TitledWindow(TitledWindow {
                app_id,
                title_part: flags
                    .window_title_part
                    .expect("clap requires --window-title-part with --window-app-id"),
            }),
            None => ToastWindowTarget::SenderWindow,
        };
        let sound = if flags.silent {
            ToastSound::Suppressed
        } else if let Some(sound_file) = flags.sound_file {
            ToastSound::File(sound_file)
        } else {
            flags
                .sound
                .map_or(ToastSound::ThemeDefault, ToastSound::Named)
        };
        NotifyRequest {
            notification: WindowNotification {
                summary: flags
                    .summary
                    .expect("clap requires --summary unless --json is given"),
                program: flags
                    .program
                    .expect("clap requires --program unless --json is given"),
                body: flags.body.unwrap_or_default(),
                severity: match flags.severity {
                    SeverityChoice::Quiet => NotificationSeverity::Quiet,
                    SeverityChoice::Normal => NotificationSeverity::Normal,
                    SeverityChoice::Critical => NotificationSeverity::Critical,
                },
                actions,
                focused_window: match flags.when_focused {
                    WhenFocused::Show => FocusedWindowPolicy::Show,
                    WhenFocused::Skip => FocusedWindowPolicy::Skip,
                },
            },
            format: match flags.format {
                BodyFormatChoice::Literal => BodyFormat::Literal,
                BodyFormatChoice::Html => BodyFormat::Html,
                BodyFormatChoice::Markdown => BodyFormat::Markdown,
            },
            window,
            tag: flags.tag.map_or(ToastTag::Untagged, ToastTag::Tagged),
            progress: flags
                .progress
                .map_or(ToastProgress::Unmeasured, ToastProgress::Percent),
            reply: flags
                .reply
                .map_or(ToastReply::NotOffered, |placeholder| ToastReply::Offered {
                    placeholder,
                }),
            category: flags
                .category
                .map_or(ToastCategory::Unspecified, ToastCategory::Named),
            sound,
            expiry: flags
                .expire_after
                .map_or(ToastExpiry::SeverityDefault, ToastExpiry::AfterMillis),
            replacement: ToastReplacement::Fresh,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::expiry_millis;

    #[test]
    fn a_friendly_duration_reads_as_milliseconds() {
        assert_eq!(expiry_millis("5s"), Ok(5000));
        assert_eq!(expiry_millis("1m 30s"), Ok(90_000));
    }

    #[test]
    fn zero_negative_and_oversized_durations_are_refused() {
        assert!(expiry_millis("0s").is_err());
        assert!(expiry_millis("-5s").is_err());
        assert!(expiry_millis("60d").is_err());
        assert!(expiry_millis("soon").is_err());
    }
}
