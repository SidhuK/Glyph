mod accept;
mod choices;
mod keys;
mod render;
mod row;
mod slash;
mod submenu;
mod trigger;

use gpui::{AppContext as _, Context, ScrollHandle, Subscription, Task, Window};
use markraft_core::projection::Line;

use super::{NoteEditor, note::Format, text::markdown};
use crate::{t, theme::ActiveTheme as _, ui::report_error};

pub use choices::Choice;
pub use slash::TaskField;
use slash::{SlashEntry, slash_entries};
use submenu::Submenu;
use trigger::{Place, Trigger, TriggerKind, trigger_in};

pub struct SuggestMenu {
    trigger: Trigger,
    from: usize,
    to: usize,
    choices: Vec<Choice>,
    selected: usize,
    submenu: Option<Submenu>,
    hovered: Option<usize>,
    switching: Option<Task<()>>,
    loading: Option<Task<()>>,
    scroll: ScrollHandle,
    _keys: Subscription,
}

#[cfg(test)]
impl SuggestMenu {
    pub(super) fn choices(&self) -> &[Choice] {
        &self.choices
    }
}

struct Found {
    trigger: Trigger,
    from: usize,
    to: usize,
}

fn text_before(line: &Line, text: &str, head: usize) -> Option<String> {
    let offset = line.pos_to_offset(head)?;
    Some(text.chars().take(offset).collect())
}

impl NoteEditor {
    fn trigger_at_caret(&self, format: &Format, cx: &Context<Self>) -> Option<Found> {
        let view = self.view.as_ref()?.read(cx);
        if !self.can_edit() || format.code || format.code_block || view.is_composing() {
            return None;
        }
        let state = view.state();
        if !state.selection().is_cursor() {
            return None;
        }
        let head = view.head();
        let projection = view.projection();
        let index = projection.line_at(head)?;
        let line = projection.line(index)?;
        let before = text_before(line, projection.line_text(index)?, head)?;
        let place = Place {
            raw: self.mode.is_raw(),
            paragraph: format.paragraph,
            people: self.settings.people_mentions,
        };
        let trigger = trigger_in(&before, place)?;
        let from = line.offset_to_pos(trigger.start)?;
        Some(Found {
            trigger,
            from,
            to: head,
        })
    }

    pub(super) fn suggest(&mut self, typed: bool, window: &mut Window, cx: &mut Context<Self>) {
        let format = if self.mode.is_raw() {
            Format::default()
        } else {
            self.active_format(cx)
        };
        let found = self.trigger_at_caret(&format, cx);
        let place = found.as_ref().map(|found| found.from);
        self.dismissed = self.dismissed.filter(|from| Some(*from) == place);
        if self.dismissed.is_some() {
            return;
        }
        let Some(found) = found.filter(|_| typed || self.menu.is_some()) else {
            self.close_menu(cx);
            return;
        };
        let same = |menu: &SuggestMenu| {
            menu.trigger == found.trigger && menu.from == found.from && menu.to == found.to
        };
        if self.menu.as_ref().is_some_and(same) {
            return;
        }
        let follows = self
            .menu
            .as_ref()
            .is_some_and(|menu| menu.from == found.from && menu.trigger.kind == found.trigger.kind);
        let keys = (!follows).then(|| self.menu_keys(window, cx));
        match (&mut self.menu, keys) {
            (Some(menu), None) => {
                menu.trigger = found.trigger;
                menu.to = found.to;
                menu.submenu = None;
                menu.hovered = None;
            }
            (menu, Some(keys)) => {
                *menu = Some(SuggestMenu {
                    trigger: found.trigger,
                    from: found.from,
                    to: found.to,
                    choices: Vec::new(),
                    selected: 0,
                    submenu: None,
                    hovered: None,
                    switching: None,
                    loading: None,
                    scroll: ScrollHandle::new(),
                    _keys: keys,
                });
            }
            (None, None) => return,
        }
        self.load_choices(&format, window, cx);
        cx.notify();
    }

    fn load_choices(&mut self, format: &Format, window: &mut Window, cx: &mut Context<Self>) {
        let space = self.space(cx);
        let Some(menu) = &mut self.menu else {
            return;
        };
        match menu.trigger.kind {
            TriggerKind::Slash => {
                let theme = cx.theme();
                let query = &menu.trigger.query;
                let entries = slash_entries(query, format.tasks, space.is_some(), theme);
                menu.show(entries.into_iter().map(Choice::Slash).collect());
            }
            TriggerKind::Latex => {
                let snippet = |label: &'static str, detail, display| Choice::Snippet {
                    label: label.into(),
                    detail,
                    display,
                };
                menu.show(vec![
                    snippet("/latex inline", t!("editor:slash.mathInline.title"), false),
                    snippet("/latex display", t!("editor:slash.mathDisplay.title"), true),
                ]);
            }
            _ => {
                let Some(space) = space else {
                    return;
                };
                let trigger = menu.trigger.clone();
                let load =
                    cx.background_spawn(async move { choices::from_space(&space, &trigger) });
                menu.loading = Some(cx.spawn_in(window, async move |note, cx| {
                    let found = load.await;
                    note.update_in(cx, |note, window, cx| {
                        match found {
                            Ok(found) => {
                                if let Some(menu) = &mut note.menu {
                                    menu.show(found);
                                }
                            }
                            Err(error) => {
                                note.close_menu(cx);
                                report_error(t!("editor:note.suggestFailed"), &error, window, cx);
                            }
                        }
                        cx.notify();
                    })
                    .ok();
                }));
            }
        }
    }

    pub(super) fn close_menu(&mut self, cx: &mut Context<Self>) {
        if self.menu.take().is_some() {
            cx.notify();
        }
    }

    fn dismiss_menu(&mut self, cx: &mut Context<Self>) {
        self.dismissed = self.menu.as_ref().map(|menu| menu.from);
        self.close_menu(cx);
    }

    pub fn is_in_task(&self, cx: &gpui::App) -> bool {
        markdown::types().task_item.is_some() && self.active_format(cx).tasks
    }
}

impl SuggestMenu {
    fn show(&mut self, choices: Vec<Choice>) {
        self.choices = choices;
        self.selected = 0;
        self.submenu = None;
        self.scroll.scroll_to_item(0);
    }

    fn step(&mut self, forward: bool) {
        let count = self.choices.len();
        if count == 0 {
            return;
        }
        let by = if forward { 1 } else { count - 1 };
        self.selected = (self.selected + by) % count;
        self.scroll.scroll_to_item(self.selected);
        self.submenu = None;
    }

    fn is_shown(&self) -> bool {
        !self.choices.is_empty()
    }

    fn footer(&self) -> Option<Footer> {
        match self.trigger.kind {
            TriggerKind::WikiLink { .. } => Some(Footer::Links),
            TriggerKind::Tag => Some(Footer::Tags),
            _ => None,
        }
    }

    fn is_slash(&self) -> bool {
        self.trigger.kind == TriggerKind::Slash
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Footer {
    Links,
    Tags,
}

impl Choice {
    fn starts_section(&self) -> bool {
        matches!(self, Self::Slash(entry) if entry.starts_section())
    }

    fn opens_group(&self) -> bool {
        matches!(self, Self::Slash(SlashEntry::Group { .. }))
    }
}
