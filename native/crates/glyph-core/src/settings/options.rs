use crate::string_enum::string_enum;

string_enum! {
    pub enum ReleaseChannel {
        Stable => "stable",
        Alpha => "alpha",
    } default Stable
}

string_enum! {
    pub enum FileTreeSortMode {
        NameAsc => "name-asc",
        NameDesc => "name-desc",
        ModifiedDesc => "modified-desc",
        ModifiedAsc => "modified-asc",
        CreatedDesc => "created-desc",
        CreatedAsc => "created-asc",
    } default NameAsc
}

string_enum! {
    pub enum ThemeMode {
        System => "system",
        Light => "light",
        Dark => "dark",
    } default System
}

string_enum! {
    pub enum AttachmentStorageMode {
        SpaceRoot => "space-root",
        SpecificFolder => "specific-folder",
        NoteFolder => "note-folder",
        NoteSubfolder => "note-subfolder",
    } default NoteFolder
}

string_enum! {
    pub enum CornerRadiusStyle {
        Default => "default",
        Sharp => "sharp",
        Round => "round",
    } default Default
}

string_enum! {
    pub enum WindowFrame {
        Frame => "frame",
        Frameless => "frameless",
    } default Frameless
}

string_enum! {
    pub enum EditorWidthMode {
        Compact => "compact",
        Comfortable => "comfortable",
        Wide => "wide",
    } default Compact
}

string_enum! {
    pub enum FocusMode {
        Off => "off",
        Paragraph => "paragraph",
        Sentence => "sentence",
    } default Off
}

string_enum! {
    pub enum EditorViewMode {
        Plain => "plain",
        Rich => "rich",
        Preview => "preview",
    } default Rich
}

string_enum! {
    pub enum AppIcon {
        Default => "default",
        BlueStar => "blue-star",
        BlueGlyph => "blue-glyph",
        ConfettiStar => "confetti-star",
        Blueprint => "blueprint",
    } default Default
}

string_enum! {
    pub enum SidebarCalendarLayout {
        Month => "month",
        Week => "week",
    } default Month
}

string_enum! {
    pub enum SidebarCalendarDayClick {
        Open => "open",
        Select => "select",
    } default Open
}
