//! The web app's channel groups: favourites, the recently played, all of them
//! and the addon's own.

use serde_json::Value;
use werk_app::load::Loader;
use werk_app::screen::{Block, Button, Line, Tail};

use super::block::{Cx, Page};
use crate::settings;

pub const FAVOURITES: &str = "favourites";
pub const RECENT: &str = "recent";
pub const ALL: &str = "all";

const GROUP_KEY: &str = "aiostreams-web-live-group";
pub(crate) const RECENT_KEY: &str = "aiostreams-web-recent-channels";
const RECENT_MAX: usize = 30;

/// Notes a channel played, newest first.
pub fn note_played(loader: &Loader, channel: &str) {
    let user = loader.client().user();
    let mut list = recent(loader);
    list.retain(|id| id != channel);
    list.insert(0, channel.to_owned());
    list.truncate(RECENT_MAX);
    settings::set(loader.store(), &user, RECENT_KEY, &list.join(","));
}

pub fn recent(loader: &Loader) -> Vec<String> {
    let user = loader.client().user();
    let kept = settings::get(loader.store(), &user, RECENT_KEY);
    kept.split(',')
        .filter(|id| !id.is_empty())
        .map(str::to_owned)
        .collect()
}

#[derive(Default)]
pub struct Groups {
    /// The addon's own groups, by id and name.
    addon: Vec<(String, String)>,
    favourites: bool,
}

impl Groups {
    /// The group picked last, where it can still be shown.
    pub fn current(&self, loader: &Loader) -> String {
        let user = loader.client().user();
        let kept = settings::get(loader.store(), &user, GROUP_KEY);
        match kept.as_str() {
            "" => ALL.to_owned(),
            RECENT if recent(loader).is_empty() => ALL.to_owned(),
            _ => kept,
        }
    }

    pub fn pick(loader: &Loader, group: &str) {
        let user = loader.client().user();
        settings::set(loader.store(), &user, GROUP_KEY, group);
    }

    /// Where the group's channels are asked for, and with what.
    pub fn request(&self, loader: &Loader) -> (&'static str, Vec<(&'static str, String)>) {
        let user = loader.client().user();
        // The server reads every channel's guide before answering with what is
        // on, so the list comes first and the guide fills it in.
        let mut query = vec![("userId", user), ("addCurrentProgram", "false".into())];
        match self.current(loader).as_str() {
            RECENT => {
                query.push(("ids", recent(loader).join(",")));
                return ("/Items", query);
            }
            FAVOURITES => query.push(("isFavorite", "true".into())),
            ALL => {}
            genre => query.push(("genreIds", genre.to_owned())),
        }
        ("/LiveTv/Channels", query)
    }

    /// The buttons to pick a group with.
    pub fn block(&self, loader: &Loader) -> Block {
        let current = self.current(loader);
        let mut own: Vec<(&str, &str)> = Vec::new();
        if self.favourites {
            own.push((FAVOURITES, "Favourites"));
        }
        if !recent(loader).is_empty() {
            own.push((RECENT, "Recent"));
        }
        own.push((ALL, "All channels"));
        let mut buttons: Vec<Button> = own
            .into_iter()
            .map(|(id, name)| {
                let mut button = Button::new(format!("group:{id}"), name);
                button.selected = current == id;
                button
            })
            .collect();
        if !self.addon.is_empty() {
            let picked = self.addon.iter().find(|(id, _)| *id == current);
            let mut button =
                Button::new("groups", picked.map_or("Groups", |(_, name)| name.as_str()))
                    .icon("layers");
            button.selected = picked.is_some();
            buttons.push(button);
        }
        Block::Buttons(buttons)
    }

    /// The addon's groups, to pick one from.
    pub fn lines(&self, loader: &Loader) -> Vec<Line> {
        let current = self.current(loader);
        self.addon
            .iter()
            .map(|(id, name)| {
                Line::new(format!("group:{id}"), name).tail(if *id == current {
                    Tail::Check
                } else {
                    Tail::None
                })
            })
            .collect()
    }

    /// Asks which groups there are to offer.
    pub fn fetch<P: Page + 'static>(cx: &mut Cx<P>, of: fn(&mut P) -> &mut Groups) {
        let user = cx.client().user();
        cx.get(
            "/LiveTv/Channels",
            vec![
                ("userId", user.clone()),
                ("isFavorite", "true".into()),
                ("limit", "1".into()),
            ],
            |answer| answer["Items"].as_array().is_some_and(|i| !i.is_empty()),
            move |p, _, answer| of(p).favourites = answer.unwrap_or_default(),
        );
        cx.get(
            "/UserViews",
            vec![("userId", user)],
            grouped_view,
            move |p, cx, answer| {
                let Ok(Some(view)) = answer else { return };
                let user = cx.client().user();
                cx.get(
                    "/Genres",
                    vec![("userId", user), ("parentId", view)],
                    genres,
                    move |p, _, answer| of(p).addon = answer.unwrap_or_default(),
                );
                let _ = p;
            },
        );
    }
}

/// The Live TV view, where its genres are groups of channels. Elsewhere they
/// are its programmes', which channels aren't listed by.
fn grouped_view(answer: Value) -> Option<String> {
    let views = answer["Items"].as_array()?;
    let live = views.iter().find(|v| v["CollectionType"] == "livetv")?;
    live["aiostreams"]["groups"]
        .as_bool()
        .filter(|grouped| *grouped)?;
    live["Id"].as_str().map(str::to_owned)
}

fn genres(answer: Value) -> Vec<(String, String)> {
    let items = answer["Items"].as_array().into_iter().flatten();
    items
        .filter_map(|g| Some((g["Id"].as_str()?.to_owned(), g["Name"].as_str()?.to_owned())))
        .collect()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::pages::testing::loader;

    #[test]
    fn the_group_picked_decides_what_is_asked_for() {
        let runtime = tokio::runtime::Runtime::new().expect("runtime");
        let loader = loader(&runtime);
        let groups = Groups::default();
        assert_eq!(groups.current(&loader), ALL);
        // Recent is only a group once something was played.
        Groups::pick(&loader, RECENT);
        assert_eq!(groups.current(&loader), ALL);
        note_played(&loader, "a");
        note_played(&loader, "b");
        note_played(&loader, "a");
        let (path, query) = groups.request(&loader);
        assert_eq!(path, "/Items");
        assert!(query.contains(&("ids", "a,b".to_owned())));
        Groups::pick(&loader, FAVOURITES);
        assert!(
            groups
                .request(&loader)
                .1
                .contains(&("isFavorite", "true".to_owned()))
        );
        Groups::pick(&loader, "sport");
        assert!(
            groups
                .request(&loader)
                .1
                .contains(&("genreIds", "sport".to_owned()))
        );
    }

    #[test]
    fn only_a_view_that_groups_its_channels_offers_its_genres() {
        let views = |grouped: bool| {
            json!({"Items": [{"Id": "live", "CollectionType": "livetv",
                "aiostreams": {"groups": grouped}}]})
        };
        assert_eq!(grouped_view(views(true)), Some("live".to_owned()));
        assert_eq!(grouped_view(views(false)), None);
        let list = genres(json!({"Items": [{"Id": "g", "Name": "Sport"}]}));
        assert_eq!(list, [("g".to_owned(), "Sport".to_owned())]);
    }
}
