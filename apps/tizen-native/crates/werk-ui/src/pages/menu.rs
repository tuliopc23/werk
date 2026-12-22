//! The menu Select held on a title opens, for the pages that draw themselves.

use werk_app::focus::Direction;
use werk_app::keys::Key;
use werk_app::screen::{Cell, Focus, Tail, overlay_layout};
use werk_core::jellyfin::Item;

use crate::BlockCell;
use crate::pages::held::{self, Held};

/// What a key did to the menu.
#[derive(Debug, PartialEq)]
pub enum Chosen {
    Nothing,
    Close,
    Held(Held),
}

pub struct Menu {
    cells: Vec<Cell>,
    focus: Focus,
}

impl Menu {
    pub fn new(item: &Item) -> Self {
        let lines = held::lines(item, true);
        let cells = overlay_layout(item.name.as_deref().unwrap_or_default(), &lines);
        let mut focus = Focus::default();
        focus.settle(&cells);
        Menu { cells, focus }
    }

    pub fn key(&mut self, key: Key) -> Chosen {
        match key {
            Key::Up => {
                self.focus.step(&self.cells, Direction::Up);
                Chosen::Nothing
            }
            Key::Down => {
                self.focus.step(&self.cells, Direction::Down);
                Chosen::Nothing
            }
            Key::Back | Key::Left => Chosen::Close,
            Key::Select => held::choose(&self.focus.id).map_or(Chosen::Close, Chosen::Held),
            _ => Chosen::Nothing,
        }
    }

    pub fn cells(&self) -> Vec<BlockCell> {
        self.cells
            .iter()
            .map(|c| BlockCell {
                kind: c.kind as i32,
                x: c.x,
                y: c.y,
                w: c.w,
                h: c.h,
                title: werk_core::i18n::current::tr(&c.title).into(),
                tail: if c.tail == Tail::Check { 4 } else { 0 },
                focused: !c.id.is_empty() && c.id == self.focus.id,
                visible: true,
                ..Default::default()
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::pages::held::Request;

    #[test]
    fn a_held_title_can_be_marked() {
        let item: Item = serde_json::from_value(json!({
            "Id": "a", "Name": "A", "Type": "Movie", "UserData": {"Played": true},
        }))
        .expect("item");
        let mut menu = Menu::new(&item);
        for _ in 0..4 {
            menu.key(Key::Down);
        }
        assert_eq!(
            menu.key(Key::Select),
            Chosen::Held(Held::Send(Request::Played("a".into(), false)))
        );
        assert_eq!(menu.key(Key::Back), Chosen::Close);
    }
}
