use super::types::DatabaseColumn;
use crate::string_enum::string_enum;
use crate::ui_text::UiText;

string_enum! {
    pub enum FilterOperator {
        Equals => "equals",
        NotEquals => "not_equals",
        Contains => "contains",
        NotContains => "not_contains",
        StartsWith => "starts_with",
        EndsWith => "ends_with",
        GreaterThan => "greater_than",
        LessThan => "less_than",
        IsEmpty => "is_empty",
        IsNotEmpty => "is_not_empty",
        IsTrue => "is_true",
        IsFalse => "is_false",
        TagsContains => "tags_contains",
        AnyOf => "any_of",
        NoneOf => "none_of",
        WithinLast7Days => "within_last_7_days",
    }
}

string_enum! {
    pub enum FilterDateRange {
        Overdue => "Overdue",
        Today => "Today",
        ThisWeek => "This Week",
        Last7Days => "Last 7 Days",
        Last30Days => "Last 30 Days",
    } default Last7Days
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FilterOperatorChoice {
    Known(FilterOperator),
    Unsupported(String),
}

impl FilterOperator {
    pub fn default_for(column: Option<&DatabaseColumn>) -> Self {
        match column {
            Some(column) if column.is_tags() => Self::TagsContains,
            Some(column) if column.has_kind("checkbox") => Self::IsTrue,
            Some(column) if column.is_date() => Self::WithinLast7Days,
            _ => Self::Contains,
        }
    }

    pub fn needs_value(self) -> bool {
        !matches!(
            self,
            Self::IsEmpty | Self::IsNotEmpty | Self::IsTrue | Self::IsFalse | Self::WithinLast7Days
        )
    }

    pub fn for_column(column: Option<&DatabaseColumn>) -> &'static [Self] {
        match column {
            Some(column) if column.has_kind("checkbox") => {
                &[Self::IsTrue, Self::IsFalse, Self::IsEmpty, Self::IsNotEmpty]
            }
            Some(column) if column.is_date() => &[
                Self::WithinLast7Days,
                Self::Equals,
                Self::IsEmpty,
                Self::IsNotEmpty,
            ],
            Some(column) if column.has_kind("number") => &[
                Self::Equals,
                Self::NotEquals,
                Self::GreaterThan,
                Self::LessThan,
                Self::IsEmpty,
                Self::IsNotEmpty,
            ],
            Some(column) if column.is_tags() => &[
                Self::TagsContains,
                Self::Equals,
                Self::NotEquals,
                Self::AnyOf,
                Self::NoneOf,
            ],
            _ => &[
                Self::Contains,
                Self::Equals,
                Self::NotEquals,
                Self::NotContains,
                Self::StartsWith,
                Self::EndsWith,
                Self::IsEmpty,
                Self::IsNotEmpty,
            ],
        }
    }
}

impl FilterDateRange {
    pub fn label(self, text: &dyn UiText) -> String {
        let key = match self {
            Self::Overdue => "overdue",
            Self::Today => "today",
            Self::ThisWeek => "thisWeek",
            Self::Last7Days => "last7Days",
            Self::Last30Days => "last30Days",
        };
        text.text(&format!("shell:collections.filter.dateRanges.{key}"), &[])
    }
}

impl FilterOperatorChoice {
    pub fn label(&self, text: &dyn UiText) -> String {
        match self {
            Self::Known(operator) => text.text(
                &format!("shell:collections.filter.operators.{operator}"),
                &[],
            ),
            Self::Unsupported(operator) => text.text(
                "shell:collections.filter.operators.unsupported",
                &[("operator", operator.clone())],
            ),
        }
    }
}

pub fn filter_operator_choices(
    column: Option<&DatabaseColumn>,
    current: &str,
) -> Vec<FilterOperatorChoice> {
    let operators = FilterOperator::for_column(column);
    let mut choices: Vec<FilterOperatorChoice> = operators
        .iter()
        .copied()
        .map(FilterOperatorChoice::Known)
        .collect();
    match FilterOperator::parse(current) {
        Some(operator) if operators.contains(&operator) => {}
        Some(operator) => choices.push(FilterOperatorChoice::Known(operator)),
        None => choices.insert(0, FilterOperatorChoice::Unsupported(current.to_string())),
    }
    choices
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui_text::EnglishText;

    #[test]
    fn keeps_the_saved_operator_choosable() {
        let choices = filter_operator_choices(None, "is_true");
        assert_eq!(
            choices.last(),
            Some(&FilterOperatorChoice::Known(FilterOperator::IsTrue))
        );
        let choices = filter_operator_choices(None, "matches");
        assert_eq!(
            choices[0],
            FilterOperatorChoice::Unsupported("matches".into())
        );
        assert_eq!(filter_operator_choices(None, "equals").len(), 8);
        assert!(FilterOperator::Contains.needs_value());
        assert!(!FilterOperator::WithinLast7Days.needs_value());
    }

    #[test]
    fn every_choice_has_a_label() {
        for operator in FilterOperator::ALL {
            let label = FilterOperatorChoice::Known(*operator).label(&EnglishText);
            assert!(!label.contains("operators"), "{operator}: {label}");
        }
        for range in FilterDateRange::ALL {
            let label = range.label(&EnglishText);
            assert!(label.eq_ignore_ascii_case(range.as_str()), "{label}");
        }
    }
}
