use iced::Task;

use super::{OutputWindows, WindowRowLayout, WindowTitleLength};
use crate::background_runtime::{background_work::logged_failure_task, sqlite_singleton_flag};

#[derive(Debug, Clone, Copy)]
pub enum WindowPreferenceMessage {
    RowLayoutLoaded(WindowRowLayout),
    TitleLengthLoaded(WindowTitleLength),
    ToggleRowLayout,
    ToggleTitleLength,
}

impl OutputWindows {
    pub fn load() -> Task<WindowPreferenceMessage> {
        Task::batch([
            Task::perform(
                sqlite_singleton_flag::load(WindowRowLayout::default()),
                WindowPreferenceMessage::RowLayoutLoaded,
            ),
            Task::perform(
                sqlite_singleton_flag::load(WindowTitleLength::default()),
                WindowPreferenceMessage::TitleLengthLoaded,
            ),
        ])
    }

    pub fn update_preference(
        &mut self,
        preference: WindowPreferenceMessage,
    ) -> Task<WindowPreferenceMessage> {
        let window_list = &mut self.window_list;
        match preference {
            WindowPreferenceMessage::RowLayoutLoaded(row_layout) => {
                window_list.row_layout = row_layout;
                Task::none()
            }
            WindowPreferenceMessage::TitleLengthLoaded(title_length) => {
                window_list.title_length = title_length;
                Task::none()
            }
            WindowPreferenceMessage::ToggleRowLayout => {
                window_list.row_layout = window_list.row_layout.toggled();
                logged_failure_task(
                    "singleton flag: save".to_owned(),
                    sqlite_singleton_flag::save(window_list.row_layout),
                )
            }
            WindowPreferenceMessage::ToggleTitleLength => {
                window_list.title_length = window_list.title_length.toggled();
                logged_failure_task(
                    "singleton flag: save".to_owned(),
                    sqlite_singleton_flag::save(window_list.title_length),
                )
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{OutputWindows, WindowPreferenceMessage, WindowRowLayout};

    #[test]
    fn windows_are_grouped_by_location_until_a_stored_layout_says_otherwise() {
        let mut output_windows = OutputWindows::default();
        assert_eq!(
            output_windows.window_list.row_layout,
            WindowRowLayout::GroupedByLocation
        );
        let _ = output_windows.update_preference(WindowPreferenceMessage::RowLayoutLoaded(
            WindowRowLayout::Flat,
        ));
        assert_eq!(output_windows.window_list.row_layout, WindowRowLayout::Flat);
    }
}
