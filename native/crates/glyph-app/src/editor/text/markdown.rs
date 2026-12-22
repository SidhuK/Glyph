use std::sync::{Arc, LazyLock};

use markraft_commonmark::{
    CommonMarkCodecs, CommonMarkSpelling, FormatCommand, Formatter, HouseStyleHandle,
    SourceDocument, commonmark_doc_type_names, commonmark_extensions, commonmark_schema,
};
use markraft_core::{
    Attrs, Extension, MarkTypeId, Node, Schema,
    commands::Command,
    kind::{
        CalloutAttrs, Codecs, DocTypes, DocumentKind, Formatting, ReadingReplacementPolicy,
        SourceSpelling,
    },
};

static SCHEMA: LazyLock<Schema> = LazyLock::new(commonmark_schema);
static TYPES: LazyLock<DocTypes> = LazyLock::new(|| DocTypes {
    callout: Some(CalloutAttrs {
        kind: "callout",
        title: "title",
    }),
    ..DocTypes::from_schema_names(schema(), &commonmark_doc_type_names())
});

pub fn schema() -> &'static Schema {
    &SCHEMA
}

pub fn types() -> &'static DocTypes {
    &TYPES
}

pub fn extensions() -> Extension {
    commonmark_extensions(schema())
}

pub fn codecs() -> CommonMarkCodecs {
    CommonMarkCodecs::new(schema().clone(), HouseStyleHandle::default())
}

pub fn parse(text: &str) -> Result<Node, String> {
    SourceDocument::parse_body(schema(), text)
        .map(|source| source.document().clone())
        .map_err(|error| error.to_string())
}

#[derive(Default)]
pub struct MarkdownKind {
    house: HouseStyleHandle,
}

impl MarkdownKind {
    fn formatter(&self) -> Formatter {
        Formatter::new(self.house.clone())
    }
}

fn formatting(command: FormatCommand) -> Option<Formatting> {
    Some(Arc::new(move |state| {
        command(state).map_err(|refusal| format!("{refusal:?}"))
    }))
}

impl DocumentKind for MarkdownKind {
    fn codecs(&self) -> Option<Arc<dyn Codecs>> {
        Some(Arc::new(codecs()))
    }

    fn spelling(&self) -> Option<Arc<dyn SourceSpelling>> {
        Some(Arc::new(CommonMarkSpelling::new(schema().clone())))
    }

    fn toggle_mark(&self, ty: MarkTypeId, _: Attrs) -> Option<Formatting> {
        formatting(self.formatter().toggle_style(ty))
    }

    fn set_link(&self, _: MarkTypeId, url: Option<&str>) -> Option<Formatting> {
        formatting(match url {
            Some(url) => self.formatter().set_link(url, ""),
            None => self.formatter().unlink(),
        })
    }

    fn replace_reading(
        &self,
        range: std::ops::Range<usize>,
        text: &str,
        policy: ReadingReplacementPolicy,
    ) -> Option<Formatting> {
        formatting(self.formatter().replace_reading(range, text, policy))
    }

    fn wrap_split(&self, split: Command) -> Command {
        self.formatter().keeping_styles(split)
    }

    fn enter_rule(&self) -> Option<Command> {
        Some(markraft_commonmark::block_from_line())
    }

    fn break_spelling(&self) -> Option<&'static str> {
        Some(self.house.get().hard_break.marker())
    }
}
