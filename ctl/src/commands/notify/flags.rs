use clap::{Args, ValueEnum};
use sottomano_ctl::window_notifications::{
    FocusedWindowPolicy, NotificationActionChoice, NotificationSection, NotificationSeverity,
    NotifyRequest, SectionStyle, TitledWindow, ToastCategory, ToastProgress, ToastReply,
    ToastSound, ToastTag, ToastWindowTarget, WindowNotification,
};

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
    #[arg(long, help = "Body text.")]
    text: Option<String>,
    #[arg(
        long,
        help = "Preformatted body text, such as a command or its output."
    )]
    code: Option<String>,
    #[arg(long, help = "Quoted body text, such as an agent's last answer.")]
    quote: Option<String>,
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
        let sections = [
            flags.text.map(|text| NotificationSection {
                style: SectionStyle::Text,
                text,
            }),
            flags.code.map(|text| NotificationSection {
                style: SectionStyle::Code,
                text,
            }),
            flags.quote.map(|text| NotificationSection {
                style: SectionStyle::Quote,
                text,
            }),
        ]
        .into_iter()
        .flatten()
        .collect();
        let actions = flags
            .action
            .as_chunks::<2>()
            .0
            .iter()
            .map(|[key, label]| NotificationActionChoice {
                key: key.clone(),
                label: label.clone(),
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
                sections,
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
        }
    }
}
