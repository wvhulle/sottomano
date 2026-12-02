use std::{
    ffi::OsString,
    os::unix::ffi::{OsStrExt, OsStringExt},
    path::PathBuf,
};

use chrono::{DateTime, SecondsFormat, TimeDelta, Utc};
use diesel::{
    ExpressionMethods, Insertable, QueryDsl, Queryable, RunQueryDsl, SqliteConnection,
    declare_sql_function, sql_types::Text, upsert::excluded,
};
use sottomano_system_readings::{
    login_session_presence::focus_time_ledger::{
        FocusSpan, FocusUnit, LoadedSpans, PresenceSpan, SpanWrite,
    },
    sqlite_state_store::{
        StoreError,
        table_schema::{presence_spans, window_focus_spans},
        with_state_store,
    },
};

const RETENTION: TimeDelta = TimeDelta::days(400);

const SORTABLE_INSTANT: SecondsFormat = SecondsFormat::Nanos;
const UTC_AS_Z: bool = true;

#[declare_sql_function]
extern "SQL" {
    #[sql_name = "max"]
    fn later_instant(stored_end: Text, recorded_instant: Text) -> Text;
}

#[derive(Queryable, Insertable)]
#[diesel(table_name = window_focus_spans)]
struct StoredFocusSpan {
    started_at: String,
    ended_at: String,
    window_id: i64,
    app_id: String,
    project_root: Vec<u8>,
}

impl From<&FocusSpan> for StoredFocusSpan {
    fn from(span: &FocusSpan) -> Self {
        span.units.iter().fold(
            Self {
                started_at: sortable_instant(span.started_at),
                ended_at: sortable_instant(span.ended_at),
                window_id: span.window.cast_signed(),
                app_id: String::new(),
                project_root: Vec::new(),
            },
            |stored, unit| match unit {
                FocusUnit::App(app_id) => Self {
                    app_id: app_id.clone(),
                    ..stored
                },
                FocusUnit::Project(root) => Self {
                    project_root: root.as_os_str().as_bytes().to_vec(),
                    ..stored
                },
            },
        )
    }
}

impl TryFrom<StoredFocusSpan> for FocusSpan {
    type Error = chrono::ParseError;

    fn try_from(stored: StoredFocusSpan) -> Result<Self, chrono::ParseError> {
        let app_unit = (!stored.app_id.is_empty()).then_some(FocusUnit::App(stored.app_id));
        let project_unit = (!stored.project_root.is_empty())
            .then(|| FocusUnit::Project(PathBuf::from(OsString::from_vec(stored.project_root))));
        Ok(Self {
            window: stored.window_id.cast_unsigned(),
            units: app_unit.into_iter().chain(project_unit).collect(),
            started_at: stored.started_at.parse()?,
            ended_at: stored.ended_at.parse()?,
        })
    }
}

#[derive(Queryable, Insertable)]
#[diesel(table_name = presence_spans)]
struct StoredPresenceSpan {
    started_at: String,
    ended_at: String,
    presence_state: String,
}

impl From<&PresenceSpan> for StoredPresenceSpan {
    fn from(span: &PresenceSpan) -> Self {
        Self {
            started_at: sortable_instant(span.started_at),
            ended_at: sortable_instant(span.ended_at),
            presence_state: span.state.stored_name().to_owned(),
        }
    }
}

pub async fn load_since(since: DateTime<Utc>, now: DateTime<Utc>) -> LoadedSpans {
    with_state_store("focus spans: load failed", move |connection| {
        connection.immediate_transaction(|connection| {
            forget_before(connection, now - RETENTION)?;
            read_spans(connection, since)
        })
    })
    .await
    .unwrap_or_default()
}

pub async fn record(write: SpanWrite) {
    with_state_store("focus spans: write failed", move |connection| {
        record_span(connection, &write)
    })
    .await;
}

