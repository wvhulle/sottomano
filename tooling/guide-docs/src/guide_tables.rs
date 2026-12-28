use std::fmt::{self, Display, Formatter};

use corredo::press_actions::{MouseGesture, PressAction};
use sottomano_panel_nodes::group_indicators::node_tree::{
    ListedGroup, ListedIndicator, ListedMenu,
};
use sottomano_surfaces::menu_handles::zone_menu_keys::PanelMenuKey;

fn unique_texts<'text>(texts: impl IntoIterator<Item = &'text str>) -> Vec<&'text str> {
    texts.into_iter().fold(Vec::new(), |mut unique, text| {
        if !unique.contains(&text) {
            unique.push(text);
        }
        unique
    })
}

const fn gesture_prefix(gesture: MouseGesture) -> &'static str {
    match gesture {
        MouseGesture::LeftClick => "",
        MouseGesture::MiddleClick => "middle-click: ",
        MouseGesture::RightClick => "right-click: ",
        MouseGesture::Scroll => "scroll: ",
    }
}

fn press_cell(press_actions: &[PressAction]) -> String {
    [
        MouseGesture::LeftClick,
        MouseGesture::MiddleClick,
        MouseGesture::RightClick,
        MouseGesture::Scroll,
    ]
    .into_iter()
    .filter_map(|gesture| {
        let texts = unique_texts(
            press_actions
                .iter()
                .filter(|press| press.gesture == gesture)
                .map(|press| press.does.as_ref()),
        );
        (!texts.is_empty()).then(|| format!("{}{}", gesture_prefix(gesture), texts.join(" / ")))
    })
    .collect::<Vec<_>>()
    .join("; ")
}

fn table_row(cells: &[&str]) -> String {
    let cells: Vec<String> = cells.iter().map(|cell| cell.replace('|', "\\|")).collect();
    format!("| {} |", cells.join(" | "))
}

fn indicator_row(indicator: &ListedIndicator) -> String {
    table_row(&[
        &indicator.title,
        &press_cell(&indicator.press_actions),
        &unique_texts(indicator.section_titles.iter().copied()).join(", "),
    ])
}

pub struct GroupTable<'group> {
    pub group: &'group ListedGroup,
}

impl Display for GroupTable<'_> {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("| Indicator | Press | Popup |\n|---|---|---|")?;
        self.group
            .indicators
            .iter()
            .try_for_each(|indicator| write!(formatter, "\n{}", indicator_row(indicator)))
    }
}

struct PanelPlace {
    panel: &'static str,
    zone: &'static str,
}

impl From<PanelMenuKey> for PanelPlace {
    fn from(menu_key: PanelMenuKey) -> Self {
        match menu_key {
            PanelMenuKey::TopStart(_) | PanelMenuKey::WindowMenuBar => PanelPlace {
                panel: "top",
                zone: "left",
            },
            PanelMenuKey::TopCenter(_) => PanelPlace {
                panel: "top",
                zone: "middle",
            },
            PanelMenuKey::TopEnd(_) => PanelPlace {
                panel: "top",
                zone: "right",
            },
            PanelMenuKey::BottomStart(_) => PanelPlace {
                panel: "bottom",
                zone: "left",
            },
            PanelMenuKey::BottomEnd(_) => PanelPlace {
                panel: "bottom",
                zone: "right",
            },
        }
    }
}

pub fn menu_page_name(menu: &ListedMenu) -> String {
    format!("{}.md", menu.topic.title().to_lowercase())
}

fn menu_row(menu: &ListedMenu) -> String {
    let place = PanelPlace::from(menu.key);
    let group_titles: Vec<&str> = menu
        .groups
        .iter()
        .map(|group| group.title.as_str())
        .collect();
    table_row(&[
        &format!("[{}]({})", menu.topic.title(), menu_page_name(menu)),
        place.panel,
        place.zone,
        &group_titles.join(", "),
    ])
}

pub struct MenusTable<'menus> {
    pub menus: &'menus [ListedMenu],
}

impl Display for MenusTable<'_> {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("| Menu | Panel | Zone | Groups |\n|---|---|---|---|")?;
        self.menus
            .iter()
            .try_for_each(|menu| write!(formatter, "\n{}", menu_row(menu)))
    }
}
