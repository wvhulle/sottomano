use corredo::popovers::{
    NestedMenuLayout, NestedMenuOpenTrigger, NestedMenuPresentation, OpenGroupLimit,
    SubmenuConnector,
};
use diesel::{
    AsChangeset, QueryDsl, Queryable, RunQueryDsl, Selectable, SelectableHelper, SqliteConnection,
};
use sottomano_db_migrations::table_schema::appearance_settings;
use sottomano_system_readings::sqlite_state_store::{StoreError, in_state_store, with_state_store};

const fn submenu_connector_name(submenu_connector: SubmenuConnector) -> &'static str {
    match submenu_connector {
        SubmenuConnector::Hidden => "hidden",
        SubmenuConnector::Shown => "shown",
    }
}

const fn layout_name(layout: NestedMenuLayout) -> &'static str {
    match layout {
        NestedMenuLayout::Cascading => "cascading",
        NestedMenuLayout::Accordion => "accordion",
    }
}

const fn open_trigger_name(trigger: NestedMenuOpenTrigger) -> &'static str {
    match trigger {
        NestedMenuOpenTrigger::Hover => "hover",
        NestedMenuOpenTrigger::Press => "press",
    }
}

const fn open_limit_name(limit: OpenGroupLimit) -> &'static str {
    match limit {
        OpenGroupLimit::One => "one",
        OpenGroupLimit::Several => "several",
    }
}

#[derive(Queryable, Selectable)]
#[diesel(table_name = appearance_settings)]
struct StoredPresentation {
    menu_layout: String,
    menu_reveal_trigger: String,
    menu_open_limit: String,
    submenu_connector: String,
}

#[derive(AsChangeset)]
#[diesel(table_name = appearance_settings)]
struct PresentationChange {
    menu_layout: &'static str,
    menu_reveal_trigger: &'static str,
    menu_open_limit: &'static str,
    submenu_connector: &'static str,
}

impl From<StoredPresentation> for NestedMenuPresentation {
    fn from(stored: StoredPresentation) -> Self {
        Self {
            layout: match stored.menu_layout.as_str() {
                "accordion" => NestedMenuLayout::Accordion,
                _ => NestedMenuLayout::Cascading,
            },
            open_trigger: match stored.menu_reveal_trigger.as_str() {
                "press" => NestedMenuOpenTrigger::Press,
                _ => NestedMenuOpenTrigger::Hover,
            },
            accordion_open_limit: match stored.menu_open_limit.as_str() {
                "one" => OpenGroupLimit::One,
                _ => OpenGroupLimit::Several,
            },
            submenu_connector: match stored.submenu_connector.as_str() {
                "shown" => SubmenuConnector::Shown,
                _ => SubmenuConnector::Hidden,
            },
        }
    }
}

pub async fn load() -> NestedMenuPresentation {
    with_state_store("group menu presentation: load failed", read_presentation)
        .await
        .unwrap_or_default()
}

pub async fn save(presentation: NestedMenuPresentation) -> Result<(), StoreError> {
    in_state_store(move |connection| write_presentation(connection, presentation)).await
}

fn read_presentation(
    connection: &mut SqliteConnection,
) -> Result<NestedMenuPresentation, StoreError> {
    Ok(appearance_settings::table
        .select(StoredPresentation::as_select())
        .first(connection)?
        .into())
}

fn write_presentation(
    connection: &mut SqliteConnection,
    presentation: NestedMenuPresentation,
) -> Result<(), StoreError> {
    diesel::update(appearance_settings::table)
        .set(PresentationChange {
            menu_layout: layout_name(presentation.layout),
            menu_reveal_trigger: open_trigger_name(presentation.open_trigger),
            menu_open_limit: open_limit_name(presentation.accordion_open_limit),
            submenu_connector: submenu_connector_name(presentation.submenu_connector),
        })
        .execute(connection)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use corredo::popovers::{
        NestedMenuLayout, NestedMenuOpenTrigger, NestedMenuPresentation, OpenGroupLimit,
        SubmenuConnector,
    };
    use sottomano_system_readings::sqlite_state_store::migrated_in_memory_store;

    use super::{read_presentation, write_presentation};

    #[test]
    fn an_unwritten_presentation_keeps_its_default() {
        let mut connection = migrated_in_memory_store();
        assert_eq!(
            read_presentation(&mut connection).unwrap(),
            NestedMenuPresentation::default()
        );
    }

    #[test]
    fn every_choice_round_trips() {
        let mut connection = migrated_in_memory_store();
        let chosen = NestedMenuPresentation {
            layout: NestedMenuLayout::Accordion,
            open_trigger: NestedMenuOpenTrigger::Press,
            accordion_open_limit: OpenGroupLimit::One,
            submenu_connector: SubmenuConnector::Shown,
        };
        write_presentation(&mut connection, chosen).unwrap();
        assert_eq!(read_presentation(&mut connection).unwrap(), chosen);
        write_presentation(&mut connection, NestedMenuPresentation::default()).unwrap();
        assert_eq!(
            read_presentation(&mut connection).unwrap(),
            NestedMenuPresentation::default()
        );
    }
}