fn sortable_instant(instant: DateTime<Utc>) -> String {
    instant.to_rfc3339_opts(SORTABLE_INSTANT, UTC_AS_Z)
}

fn forget_before(
    connection: &mut SqliteConnection,
    cutoff: DateTime<Utc>,
) -> Result<(), StoreError> {
    let cutoff = sortable_instant(cutoff);
    diesel::delete(window_focus_spans::table)
        .filter(window_focus_spans::started_at.lt(&cutoff))
        .execute(connection)?;
    diesel::delete(presence_spans::table)
        .filter(presence_spans::started_at.lt(&cutoff))
        .execute(connection)?;
    Ok(())
}

fn read_spans(
    connection: &mut SqliteConnection,
    since: DateTime<Utc>,
) -> Result<LoadedSpans, StoreError> {
    let since = sortable_instant(since);
    let window_focus_spans = window_focus_spans::table
        .filter(window_focus_spans::ended_at.ge(&since))
        .order(window_focus_spans::started_at)
        .load::<StoredFocusSpan>(connection)?
        .into_iter()
        .filter_map(|stored| {
            FocusSpan::try_from(stored)
                .inspect_err(|error| {
                    tracing::warn!(error = %error, "focus spans: skipping a stored focus span");
                })
                .ok()
        })
        .collect();
    let presence_spans = presence_spans::table
        .filter(presence_spans::ended_at.ge(&since))
        .order(presence_spans::started_at)
        .load::<StoredPresenceSpan>(connection)?
        .into_iter()
        .filter_map(|stored| {
            let (Ok(started_at), Ok(ended_at), Ok(state)) = (
                stored.started_at.parse(),
                stored.ended_at.parse(),
                stored.presence_state.parse(),
            ) else {
                tracing::warn!(
                    started_at = stored.started_at,
                    "focus spans: skipping a stored presence span"
                );
                return None;
            };
            Some(PresenceSpan {
                state,
                started_at,
                ended_at,
            })
        })
        .collect();
    Ok(LoadedSpans {
        window_focus_spans,
        presence_spans,
    })
}

