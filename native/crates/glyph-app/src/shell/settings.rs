use std::collections::BTreeSet;

use glyph_core::settings::default_sidebar_order;
use gpui::{App, Global};

use super::layout::LayoutSettings;
use crate::sidebar::SidebarItem;

#[derive(Clone, Debug, PartialEq)]
pub struct ShellSettings {
    pub layout: LayoutSettings,
    pub sidebar_order: Vec<SidebarItem>,
    pub sidebar_visible: BTreeSet<SidebarItem>,
    pub periods: EnabledPeriods,
    pub ai_enabled: bool,
    pub archive_enabled: bool,
    pub folio: bool,
    pub zen: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EnabledPeriods {
    pub week: bool,
    pub month: bool,
    pub quarter: bool,
}

impl Global for ShellSettings {}

impl Default for ShellSettings {
    fn default() -> Self {
        Self {
            layout: LayoutSettings::default(),
            sidebar_order: default_sidebar_order(),
            sidebar_visible: BTreeSet::new(),
            periods: EnabledPeriods::default(),
            ai_enabled: true,
            archive_enabled: true,
            folio: false,
            zen: false,
        }
    }
}

impl ShellSettings {
    pub fn get(cx: &App) -> &Self {
        cx.global::<Self>()
    }

    pub fn update(cx: &mut App, change: impl FnOnce(&mut Self)) {
        change(cx.global_mut::<Self>());
        cx.refresh_windows();
    }
}
