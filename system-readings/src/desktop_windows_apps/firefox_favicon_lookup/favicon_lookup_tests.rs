use std::{env, fs, process};

use diesel::{Connection, SqliteConnection, connection::SimpleConnection};

use super::{FaviconKind, ProfileDatabaseCopies, classify, resolve_in_copies};

#[test]
fn sniffs_svg_past_bom_and_whitespace() {
    for blob in [
        b"<svg xmlns=...".as_slice(),
        b"<?xml version=\"1.0\"?><svg/>",
        b"<!-- comment --><svg/>",
        b"\n<svg/>",
        &[0xEF, 0xBB, 0xBF, b'<', b's', b'v', b'g'],
        &[0xEF, 0xBB, 0xBF, b'\n', b'<'],
        &[0x1f, 0x8b, 0x08],
    ] {
        assert_eq!(classify(blob), FaviconKind::Svg);
    }
}

#[test]
fn sniffs_raster() {
    assert_eq!(classify(&[0x89, 0x50, 0x4E, 0x47]), FaviconKind::Raster);
    assert_eq!(
        classify(&[0x00, 0x00, 0x01, 0x00, 0x10]),
        FaviconKind::Raster
    );
}

#[test]
fn favicons_are_read_from_copies_whose_wal_is_not_merged() {
    let live_profile = env::temp_dir().join(format!("sottomano favicons {}", process::id()));
    let copied_profile = live_profile.join("copies");
    fs::create_dir_all(&copied_profile).unwrap();
    let live_connections: Vec<_> = [
        (
            "places.sqlite",
            [
                "PRAGMA journal_mode = WAL",
                "PRAGMA wal_autocheckpoint = 0",
                "CREATE TABLE moz_places (id INTEGER PRIMARY KEY, url TEXT, title TEXT, \
                 last_visit_date INTEGER)",
                "INSERT INTO moz_places VALUES (1, 'https://example.org/inbox', '(3) Inbox', 5)",
                "INSERT INTO moz_places VALUES (2, 'https://example.org/untitled', NULL, 6)",
                "INSERT INTO moz_places VALUES (3, 'https://other.org/page', 'Elsewhere', 7)",
            ]
            .as_slice(),
        ),
        (
            "favicons.sqlite",
            [
                "PRAGMA journal_mode = WAL",
                "PRAGMA wal_autocheckpoint = 0",
                "CREATE TABLE moz_pages_w_icons (id INTEGER PRIMARY KEY, page_url TEXT)",
                "CREATE TABLE moz_icons_to_pages (page_id INTEGER, icon_id INTEGER)",
                "CREATE TABLE moz_icons (id INTEGER PRIMARY KEY, icon_url TEXT, width INTEGER, \
                 root INTEGER, data BLOB)",
                "INSERT INTO moz_pages_w_icons VALUES (1, 'https://example.org/inbox')",
                "INSERT INTO moz_icons_to_pages VALUES (1, 1), (1, 2), (1, 3)",
                "INSERT INTO moz_icons VALUES (1, 'a', 16, 0, x'01'), (2, 'b', 32, 0, x'02')",
                "INSERT INTO moz_icons VALUES (3, 'c', 64, 0, NULL)",
                "INSERT INTO moz_icons VALUES (4, 'https://other.org/favicon.ico', 16, 1, x'03')",
            ]
            .as_slice(),
        ),
    ]
    .into_iter()
    .map(|(name, statements)| {
        let live_database = live_profile.join(name);
        let mut connection = SqliteConnection::establish(live_database.to_str().unwrap()).unwrap();
        connection.batch_execute(&statements.join(";")).unwrap();
        let wal_name = format!("{name}-wal");
        assert!(fs::metadata(live_profile.join(&wal_name)).unwrap().len() > 0);
        fs::copy(&live_database, copied_profile.join(name)).unwrap();
        fs::copy(live_profile.join(&wal_name), copied_profile.join(&wal_name)).unwrap();
        connection
    })
    .collect();
    let database_copies = ProfileDatabaseCopies {
        places: copied_profile.join("places.sqlite"),
        favicons: copied_profile.join("favicons.sqlite"),
    };
    let resolved = resolve_in_copies(
        &database_copies,
        vec![
            "Inbox".to_owned(),
            "Elsewhere".to_owned(),
            "Nowhere".to_owned(),
        ],
    )
    .unwrap();
    assert_eq!(resolved.len(), 2);
    assert_eq!(resolved["Inbox"].bytes, [2]);
    assert_eq!(resolved["Elsewhere"].bytes, [3]);
    drop(live_connections);
    fs::remove_dir_all(live_profile).unwrap();
}
