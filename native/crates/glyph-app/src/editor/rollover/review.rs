use std::rc::Rc;

use glyph_core::api::RolloverCandidate;
use gpui::{
    AppContext as _, Context, FontWeight, IntoElement, Render, SharedString, Window, div,
    prelude::*, px, rems,
};
use gpui_component::WindowExt as _;

use super::{Target, moving::by_day};
use crate::{
    t,
    theme::ActiveTheme as _,
    ui::{Button, ButtonVariant, DialogSpec},
};

type Days = Vec<(String, Vec<RolloverCandidate>)>;
type Chosen = Rc<dyn Fn(Vec<RolloverCandidate>, Target, &mut Window, &mut gpui::App)>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    Day(usize),
    Item(usize, usize),
    Destination,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Answer {
    TakeAll,
    OneByOne,
    Skip,
    Take,
}

struct Choices {
    days: Days,
    step: Step,
    taken: Vec<RolloverCandidate>,
}

impl Choices {
    fn next_day(&self, day: usize) -> Step {
        match day + 1 < self.days.len() {
            true => Step::Day(day + 1),
            false => Step::Destination,
        }
    }

    fn answer(&mut self, answer: Answer) {
        self.step = match (self.step, answer) {
            (Step::Day(day), Answer::TakeAll) => {
                self.taken.extend(self.days[day].1.iter().cloned());
                self.next_day(day)
            }
            (Step::Day(day), Answer::OneByOne) => Step::Item(day, 0),
            (Step::Day(day), _) => self.next_day(day),
            (Step::Item(day, item), answer) => {
                let group = &self.days[day].1;
                if answer == Answer::Take {
                    self.taken.push(group[item].clone());
                }
                match item + 1 < group.len() {
                    true => Step::Item(day, item + 1),
                    false => self.next_day(day),
                }
            }
            (Step::Destination, _) => Step::Destination,
        };
    }

    fn is_over(&self) -> bool {
        self.step == Step::Destination && self.taken.is_empty()
    }
}

struct Review {
    choices: Choices,
    chosen: Chosen,
}

impl Review {
    fn answer(&mut self, answer: Answer, window: &mut Window, cx: &mut Context<Self>) {
        self.choices.answer(answer);
        if self.choices.is_over() {
            window.close_dialog(cx);
        }
        cx.notify();
    }

    fn title(&self) -> SharedString {
        let date = |day: usize| self.choices.days[day].0.clone();
        match self.choices.step {
            Step::Day(day) => t!("editor:rollover.reviewGroupTitle", date = date(day)),
            Step::Item(day, _) => t!("editor:rollover.reviewItemTitle", date = date(day)),
            Step::Destination => t!("editor:rollover.chooseDestination"),
        }
    }

    fn description(&self) -> SharedString {
        match self.choices.step {
            Step::Day(day) => {
                let count = self.choices.days[day].1.len();
                t!("editor:rollover.reviewGroupDescription", count = count)
            }
            Step::Item(day, item) => self.choices.days[day].1[item].text.clone().into(),
            Step::Destination => {
                let count = self.choices.taken.len();
                t!(
                    "editor:rollover.chooseDestinationDescription",
                    count = count
                )
            }
        }
    }

    fn nested(&self) -> Option<SharedString> {
        let Step::Item(day, item) = self.choices.step else {
            return None;
        };
        let candidate = &self.choices.days[day].1[item];
        (candidate.nested_count > 0).then(|| {
            let nested = t!(
                "editor:rollover.nestedCount",
                count = candidate.nested_count
            );
            let open = candidate.unfinished_nested_count;
            let unfinished = t!("editor:rollover.unfinishedCount", count = open);
            t!(
                "editor:rollover.nestedSummary",
                nested = nested,
                unfinished = unfinished
            )
        })
    }

    fn button(
        &self,
        label: SharedString,
        answer: Answer,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let variant = match answer {
            Answer::TakeAll | Answer::Take => ButtonVariant::Primary,
            _ => ButtonVariant::Outline,
        };
        Button::new(("rollover-answer", answer as usize), label)
            .variant(variant)
            .on_click(cx.listener(move |review, _, window, cx| review.answer(answer, window, cx)))
    }

