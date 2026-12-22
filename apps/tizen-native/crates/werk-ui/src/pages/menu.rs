//! The menu Select held on a title opens, for the pages that draw themselves.

use werk_app::focus::Direction;
use werk_app::keys::Key;
use werk_app::screen::{Cell, Focus, Line, Tail, overlay_layout};
use werk_core::jellyfin::Item;

use crate::BlockCell;

/// What a key did to the menu.
#[derive(Debug, PartialEq)]
pub enum Chosen {
    Nothing,
    Close,
    /// Mark or unmark: the request's path, and whether to add or take away.
    Toggle(String, bool),
    /// Take it off Continue watching: the request's path.
    Clear(String),
}

pub struct Menu {
    item: String,
    played: bool,
    favourite: bool,
    cells: Vec<Cell>,
    focus: Focus,
}

impl Menu {
    pub fn new(item: &Item) -> Self {
        let data = item.user_data.clone().unwrap_or_default();
        let tick = |on| if on { Tail::Check } else { Tail::None };
        let mut lines = vec![
            Line::new("watched", "Watched").tail(tick(data.played)),
            Line::new("favourite", "Favourite").tail(tick(data.is_favorite)),
        ];
        if data.playback_position_ticks.unwrap_or(0) > 0 {
            lines.push(Line::new("resume", "Remove from continue watching"));
        }
        let cells = overlay_layout(item.name.as_deref().unwrap_or_default(), &lines);
        let mut focus = Focus::default();
        focus.settle(&cells);
        Menu {
            item: item.id.clone(),
            played: data.played,
            favourite: data.is_favorite,
            cells,
            focus,
        }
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
            Key::Select => match self.focus.id.as_str() {
                "watched" => {
                    Chosen::Toggle(format!("/UserPlayedItems/{}", self.item), !self.played)
                }
                "favourite" => {
                    Chosen::Toggle(format!("/UserFavoriteItems/{}", self.item), !self.favourite)
                }
                "resume" => Chosen::Clear(format!("/UserItems/{}/UserData", self.item)),
                _ => Chosen::Close,
            },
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

    #[test]
    fn a_held_title_can_be_marked() {
        let item: Item = serde_json::from_value(json!({
            "Id": "a", "Name": "A", "UserData": {"Played": true},
        }))
        .expect("item");
        let mut menu = Menu::new(&item);
        assert_eq!(
            menu.key(Key::Select),
            Chosen::Toggle("/UserPlayedItems/a".into(), false)
        );
        menu.key(Key::Down);
        assert_eq!(
            menu.key(Key::Select),
            Chosen::Toggle("/UserFavoriteItems/a".into(), true)
        );
        assert_eq!(menu.key(Key::Back), Chosen::Close);
    }
}
