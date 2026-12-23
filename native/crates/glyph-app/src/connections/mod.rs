mod graph;
mod local;
mod space;

use glyph_core::connections::{ConnectionsNode, NodeKind};
use glyph_core::rel_path::is_markdown_path;
use gpui::{App, AppContext as _, Entity, Window};

use self::space::SpaceView;
use crate::{
    commands::Command,
    palette::search_for,
    preview::browse,
    shell::{
        Section, ShellContext, register_for_space_when, register_section, register_section_header,
    },
};

fn open_node(context: &ShellContext, node: &ConnectionsNode, window: &mut Window, cx: &mut App) {
    match node.kind {
        NodeKind::Note => browse(context, &node.id, cx),
        NodeKind::Tag => {
            let tag = node.title.trim_start_matches('#');
            search_for(context, &format!("#{tag} tag:only"), window, cx);
        }
    }
}

fn active_note(context: &ShellContext, cx: &App) -> Option<gpui::SharedString> {
    let location = context.navigation.read(cx).current()?;
    let path = location.file()?;
    is_markdown_path(path).then(|| path.clone())
}

pub fn init(cx: &mut App) {
    register_section(Section::Connections, cx, |context, window, cx| {
        let context = context.clone();
        cx.new(|cx| SpaceView::new(&context, window, cx))
    });
    register_section_header(Section::Connections, cx, |view: &Entity<SpaceView>, cx| {
        view.read(cx).toolbar().clone().into()
    });
    register_for_space_when(
        Command::OpenLocalConnections,
        cx,
        |context, cx| active_note(context, cx).is_some(),
        |context, window, cx| {
            if let Some(note) = active_note(context, cx) {
                local::open(context, note, window, cx);
            }
        },
    );
}
