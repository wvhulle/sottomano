use diesel::{
    deserialize::{self, FromSql},
    serialize::{self, IsNull, Output, ToSql},
    sql_types::Text,
    sqlite::{Sqlite, SqliteValue},
};
use sottomano_system_readings::sqlite_state_store::UnknownStoredName;

use crate::hover_cards::hover_card_body::shown_hover_card::AlertWatch;

impl AlertWatch {
    #[must_use]
    pub const fn stored_name(self) -> &'static str {
        match self {
            AlertWatch::Watched => "watched",
            AlertWatch::Unwatched => "unwatched",
        }
    }
}

impl ToSql<Text, Sqlite> for AlertWatch {
    fn to_sql<'bytes>(&'bytes self, out: &mut Output<'bytes, '_, Sqlite>) -> serialize::Result {
        out.set_value(self.stored_name());
        Ok(IsNull::No)
    }
}

impl TryFrom<String> for AlertWatch {
    type Error = UnknownStoredName;

    fn try_from(stored: String) -> Result<Self, Self::Error> {
        match stored.as_str() {
            "watched" => Ok(AlertWatch::Watched),
            "unwatched" => Ok(AlertWatch::Unwatched),
            _ => Err(UnknownStoredName {
                column: "alert watch",
                stored,
            }),
        }
    }
}

impl FromSql<Text, Sqlite> for AlertWatch {
    fn from_sql(value: SqliteValue<'_, '_, '_>) -> deserialize::Result<Self> {
        Ok(Self::try_from(
            <String as FromSql<Text, Sqlite>>::from_sql(value)?,
        )?)
    }
}
