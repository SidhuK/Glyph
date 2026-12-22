use gpui::SharedString;

include!(concat!(env!("OUT_DIR"), "/icon_names.rs"));

impl IconName {
    pub fn path(self) -> SharedString {
        format!("icons/{}.svg", self.as_str()).into()
    }

    pub fn path_with_stroke(self, stroke_width: f32) -> SharedString {
        format!("icons/{stroke_width}/{}.svg", self.as_str()).into()
    }
}
