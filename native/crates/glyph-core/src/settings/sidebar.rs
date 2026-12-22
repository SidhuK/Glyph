use serde::ser::SerializeMap;
use serde::{Serialize, Serializer};
use serde_json::Value;

use super::options::{SidebarCalendarDayClick, SidebarCalendarLayout};
use crate::string_enum::string_enum;

string_enum! {
    pub enum SidebarItem {
        Agent => "agent",
        NewNote => "newNote",
        NewCanvas => "newCanvas",
        Inbox => "inbox",
        AllNotes => "allNotes",
        Archive => "archive",
        Databases => "databases",
        Tasks => "tasks",
        Connections => "connections",
        Calendar => "calendar",
        Search => "search",
        PeriodNotes => "periodNotes",
        QuickNote => "quickNote",
        Templates => "templates",
        GitSync => "gitSync",
    }
}

pub const DEFAULT_SIDEBAR_ORDER: [SidebarItem; 15] = [
    SidebarItem::Agent,
    SidebarItem::NewNote,
    SidebarItem::NewCanvas,
    SidebarItem::Inbox,
    SidebarItem::AllNotes,
    SidebarItem::Databases,
    SidebarItem::Tasks,
    SidebarItem::Connections,
    SidebarItem::Calendar,
    SidebarItem::Search,
    SidebarItem::QuickNote,
    SidebarItem::Templates,
    SidebarItem::GitSync,
    SidebarItem::Archive,
    SidebarItem::PeriodNotes,
];

const VISIBLE_BY_DEFAULT: [SidebarItem; 5] = [
    SidebarItem::NewNote,
    SidebarItem::NewCanvas,
    SidebarItem::AllNotes,
    SidebarItem::Databases,
    SidebarItem::Connections,
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SidebarVisibility(Vec<SidebarItem>);

impl Default for SidebarVisibility {
    fn default() -> Self {
        Self(VISIBLE_BY_DEFAULT.to_vec())
    }
}

impl SidebarVisibility {
    pub fn is_visible(&self, item: SidebarItem) -> bool {
        self.0.contains(&item)
    }

    pub fn set(&mut self, item: SidebarItem, visible: bool) {
        self.0.retain(|shown| *shown != item);
        if visible {
            self.0.push(item);
            self.0.sort();
        }
    }

    pub(crate) fn from_value(value: &Value) -> Option<Self> {
        let record = value.as_object()?;
        let mut visibility = Self::default();
        for item in SidebarItem::ALL {
            if let Some(visible) = record.get(item.as_str()).and_then(Value::as_bool) {
                visibility.set(*item, visible);
            }
        }
        Some(visibility)
    }
}

impl Serialize for SidebarVisibility {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(SidebarItem::ALL.len()))?;
        for item in SidebarItem::ALL {
            map.serialize_entry(item.as_str(), &self.is_visible(*item))?;
        }
        map.end()
    }
}

pub fn default_sidebar_order() -> Vec<SidebarItem> {
    DEFAULT_SIDEBAR_ORDER.to_vec()
}

pub(crate) fn sidebar_order_from_value(value: &Value) -> Option<Vec<SidebarItem>> {
    let stored = value
        .as_array()?
        .iter()
        .filter_map(Value::as_str)
        .filter_map(SidebarItem::parse);
    let mut order = Vec::with_capacity(DEFAULT_SIDEBAR_ORDER.len());
    for item in stored.chain(DEFAULT_SIDEBAR_ORDER) {
        if !order.contains(&item) {
            order.push(item);
        }
    }
    Some(order)
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SidebarCalendarSettings {
    pub layout: SidebarCalendarLayout,
    pub show_day_summary: bool,
    pub day_click: SidebarCalendarDayClick,
    pub collapsed: bool,
}

impl Default for SidebarCalendarSettings {
    fn default() -> Self {
        Self {
            layout: SidebarCalendarLayout::default(),
            show_day_summary: true,
            day_click: SidebarCalendarDayClick::default(),
            collapsed: false,
        }
    }
}

impl SidebarCalendarSettings {
    pub(crate) fn from_value(value: &Value) -> Option<Self> {
        let record = value.as_object()?;
        let defaults = Self::default();
        let text = |key: &str| record.get(key).and_then(Value::as_str);
        let flag = |key: &str| record.get(key).and_then(Value::as_bool);
        Some(Self {
            layout: text("layout")
                .and_then(SidebarCalendarLayout::parse)
                .unwrap_or(defaults.layout),
            show_day_summary: flag("showDaySummary").unwrap_or(defaults.show_day_summary),
            day_click: text("dayClick")
                .and_then(SidebarCalendarDayClick::parse)
                .unwrap_or(defaults.day_click),
            collapsed: flag("collapsed").unwrap_or(defaults.collapsed),
        })
    }
}
