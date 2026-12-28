use std::fmt::{Display, Formatter, Result as FmtResult};

use serde::{Deserialize, Serialize};
use sottomano_system_readings::{
    Source,
    caldav_tasks_events::{
        caldav_open_tasks::OpenTaskListSource, caldav_upcoming_events::UpcomingEventListSource,
    },
};

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum CaldavIndicatorKey {
    UpcomingEvents,
    OpenTasks,
}

impl Display for CaldavIndicatorKey {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FmtResult {
        formatter.write_str(match self {
            CaldavIndicatorKey::UpcomingEvents => UpcomingEventListSource::NAME,
            CaldavIndicatorKey::OpenTasks => OpenTaskListSource::NAME,
        })
    }
}
