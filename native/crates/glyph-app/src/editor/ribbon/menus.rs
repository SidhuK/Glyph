use gpui::{App, Entity, SharedString, Window};

use crate::{
    assets::IconName,
    commands::Command,
    editor::{NoteEditor, Paint, note::Format},
    t,
    theme::{ActiveTheme as _, HighlightColor, TextColor},
    ui::{Glyph, Icon, Menu, MenuItem},
};

const STROKE: f32 = 1.9;

pub struct NoteMenu<'a> {
    pub note: &'a Entity<NoteEditor>,
    pub format: Format,
}

fn icon(name: IconName) -> Icon {
    Icon::new(name).stroke(STROKE)
}

impl NoteMenu<'_> {
    fn run(
        &self,
        label: SharedString,
        name: IconName,
        checked: bool,
        run: impl Fn(&mut NoteEditor, &mut Window, &mut gpui::Context<NoteEditor>) + 'static,
    ) -> MenuItem {
        let note = self.note.downgrade();
        MenuItem::new(label, move |window, cx| {
            note.update(cx, |note, cx| {
                note.focus_text(window, cx);
                run(note, window, cx);
            })
            .ok();
        })
        .icon(icon(name))
        .checked(checked)
    }

    fn command(
        &self,
        label: SharedString,
        name: IconName,
        checked: bool,
        command: Command,
    ) -> MenuItem {
        self.run(label, name, checked, move |note, window, cx| {
            note.run(command, window, cx);
        })
    }

    pub fn headings(&self) -> Menu {
        let format = &self.format;
        let level = |level| format.heading == Some(level);
        Menu::new()
            .item(self.run(
                t!("editor:ribbon.bodyText"),
                IconName::ParagraphIcon,
                format.paragraph,
                |note, _, cx| note.set_paragraph(cx),
            ))
            .item(self.command(
                t!("editor:ribbon.heading1"),
                IconName::Heading1,
                level(1),
                Command::Heading1,
            ))
            .item(self.command(
                t!("editor:ribbon.heading2"),
                IconName::Heading2,
                level(2),
                Command::Heading2,
            ))
            .item(self.command(
                t!("editor:ribbon.heading3"),
                IconName::Heading3,
                level(3),
                Command::Heading3,
            ))
    }

    pub fn lists(&self) -> Menu {
        Menu::new()
            .item(self.command(
                t!("editor:slash.bulletList.title"),
                IconName::LeftToRightListBulletIcon,
                self.format.bullets,
                Command::BulletList,
            ))
            .item(self.command(
                t!("editor:slash.numberedList.title"),
                IconName::LeftToRightListNumberIcon,
                self.format.numbers,
                Command::NumberedList,
            ))
    }

    fn swatch(&self, label: SharedString, paint: Paint, checked: bool, glyph: Glyph) -> MenuItem {
        self.run(
            label,
            IconName::TextColorIcon,
            checked,
            move |note, window, cx| {
                note.paint(paint, window, cx);
            },
        )
        .icon(glyph)
    }

    fn colors(&self, cx: &App) -> Menu {
        let theme = cx.theme();
        let swatches = TextColor::ALL.map(|color| {
            let glyph = Glyph::Letter {
                ink: Some(color.resolve(theme)),
                fill: None,
            };
            let paint = Paint::Text(Some(color.id()));
            self.swatch(
                color.label(),
                paint,
                self.format.color == Some(color),
                glyph,
            )
        });
        let clear = Glyph::from(icon(IconName::TextClearIcon));
        Menu::new().items(swatches).item(self.swatch(
            t!("editor:ribbon.clearColor"),
            Paint::Text(None),
            false,
            clear,
        ))
    }

    fn highlights(&self, cx: &App) -> Menu {
        let theme = cx.theme();
        let swatches = HighlightColor::ALL.map(|color| {
            let glyph = Glyph::Letter {
                ink: None,
                fill: Some(color.resolve(theme)),
            };
            let paint = Paint::Highlight(Some(color.id()));
            let active = self.format.highlight == Some(color);
            self.swatch(highlight_label(color), paint, active, glyph)
        });
        let clear = Glyph::from(icon(IconName::EraserIcon));
        Menu::new().items(swatches).item(self.swatch(
            t!("editor:ribbon.clearHighlight"),
            Paint::Highlight(None),
            false,
            clear,
        ))
    }

    pub fn more(&self, cx: &App) -> Menu {
        let format = &self.format;
        Menu::new()
            .item(self.command(
                t!("editor:ribbon.underline"),
                IconName::TextUnderlineIcon,
                format.underline,
                Command::Underline,
            ))
            .item(self.command(
                t!("editor:ribbon.strikethrough"),
                IconName::Strikethrough,
                format.strike,
                Command::Strikethrough,
            ))
            .item(self.run(
                t!("editor:ribbon.inlineCode"),
                IconName::CodeIcon,
                format.code,
                |note, _, cx| note.toggle_code(cx),
            ))
            .separator()
            .item(self.command(
                t!("editor:slash.quote.title"),
                IconName::LeftToRightBlockQuoteIcon,
                format.quote,
                Command::Quote,
            ))
            .item(self.command(
                t!("editor:slash.codeBlock.title"),
                IconName::SourceCodeIcon,
                format.code_block,
                Command::CodeBlock,
            ))
            .item(self.command(
                t!("editor:slash.divider.title"),
                IconName::SeparatorHorizontalIcon,
                false,
                Command::Divider,
            ))
            .separator()
            .item(
                MenuItem::submenu(t!("editor:ribbon.textColor"), self.colors(cx))
                    .icon(icon(IconName::TextColorIcon)),
            )
            .item(
                MenuItem::submenu(t!("editor:ribbon.textHighlight"), self.highlights(cx))
                    .icon(icon(IconName::HighlighterIcon)),
            )
            .separator()
            .item(self.command(
                t!("editor:ribbon.extractToNote"),
                IconName::NoteAddIcon,
                false,
                Command::ExtractSelectionToNote,
            ))
    }
}

pub fn highlight_label(color: HighlightColor) -> SharedString {
    match color {
        HighlightColor::Yellow => t!("editor:highlights.yellow"),
        HighlightColor::Blue => t!("editor:highlights.blue"),
        HighlightColor::Green => t!("editor:highlights.green"),
        HighlightColor::Red => t!("editor:highlights.red"),
    }
}
