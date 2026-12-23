use crate::string_enum::string_enum;

string_enum! {
    pub enum HeadingPaletteId {
        Theme => "theme",
        Classy => "classy",
        Seaside => "seaside",
        Woodland => "woodland",
        Sunset => "sunset",
        Candy => "candy",
    } default Classy
}
