use serde::ser::SerializeMap;
use serde::{Serialize, Serializer};
use serde_json::{Map, Value};

use crate::string_enum::string_enum;

string_enum! {
    pub enum FolioArea {
        List => "list",
        Page => "page",
        Card => "card",
    }
}

string_enum! {
    pub enum FolioDetail {
        Preview => "preview",
        Date => "date",
        Tags => "tags",
        Folder => "folder",
        Status => "status",
        TaskProgress => "taskProgress",
        Image => "image",
        NoteCount => "noteCount",
        FilterField => "filterField",
        Folders => "folders",
        Year => "year",
    }
}

impl FolioArea {
    pub const fn details(self) -> &'static [FolioDetail] {
        match self {
            Self::List => &[
                FolioDetail::Preview,
                FolioDetail::Date,
                FolioDetail::Tags,
                FolioDetail::Folder,
                FolioDetail::Status,
                FolioDetail::TaskProgress,
                FolioDetail::Image,
                FolioDetail::NoteCount,
                FolioDetail::FilterField,
            ],
            Self::Page => &[FolioDetail::Folders, FolioDetail::Year],
            Self::Card => &[
                FolioDetail::Preview,
                FolioDetail::Date,
                FolioDetail::Folder,
                FolioDetail::Status,
                FolioDetail::TaskProgress,
            ],
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FolioVisibility {
    hidden: Vec<(FolioArea, FolioDetail)>,
}

impl FolioVisibility {
    pub fn shows(&self, area: FolioArea, detail: FolioDetail) -> bool {
        !self.hidden.contains(&(area, detail))
    }

    pub fn set(&mut self, area: FolioArea, detail: FolioDetail, is_shown: bool) {
        self.hidden.retain(|hidden| *hidden != (area, detail));
        if !is_shown {
            self.hidden.push((area, detail));
            self.hidden.sort();
        }
    }

    pub(crate) fn from_value(value: &Value) -> Option<Self> {
        let record = value.as_object()?;
        let mut visibility = Self::default();
        for area in FolioArea::ALL {
            let Some(stored) = record.get(area.as_str()).and_then(Value::as_object) else {
                continue;
            };
            for detail in area.details() {
                let is_shown = stored.get(detail.as_str()) != Some(&Value::Bool(false));
                visibility.set(*area, *detail, is_shown);
            }
        }
        Some(visibility)
    }
}

impl Serialize for FolioVisibility {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(FolioArea::ALL.len()))?;
        for area in FolioArea::ALL {
            let details = area.details().iter().map(|detail| {
                let is_shown = Value::Bool(self.shows(*area, *detail));
                (detail.as_str().to_string(), is_shown)
            });
            map.serialize_entry(area.as_str(), &details.collect::<Map<_, _>>())?;
        }
        map.end()
    }
}
