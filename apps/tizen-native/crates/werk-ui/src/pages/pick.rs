//! A choice about one title, on a page of its own: which version to play,
//! which playlist to add it to, or an episode drawn at random.

use serde_json::{Value, json};
use werk_app::action::{Action, TextKind};
use werk_app::load::Loader;
use werk_app::route::Route;
use werk_app::screen::{Block, Button, Line, Screen};

use crate::pages::block::{Cx, Page};

pub struct PickPage {
    what: String,
    item: String,
    /// Id, name and what is under it.
    rows: Vec<(String, String, String)>,
    resume: i64,
    loaded: bool,
    name: String,
    done: Option<Action>,
}

fn rows(
    all: &Value,
    row: impl Fn(&Value) -> Option<(String, String, String)>,
) -> Vec<(String, String, String)> {
    all.as_array()
        .into_iter()
        .flatten()
        .filter_map(row)
        .collect()
}

impl PickPage {
    pub fn new(what: &str, item: &str) -> Self {
        PickPage {
            what: what.to_owned(),
            item: item.to_owned(),
            rows: Vec::new(),
            resume: 0,
            loaded: false,
            name: String::new(),
            done: None,
        }
    }

    fn fetch(&mut self, cx: &mut Cx<Self>) {
        let client = cx.client().clone();
        let (what, item) = (self.what.clone(), self.item.clone());
        cx.load(
            async move {
                let user = client.user();
                let asked = [("userId", user.clone())];
                match what.as_str() {
                    "version" => {
                        let about = client.title(&item).await.unwrap_or_default();
                        let about = serde_json::to_value(about).unwrap_or_default();
                        let info = client
                            .post::<Value>(
                                &format!("/Items/{item}/PlaybackInfo"),
                                &json!({ "UserId": user }),
                            )
                            .await;
                        (about, info.unwrap_or_default())
                    }
                    "playlist" => {
                        let query = [
                            ("userId", user),
                            ("includeItemTypes", "Playlist".into()),
                            ("recursive", "true".into()),
                        ];
                        let lists = client.get::<Value>("/Items", &query).await;
                        (Value::Null, lists.unwrap_or_default())
                    }
                    _ => {
                        let path = format!("/Shows/{item}/Episodes");
                        let all = client.get::<Value>(&path, &asked).await;
                        (Value::Null, all.unwrap_or_default())
                    }
                }
            },
            |p, cx, (about, answer)| {
                p.loaded = true;
                p.resume = about["UserData"]["PlaybackPositionTicks"]
                    .as_i64()
                    .unwrap_or(0)
                    / 10_000;
                p.name = about["Name"].as_str().unwrap_or_default().to_owned();
                p.rows = match p.what.as_str() {
                    "version" => rows(&answer["MediaSources"], |s| {
                        let name = s["Name"].as_str().unwrap_or("Version");
                        let (title, detail) = name.split_once('\n').unwrap_or((name, ""));
                        (s["Type"] != "Placeholder").then_some((
                            s["Id"].as_str()?.to_owned(),
                            title.to_owned(),
                            detail.replace('\n', " "),
                        ))
                    }),
                    _ => rows(&answer["Items"], |i| {
                        let name = i["Name"].as_str().unwrap_or_default();
                        let episode = i["ParentIndexNumber"]
                            .as_i64()
                            .zip(i["IndexNumber"].as_i64());
                        Some((
                            i["Id"].as_str()?.to_owned(),
                            name.to_owned(),
                            // An episode's number, or how much a playlist holds.
                            episode.map_or_else(
                                || {
                                    i["ChildCount"]
                                        .as_i64()
                                        .map_or_else(String::new, |n| n.to_string())
                                },
                                |(s, e)| format!("S{s} E{e}"),
                            ),
                        ))
                    }),
                };
                if p.what == "random" {
                    p.draw();
                    cx.focus("play");
                }
            },
        );
    }

    /// Puts one episode, picked by the clock, at the front.
    fn draw(&mut self) {
        let n = self.rows.len();
        if n > 1 {
            let at = jiff::Timestamp::now().subsec_nanosecond().unsigned_abs() as usize;
            // Never the same one twice running.
            self.rows.swap(0, 1 + at % (n - 1));
        }
    }

    fn add(&mut self, cx: &mut Cx<Self>, path: String, body: Value) {
        let client = cx.client().clone();
        cx.load(
            async move { client.post::<Value>(&path, &body).await.is_ok() },
            |p, _, _| p.done = Some(Action::Back),
        );
    }
}

impl Page for PickPage {
    fn open(&mut self, cx: &mut Cx<Self>) {
        self.fetch(cx);
    }

    fn screen(&self, _loader: &Loader) -> Screen {
        let title = match self.what.as_str() {
            "version" => "Choose a version",
            "playlist" => "Add to playlist",
            _ => "Random episode",
        };
        let mut blocks = vec![Block::Title(title.into())];
        if !self.loaded {
            blocks.push(Block::Text("Loading…".into()));
        } else if self.what == "random" {
            if let Some((_, name, code)) = self.rows.first() {
                blocks.push(Block::Heading(name.clone()));
                blocks.push(Block::Text(code.clone()));
                blocks.push(Block::Buttons(vec![
                    Button::new("play", "Play").primary(),
                    Button::new("again", "Pick another"),
                ]));
            }
        } else {
            if self.what == "playlist" {
                blocks.push(Block::Buttons(vec![Button::new("new", "New playlist")]));
            }
            blocks.push(Block::Lines(
                self.rows
                    .iter()
                    .map(|(id, name, detail)| {
                        Line::new(format!("row:{id}"), name.clone()).detail(detail.clone())
                    })
                    .collect(),
            ));
        }
        Screen {
            blocks,
            ..Default::default()
        }
    }

    fn activate(&mut self, cx: &mut Cx<Self>, id: &str) -> Option<Action> {
        match id {
            "again" => self.draw(),
            "new" => cx.edit("name", "", TextKind::Text),
            "play" => {
                return Some(Action::Replace(Route::Play {
                    item_id: self.rows.first()?.0.clone(),
                    start_ms: Some(0),
                    version: None,
                }));
            }
            _ => {
                let row = id.strip_prefix("row:")?;
                if self.what == "version" {
                    return Some(Action::Replace(Route::Play {
                        item_id: self.item.clone(),
                        start_ms: Some(self.resume),
                        version: Some(row.to_owned()),
                    }));
                }
                let user = cx.client().user();
                let path = format!("/Playlists/{row}/Items?ids={}&userId={user}", self.item);
                self.add(cx, path, Value::Null);
            }
        }
        None
    }

    fn text(&mut self, cx: &mut Cx<Self>, _id: &str, value: &str, done: bool) -> Option<Action> {
        let name = value.trim();
        if done && !name.is_empty() {
            let body = json!({
                "Name": name,
                "Ids": [self.item],
                "UserId": cx.client().user(),
                "MediaType": "Video",
            });
            self.add(cx, "/Playlists".into(), body);
        }
        None
    }

    fn action(&mut self) -> Option<Action> {
        self.done.take()
    }
}
