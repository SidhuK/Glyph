use crate::string_enum::string_enum;

pub const PRIORITIES: [u8; 5] = [4, 3, 2, 1, 0];
pub const MENU_PRIORITIES: [Option<u8>; 5] = [None, Some(1), Some(2), Some(3), Some(4)];

string_enum! {
    pub enum PriorityLevel {
        Urgent => "urgent",
        High => "high",
        Medium => "medium",
        Low => "low",
        None => "none",
    }
}

impl PriorityLevel {
    pub fn of(priority: Option<u8>) -> Self {
        match priority {
            None => Self::None,
            Some(0 | 1) => Self::Low,
            Some(2) => Self::Medium,
            Some(3) => Self::High,
            Some(_) => Self::Urgent,
        }
    }
}

pub fn is_priority(value: u8) -> bool {
    PRIORITIES.contains(&value)
}