    fn target(&self, target: Target, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let variant = match target {
            Target::Today => ButtonVariant::Primary,
            Target::Tomorrow => ButtonVariant::Outline,
        };
        Button::new(("rollover-target", target as usize), target.label())
            .variant(variant)
            .on_click(cx.listener(move |review, _, window, cx| {
                let taken = std::mem::take(&mut review.choices.taken);
                window.close_dialog(cx);
                (review.chosen)(taken, target, window, cx);
            }))
    }
}

impl Render for Review {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let footer = div().flex().flex_wrap().justify_end().gap(px(8.));
        let footer = match self.choices.step {
            Step::Day(_) => footer
                .child(self.button(t!("editor:rollover.skip"), Answer::Skip, cx))
                .child(self.button(
                    t!("editor:rollover.reviewIndividually"),
                    Answer::OneByOne,
                    cx,
                ))
                .child(self.button(t!("editor:rollover.selectAll"), Answer::TakeAll, cx)),
            Step::Item(..) => footer
                .child(
                    Button::new("cancel-review", t!("editor:rollover.cancelReview"))
                        .variant(ButtonVariant::Outline)
                        .on_click(|_, window, cx| window.close_dialog(cx)),
                )
                .child(self.button(t!("editor:rollover.skip"), Answer::Skip, cx))
                .child(self.button(t!("editor:rollover.select"), Answer::Take, cx)),
            Step::Destination => footer
                .child(
                    Button::new("cancel-review", t!("editor:rollover.cancel"))
                        .variant(ButtonVariant::Outline)
                        .on_click(|_, window, cx| window.close_dialog(cx)),
                )
                .child(self.target(Target::Tomorrow, cx))
                .child(self.target(Target::Today, cx)),
        };
        div()
            .flex()
            .flex_col()
            .gap(rems(0.5))
            .child(
                div()
                    .pr(rems(1.5))
                    .text_size(rems(1.125))
                    .line_height(rems(1.25))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(self.title()),
            )
            .child(
                div()
                    .text_size(theme.scale.text.sm)
                    .text_color(theme.colors.text_secondary)
                    .child(self.description())
                    .children(self.nested().map(|nested| div().mt(px(8.)).child(nested))),
            )
            .child(footer.pt(rems(0.5)))
    }
}

pub fn review(
    candidates: Vec<RolloverCandidate>,
    window: &mut Window,
    cx: &mut gpui::App,
    chosen: impl Fn(Vec<RolloverCandidate>, Target, &mut Window, &mut gpui::App) + 'static,
) {
    let review = cx.new(|_| Review {
        choices: Choices {
            days: by_day(candidates),
            step: Step::Day(0),
            taken: Vec::new(),
        },
        chosen: Rc::new(chosen),
    });
    DialogSpec::untitled()
        .body(move |_, _| review.clone())
        .open(window, cx);
}

#[cfg(test)]
mod tests {
    use glyph_core::api::RolloverCandidate;

    use super::{Answer, Choices, Step, by_day};

    fn task(day: &str, text: &str) -> RolloverCandidate {
        RolloverCandidate {
            id: text.into(),
            source_path: format!("{day}.md"),
            source_date: day.into(),
            original_date: day.into(),
            markdown: text.into(),
            text: text.into(),
            nested_count: 0,
            unfinished_nested_count: 0,
            start: 0,
            end: 0,
            source_mtime_ms: 0,
        }
    }

    fn after(answers: &[Answer]) -> (Step, Vec<String>, bool) {
        let days = by_day(vec![
            task("2026-05-01", "a"),
            task("2026-05-02", "b"),
            task("2026-05-01", "c"),
        ]);
        let mut choices = Choices {
            days,
            step: Step::Day(0),
            taken: Vec::new(),
        };
        for answer in answers {
            choices.answer(*answer);
        }
        let taken = choices.taken.iter().map(|task| task.text.clone());
        (choices.step, taken.collect(), choices.is_over())
    }

    #[test]
    fn days_and_items_are_asked_in_turn() {
        assert_eq!(
            after(&[Answer::OneByOne, Answer::Skip, Answer::Take]),
            (Step::Day(1), vec!["c".into()], false)
        );
        assert_eq!(
            after(&[Answer::TakeAll, Answer::Skip]),
            (Step::Destination, vec!["a".into(), "c".into()], false)
        );
        assert!(after(&[Answer::Skip, Answer::Skip]).2);
    }
}
