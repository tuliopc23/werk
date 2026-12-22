//! The server's items, as generated from the web app's own types.

/// Jellyfin's `BaseItemDto`, with every field the web app reads.
pub type Item = werk_api::BaseItemDto;
pub type UserData = werk_api::UserItemDataDto;
pub type ItemList = werk_api::BaseItemDtoQueryResult;

pub trait ItemExt {
    fn is(&self, kind: &str) -> bool;
    /// Whether a catalog only answers with a genre chosen.
    fn needs_genre(&self) -> bool;
    /// What the server adds to an item, empty where it adds nothing.
    fn extras(&self) -> &werk_api::BaseItemDtoAiostreams;
}

impl ItemExt for Item {
    fn is(&self, kind: &str) -> bool {
        self.kind.as_deref() == Some(kind)
    }

    fn needs_genre(&self) -> bool {
        self.extras().genre_required == Some(true)
    }

    fn extras(&self) -> &werk_api::BaseItemDtoAiostreams {
        static NONE: std::sync::LazyLock<werk_api::BaseItemDtoAiostreams> =
            std::sync::LazyLock::new(Default::default);
        self.aiostreams.as_ref().unwrap_or(&NONE)
    }
}
