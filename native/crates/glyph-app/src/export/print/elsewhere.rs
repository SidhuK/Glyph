use gpui::Window;

pub struct PrintJob;

impl PrintJob {
    pub fn start(title: &str, _: &str, _: &Window) -> Result<Self, String> {
        Err(format!("{title} cannot be printed on this system"))
    }

    pub async fn finished(self) -> Result<(), String> {
        Ok(())
    }
}
