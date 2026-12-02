use std::path::Path;

use diesel::{
    BoolExpressionMethods, Connection, ExpressionMethods, JoinOnDsl, NullableExpressionMethods,
    OptionalExtension, QueryDsl, QueryResult, Queryable, RunQueryDsl, SqliteConnection,
    TextExpressionMethods, allow_tables_to_appear_in_same_query, table,
};
use reqwest::Url;

const HISTORY_MATCH_LIMIT: i64 = 32;

table! {
    moz_places (id) {
        id -> BigInt,
        url -> Text,
        title -> Nullable<Text>,
        last_visit_date -> Nullable<BigInt>,
    }
}

table! {
    moz_pages_w_icons (id) {
        id -> BigInt,
        page_url -> Text,
    }
}

table! {
    moz_icons_to_pages (page_id, icon_id) {
        page_id -> BigInt,
        icon_id -> BigInt,
    }
}

table! {
    moz_icons (id) {
        id -> BigInt,
        icon_url -> Text,
        width -> BigInt,
        root -> BigInt,
        data -> Nullable<Binary>,
    }
}

allow_tables_to_appear_in_same_query!(moz_pages_w_icons, moz_icons_to_pages, moz_icons);

#[derive(Queryable)]
pub(super) struct HistoryPage {
    pub(super) url: String,
    pub(super) title: String,
}

pub(super) fn open_read_only(database_file: &Path) -> Option<SqliteConnection> {
    let Ok(mut database_url) = Url::from_file_path(database_file) else {
        tracing::debug!(path = %database_file.display(), "favicons: relative database path");
        return None;
    };
    database_url.set_query(Some("mode=ro"));
    SqliteConnection::establish(database_url.as_str())
        .inspect_err(|error| {
            tracing::debug!(
                path = %database_file.display(),
                error = %error,
                "favicons: cannot open database"
            );
        })
        .ok()
}

pub(super) fn history_pages_titled(
    places: &mut SqliteConnection,
    title: &str,
) -> QueryResult<Vec<HistoryPage>> {
    moz_places::table
        .filter(
            moz_places::title
                .assume_not_null()
                .eq(title)
                .or(moz_places::title.assume_not_null().like("(%").and(
                    moz_places::title
                        .assume_not_null()
                        .like(format!("%{title}")),
                )),
        )
        .filter(moz_places::title.is_not_null())
        .order(moz_places::last_visit_date.desc())
        .limit(HISTORY_MATCH_LIMIT)
        .select((moz_places::url, moz_places::title.assume_not_null()))
        .load(places)
}

pub(super) fn page_icon(
    favicons: &mut SqliteConnection,
    page_url: &str,
) -> QueryResult<Option<Vec<u8>>> {
    moz_pages_w_icons::table
        .inner_join(
            moz_icons_to_pages::table.on(moz_icons_to_pages::page_id.eq(moz_pages_w_icons::id)),
        )
        .inner_join(moz_icons::table.on(moz_icons::id.eq(moz_icons_to_pages::icon_id)))
        .filter(moz_pages_w_icons::page_url.eq(page_url))
        .filter(moz_icons::data.is_not_null())
        .order(moz_icons::width.desc())
        .select(moz_icons::data.assume_not_null())
        .first(favicons)
        .optional()
}

pub(super) fn origin_icon(
    favicons: &mut SqliteConnection,
    origin: &str,
) -> QueryResult<Option<Vec<u8>>> {
    moz_pages_w_icons::table
        .inner_join(
            moz_icons_to_pages::table.on(moz_icons_to_pages::page_id.eq(moz_pages_w_icons::id)),
        )
        .inner_join(moz_icons::table.on(moz_icons::id.eq(moz_icons_to_pages::icon_id)))
        .filter(moz_pages_w_icons::page_url.like(format!("{origin}%")))
        .filter(moz_icons::data.is_not_null())
        .order(moz_icons::width.desc())
        .select(moz_icons::data.assume_not_null())
        .first(favicons)
        .optional()
}

pub(super) fn root_icon(
    favicons: &mut SqliteConnection,
    origin: &str,
) -> QueryResult<Option<Vec<u8>>> {
    moz_icons::table
        .filter(moz_icons::root.eq(1))
        .filter(moz_icons::icon_url.eq(format!("{origin}/favicon.ico")))
        .filter(moz_icons::data.is_not_null())
        .order(moz_icons::width.desc())
        .select(moz_icons::data.assume_not_null())
        .first(favicons)
        .optional()
}
