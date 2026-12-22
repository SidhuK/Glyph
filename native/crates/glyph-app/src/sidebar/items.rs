use gpui::SharedString;

use crate::{
    assets::IconName,
    commands::Command,
    shell::{EnabledPeriods, Section},
    t,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SidebarItem {
    Agent,
    NewNote,
    NewCanvas,
    Inbox,
    AllNotes,
    Databases,
    Tasks,
    Connections,
    Calendar,
    Search,
    QuickNote,
    Templates,
    GitSync,
    Archive,
    PeriodNotes,
}

impl SidebarItem {
    pub const ALL: [Self; 15] = [
        Self::Agent,
        Self::NewNote,
        Self::NewCanvas,
        Self::Inbox,
        Self::AllNotes,
        Self::Databases,
        Self::Tasks,
        Self::Connections,
        Self::Calendar,
        Self::Search,
        Self::QuickNote,
        Self::Templates,
        Self::GitSync,
        Self::Archive,
        Self::PeriodNotes,
    ];
    pub const VISIBLE_BY_DEFAULT: [Self; 5] = [
        Self::NewNote,
        Self::NewCanvas,
        Self::AllNotes,
        Self::Databases,
        Self::Connections,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Self::Agent => "agent",
            Self::NewNote => "newNote",
            Self::NewCanvas => "newCanvas",
            Self::Inbox => "inbox",
            Self::AllNotes => "allNotes",
            Self::Databases => "databases",
            Self::Tasks => "tasks",
            Self::Connections => "connections",
            Self::Calendar => "calendar",
            Self::Search => "search",
            Self::QuickNote => "quickNote",
            Self::Templates => "templates",
            Self::GitSync => "gitSync",
            Self::Archive => "archive",
            Self::PeriodNotes => "periodNotes",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|item| item.id() == id)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Target {
    Section(Section),
    Run(Command),
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct NavItem {
    pub icon: IconName,
    pub label: SharedString,
    pub target: Target,
}

fn section(icon: IconName, label: SharedString, section: Section) -> Vec<NavItem> {
    vec![NavItem {
        icon,
        label,
        target: Target::Section(section),
    }]
}

fn run(icon: IconName, label: SharedString, command: Command) -> Vec<NavItem> {
    vec![NavItem {
        icon,
        label,
        target: Target::Run(command),
    }]
}

pub(super) fn period_items(enabled: EnabledPeriods) -> Vec<NavItem> {
    let items = [
        (
            true,
            IconName::Calendar03Icon,
            t!("sidebar.dailyNote"),
            Command::OpenDailyNote,
        ),
        (
            enabled.week,
            IconName::Calendar02Icon,
            t!("sidebar.weeklyNote"),
            Command::OpenWeeklyNote,
        ),
        (
            enabled.month,
            IconName::Calendar01Icon,
            t!("sidebar.monthlyNote"),
            Command::OpenMonthlyNote,
        ),
        (
            enabled.quarter,
            IconName::Calendar04Icon,
            t!("sidebar.quarterlyNote"),
            Command::OpenQuarterlyNote,
        ),
    ];
    items
        .into_iter()
        .filter(|(enabled, ..)| *enabled)
        .flat_map(|(_, icon, label, command)| run(icon, label, command))
        .collect()
}

pub(super) fn nav_items(item: SidebarItem, periods: EnabledPeriods) -> Vec<NavItem> {
    match item {
        SidebarItem::Agent => section(IconName::AiBrain04Icon, t!("sidebar.agent"), Section::Agent),
        SidebarItem::Inbox => section(IconName::InboxIcon, t!("sidebar.inbox"), Section::Inbox),
        SidebarItem::AllNotes => section(
            IconName::Files02Icon,
            t!("sidebar.allNotes"),
            Section::AllNotes,
        ),
        SidebarItem::Databases => section(
            IconName::Database01Icon,
            t!("sidebar.collections"),
            Section::Databases,
        ),
        SidebarItem::Tasks => section(
            IconName::CheckmarkSquare02Icon,
            t!("sidebar.tasks"),
            Section::Tasks,
        ),
        SidebarItem::Connections => section(
            IconName::ChartRelationshipIcon,
            t!("sidebar.connections"),
            Section::Connections,
        ),
        SidebarItem::Archive => section(
            IconName::Archive03Icon,
            t!("sidebar.archive"),
            Section::Archive,
        ),
        SidebarItem::QuickNote => run(
            IconName::StickyNote03Icon,
            t!("sidebar.quickNote"),
            Command::OpenQuickNote,
        ),
        SidebarItem::Templates => run(
            IconName::Layout01Icon,
            t!("sidebar.templates"),
            Command::CreateFromTemplate,
        ),
        SidebarItem::GitSync => run(
            IconName::Refresh04Icon,
            t!("sidebar.gitSync"),
            Command::GitSyncNow,
        ),
        SidebarItem::PeriodNotes => period_items(periods),
        SidebarItem::NewNote
        | SidebarItem::NewCanvas
        | SidebarItem::Search
        | SidebarItem::Calendar => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_round_trip_and_periods_follow_settings() {
        for item in SidebarItem::ALL {
            assert_eq!(SidebarItem::from_id(item.id()), Some(item));
        }
        let periods = EnabledPeriods {
            month: true,
            ..EnabledPeriods::default()
        };
        assert_eq!(period_items(periods).len(), 2);
    }
}