fn record_span(connection: &mut SqliteConnection, write: &SpanWrite) -> Result<(), StoreError> {
    match write {
        SpanWrite::RecordWindowFocusSpan(span) => {
            diesel::insert_into(window_focus_spans::table)
                .values(StoredFocusSpan::from(span))
                .on_conflict(window_focus_spans::started_at)
                .do_update()
                .set(window_focus_spans::ended_at.eq(later_instant(
                    window_focus_spans::ended_at,
                    excluded(window_focus_spans::ended_at),
                )))
                .execute(connection)?;
        }
        SpanWrite::RecordPresenceSpan(span) => {
            diesel::insert_into(presence_spans::table)
                .values(StoredPresenceSpan::from(span))
                .on_conflict(presence_spans::started_at)
                .do_update()
                .set(presence_spans::ended_at.eq(later_instant(
                    presence_spans::ended_at,
                    excluded(presence_spans::ended_at),
                )))
                .execute(connection)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use chrono::TimeDelta;
    use sottomano_system_readings::{
        login_session_presence::focus_time_ledger::Presence,
        sqlite_state_store::migrated_in_memory_store,
    };

    use super::*;

    fn at(minutes: i64) -> DateTime<Utc> {
        "2026-10-14T10:00:00Z".parse::<DateTime<Utc>>().unwrap() + TimeDelta::minutes(minutes)
    }

    fn focus_span(minute: i64) -> FocusSpan {
        FocusSpan {
            window: 42,
            units: vec![
                FocusUnit::App("kitty".to_owned()),
                FocusUnit::Project(PathBuf::from("/code/sottomano")),
            ],
            started_at: at(minute),
            ended_at: at(minute),
        }
    }

    fn recorded(connection: &mut SqliteConnection, writes: &[SpanWrite]) {
        for write in writes {
            record_span(connection, write).unwrap();
        }
    }

    #[test]
    fn recording_a_span_again_keeps_its_latest_end_in_any_order() {
        let mut connection = migrated_in_memory_store();
        let presence = PresenceSpan {
            state: Presence::ScreenOff,
            started_at: at(0),
            ended_at: at(0),
        };
        recorded(
            &mut connection,
            &[
                SpanWrite::RecordWindowFocusSpan(focus_span(0)),
                SpanWrite::RecordWindowFocusSpan(FocusSpan {
                    ended_at: at(5),
                    ..focus_span(0)
                }),
                SpanWrite::RecordPresenceSpan(PresenceSpan {
                    ended_at: at(3),
                    ..presence.clone()
                }),
                SpanWrite::RecordPresenceSpan(presence.clone()),
            ],
        );

        let loaded = read_spans(&mut connection, at(-1)).unwrap();
        assert_eq!(
            loaded.window_focus_spans,
            vec![FocusSpan {
                ended_at: at(5),
                ..focus_span(0)
            }]
        );
        assert_eq!(
            loaded.presence_spans,
            vec![PresenceSpan {
                ended_at: at(3),
                ..presence
            }]
        );
    }

    #[test]
    fn spans_starting_within_the_same_second_stay_distinct() {
        let mut connection = migrated_in_memory_store();
        let first = focus_span(0);
        let second = FocusSpan {
            window: 43,
            started_at: at(0) + TimeDelta::milliseconds(300),
            ended_at: at(0) + TimeDelta::milliseconds(300),
            ..focus_span(0)
        };
        recorded(
            &mut connection,
            &[
                SpanWrite::RecordWindowFocusSpan(first.clone()),
                SpanWrite::RecordWindowFocusSpan(second.clone()),
            ],
        );
        let loaded = read_spans(&mut connection, at(-1)).unwrap();
        assert_eq!(loaded.window_focus_spans, vec![first, second]);
    }

    #[test]
    fn loading_skips_spans_that_ended_before_the_window() {
        let mut connection = migrated_in_memory_store();
        recorded(
            &mut connection,
            &[
                SpanWrite::RecordWindowFocusSpan(focus_span(-30)),
                SpanWrite::RecordWindowFocusSpan(focus_span(10)),
            ],
        );
        let loaded = read_spans(&mut connection, at(0)).unwrap();
        assert_eq!(loaded.window_focus_spans.len(), 1);
        assert_eq!(loaded.window_focus_spans[0].started_at, at(10));
    }

    #[test]
    fn forgetting_removes_old_spans() {
        let mut connection = migrated_in_memory_store();
        recorded(
            &mut connection,
            &[SpanWrite::RecordWindowFocusSpan(focus_span(-30))],
        );
        forget_before(&mut connection, at(0)).unwrap();
        assert_eq!(
            window_focus_spans::table
                .count()
                .get_result::<i64>(&mut connection)
                .unwrap(),
            0
        );
    }

    #[test]
    fn a_span_outside_a_repository_and_a_non_unicode_root_round_trip() {
        let mut connection = migrated_in_memory_store();
        let outside_repository = FocusSpan {
            units: vec![FocusUnit::App("kitty".to_owned())],
            ..focus_span(0)
        };
        let non_unicode_root = FocusSpan {
            units: vec![
                FocusUnit::App("kitty".to_owned()),
                FocusUnit::Project(PathBuf::from(OsString::from_vec(b"/code/caf\xe9".to_vec()))),
            ],
            ..focus_span(1)
        };
        recorded(
            &mut connection,
            &[
                SpanWrite::RecordWindowFocusSpan(outside_repository.clone()),
                SpanWrite::RecordWindowFocusSpan(non_unicode_root.clone()),
            ],
        );
        assert_eq!(
            read_spans(&mut connection, at(-1))
                .unwrap()
                .window_focus_spans,
            [outside_repository, non_unicode_root]
        );
    }
}
