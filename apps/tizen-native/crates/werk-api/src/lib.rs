//! The server's API as the web app uses it: a type for everything it reads and
//! a [`Request`] for every call it makes, generated from the web app's source.

mod generated;
#[allow(dead_code, unused_imports)]
#[path = "sync_generated.rs"]
pub mod sync;

use std::marker::PhantomData;

pub use generated::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    Get,
    Post,
    Delete,
}

/// A call to the server, answered by a `T`.
#[derive(Debug, Clone, PartialEq)]
pub struct Request<T> {
    pub method: Method,
    /// Below the API's base.
    pub path: String,
    pub query: Vec<(&'static str, String)>,
    pub body: Option<serde_json::Value>,
    answer: PhantomData<fn() -> T>,
}

impl<T> Request<T> {
    fn new(
        method: Method,
        path: String,
        query: Vec<(&'static str, String)>,
        body: Option<serde_json::Value>,
    ) -> Self {
        Request {
            method,
            path,
            query,
            body,
            answer: PhantomData,
        }
    }
}

/// `null` reads as nothing there.
fn or_default<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    D: serde::Deserializer<'de>,
    T: serde::Deserialize<'de> + Default,
{
    let value: Option<T> = serde::Deserialize::deserialize(deserializer)?;
    Ok(value.unwrap_or_default())
}

fn json(body: &impl serde::Serialize) -> Option<serde_json::Value> {
    // These types hold nothing a JSON value can't.
    serde_json::to_value(body).ok()
}

/// One segment of a path, with what would end it escaped.
fn segment(value: &str) -> String {
    value
        .replace('%', "%25")
        .replace('/', "%2F")
        .replace('?', "%3F")
        .replace('#', "%23")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_call_carries_its_path_and_options() {
        let query = GetShowsBySeriesIdEpisodesQuery {
            user_id: Some("u".into()),
            ..Default::default()
        };
        let request = get_shows_by_series_id_episodes("a/b", &query);
        assert_eq!(request.method, Method::Get);
        assert_eq!(request.path, "/Shows/a%2Fb/Episodes");
        assert_eq!(request.query, [("userId", "u".to_owned())]);
        assert!(request.body.is_none());
    }

    #[test]
    fn an_answer_reads_what_the_web_reads() {
        let list: BaseItemDtoQueryResult = serde_json::from_str(
            r#"{"Items":[{"Id":"1","Name":"n","RunTimeTicks":600000000,"Unknown":1,"Overview":null,"Genres":null}]}"#,
        )
        .unwrap_or_default();
        let item = list.items.into_iter().next().unwrap_or_default();
        assert_eq!(item.id, "1");
        assert!(item.genres.is_empty());
        assert_eq!(item.name.as_deref(), Some("n"));
        assert_eq!(item.run_time_ticks, Some(600_000_000));
        assert_eq!(item.overview, None);
    }
}
