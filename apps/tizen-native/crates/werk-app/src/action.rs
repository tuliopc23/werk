//! What a page asks of the app beyond moving its own focus.

use werk_core::jellyfin::Item;

use crate::route::Route;

/// A text field a page has asked the keyboard to fill; the page's own number.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FieldId(pub u32);

/// What kind of text a field takes: the keyboard's layout.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextKind {
    Text,
    Url,
    Password,
    Number,
}

impl TextKind {
    /// The name the host's keyboard switches its layout on.
    pub fn name(self) -> &'static str {
        match self {
            TextKind::Text => "text",
            TextKind::Url => "url",
            TextKind::Password => "password",
            TextKind::Number => "number",
        }
    }
}

/// The three sounds of the interface; the host knows them by number.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sound {
    Focus = 1,
    Confirm = 2,
    Back = 3,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    Exit,
    Open(Route),
    /// For the host's player.
    Player(werk_media::Command),
    /// Puts this page in the place of the one on top.
    Replace(Route),
    /// Leave the page, or close what is open over it.
    Back,
    Play {
        item: Box<Item>,
        resume: bool,
    },
    ItemMenu(Box<Item>),
    EditText {
        field: FieldId,
        value: String,
        kind: TextKind,
    },
    Toast(String),
    /// A session was made or chosen: keep it and go home.
    SignedIn {
        base: String,
        token: String,
        user_id: String,
        name: String,
    },
    /// Forget the session and go back to the servers.
    SignOut,
    /// Go to this page as the only one, as a tab does.
    Switch(Route),
    Sound(Sound),
}
