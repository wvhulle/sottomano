use diesel::{
    AsChangeset, ExpressionMethods, QueryDsl, Queryable, RunQueryDsl, Selectable, SelectableHelper,
    SqliteConnection,
};
use sottomano_panel_nodes::edge_layer_behaviour::{
    EdgeLayerBehaviour, EdgeLayerBehaviours, EdgeRestingForm, WindowOverlap, stored_edge,
    stored_edge_name,
};
use sottomano_system_readings::sqlite_state_store::{
    StoreError, in_state_store, table_schema::edge_layers, with_state_store,
};
use sottomano_toml_config::screen_edges::Position;

#[derive(Queryable, Selectable)]
#[diesel(table_name = edge_layers)]
struct EdgeLayerRow {
    edge: String,
    #[diesel(embed)]
    behaviour: EdgeBehaviourColumns,
}

#[derive(Queryable, Selectable, AsChangeset)]
#[diesel(table_name = edge_layers)]
struct EdgeBehaviourColumns {
    resting_form: String,
    window_overlap: String,
}

impl TryFrom<EdgeBehaviourColumns> for EdgeLayerBehaviour {
    type Error = StoreError;

    fn try_from(columns: EdgeBehaviourColumns) -> Result<Self, Self::Error> {
        Ok(Self {
            resting_form: EdgeRestingForm::try_from(columns.resting_form)?,
            window_overlap: WindowOverlap::try_from(columns.window_overlap)?,
        })
    }
}

impl From<EdgeLayerBehaviour> for EdgeBehaviourColumns {
    fn from(behaviour: EdgeLayerBehaviour) -> Self {
        Self {
            resting_form: behaviour.resting_form.stored_name().to_owned(),
            window_overlap: behaviour.window_overlap.stored_name().to_owned(),
        }
    }
}

pub(super) async fn load() -> EdgeLayerBehaviours {
    with_state_store("edge layers: load failed", read_edge_layers)
        .await
        .unwrap_or_default()
}

pub(super) async fn save(
    position: Position,
    behaviour: EdgeLayerBehaviour,
) -> Result<(), StoreError> {
    in_state_store(move |connection| write_edge_layer(connection, position, behaviour)).await
}

fn read_edge_layers(connection: &mut SqliteConnection) -> Result<EdgeLayerBehaviours, StoreError> {
    edge_layers::table
        .select(EdgeLayerRow::as_select())
        .load(connection)?
        .into_iter()
        .try_fold(EdgeLayerBehaviours::default(), |mut behaviours, row| {
            *behaviours.edge_mut(stored_edge(row.edge)?) =
                EdgeLayerBehaviour::try_from(row.behaviour)?;
            Ok(behaviours)
        })
}

fn write_edge_layer(
    connection: &mut SqliteConnection,
    position: Position,
    behaviour: EdgeLayerBehaviour,
) -> Result<(), StoreError> {
    diesel::update(edge_layers::table.filter(edge_layers::edge.eq(stored_edge_name(position))))
        .set(EdgeBehaviourColumns::from(behaviour))
        .execute(connection)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use sottomano_system_readings::sqlite_state_store::migrated_in_memory_store;

    use super::*;

    #[test]
    fn fresh_store_shows_and_reserves_every_edge() {
        let mut connection = migrated_in_memory_store();
        assert_eq!(
            read_edge_layers(&mut connection).unwrap(),
            EdgeLayerBehaviours::default()
        );
    }

    #[test]
    fn each_edge_keeps_its_own_behaviour_across_a_reload() {
        let mut connection = migrated_in_memory_store();
        let compact_sidebar = EdgeLayerBehaviour {
            resting_form: EdgeRestingForm::Compact,
            window_overlap: WindowOverlap::Reserved,
        };
        let hidden_bottom = EdgeLayerBehaviour {
            resting_form: EdgeRestingForm::Hidden,
            window_overlap: WindowOverlap::Overlapped,
        };
        write_edge_layer(&mut connection, Position::Left, compact_sidebar).unwrap();
        write_edge_layer(&mut connection, Position::Bottom, hidden_bottom).unwrap();
        assert_eq!(
            read_edge_layers(&mut connection).unwrap(),
            EdgeLayerBehaviours {
                top: EdgeLayerBehaviour::default(),
                bottom: hidden_bottom,
                sidebar: compact_sidebar,
            }
        );
    }
}
