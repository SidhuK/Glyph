use crate::string_enum::string_enum;

string_enum! {
    pub enum TextColor {
        Gray => "gray",
        Brown => "brown",
        Orange => "orange",
        Yellow => "yellow",
        Green => "green",
        Blue => "blue",
        Purple => "purple",
        Red => "red",
    }
}

impl TextColor {
    pub const fn fallback_hex(self) -> &'static str {
        match self {
            Self::Gray => "#626f86",
            Self::Brown => "#9f6b53",
            Self::Orange => "#d9730d",
            Self::Yellow => "#cb912f",
            Self::Green => "#448361",
            Self::Blue => "#0c66e4",
            Self::Purple => "#7e5bef",
            Self::Red => "#e03e3e",
        }
    }
}

string_enum! {
    pub enum HashedTone {
        Blue => "--color-blue-500",
        Orange => "--color-orange-dark-400",
        Green => "--color-green-500",
        Purple => "--palette-purple",
        Yellow => "--color-yellow-500",
        Red => "--color-red-500",
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Color(TextColor),
    Hashed(HashedTone),
    Neutral,
}

pub fn value_tone(value: &str, color: Option<TextColor>) -> Tone {
    color.map_or_else(|| Tone::Hashed(hashed_tone(value)), Tone::Color)
}

fn hashed_tone(value: &str) -> HashedTone {
    let seed = value.trim().to_lowercase();
    let hash = seed
        .trim_start_matches('#')
        .encode_utf16()
        .fold(0u32, |hash, unit| {
            hash.wrapping_mul(31).wrapping_add(unit.into())
        });
    HashedTone::ALL[hash as usize % HashedTone::ALL.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_value_keeps_one_tone_whatever_its_case() {
        assert_eq!(value_tone("#Work", None), value_tone("work ", None));
        assert_eq!(value_tone("a", None), Tone::Hashed(HashedTone::Orange));
        assert_eq!(
            value_tone("a", Some(TextColor::Red)),
            Tone::Color(TextColor::Red)
        );
    }
}
