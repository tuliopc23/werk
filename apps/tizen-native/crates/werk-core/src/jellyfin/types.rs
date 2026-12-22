use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Jellyfin's `BaseItemDto`, with the fields the app reads.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "PascalCase")]
pub struct Item {
    pub id: String,
    pub name: Option<String>,
    #[serde(rename = "Type")]
    pub kind: Option<String>,
    pub collection_type: Option<String>,
    pub location_type: Option<String>,
    /// Which entry of a playlist this is.
    pub playlist_item_id: Option<String>,

    pub series_id: Option<String>,
    pub series_name: Option<String>,
    pub parent_index_number: Option<i32>,
    pub index_number: Option<i32>,

    pub production_year: Option<i32>,
    pub premiere_date: Option<String>,
    pub community_rating: Option<f64>,
    pub critic_rating: Option<f64>,
    pub official_rating: Option<String>,
    pub genres: Option<Vec<String>>,
    pub overview: Option<String>,
    pub run_time_ticks: Option<i64>,

    pub image_tags: HashMap<String, String>,
    pub primary_image_aspect_ratio: Option<f64>,
    pub backdrop_image_tags: Vec<String>,
    pub parent_backdrop_item_id: Option<String>,
    pub parent_backdrop_image_tags: Vec<String>,
    pub parent_thumb_item_id: Option<String>,
    pub parent_thumb_image_tag: Option<String>,
    pub series_primary_image_tag: Option<String>,

    pub user_data: Option<UserData>,

    pub chapters: Option<Vec<Value>>,
    pub trickplay: Option<Value>,

    pub channel_name: Option<String>,
    pub start_date: Option<String>,

    /// The server's own extensions.
    pub aiostreams: Option<Value>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "PascalCase")]
pub struct UserData {
    pub playback_position_ticks: Option<i64>,
    pub played_percentage: Option<f64>,
    pub played: bool,
    pub is_favorite: bool,
    pub unplayed_item_count: Option<u32>,
    pub last_played_date: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "PascalCase")]
pub struct ItemList {
    pub items: Vec<Item>,
    pub total_record_count: Option<u32>,
}

impl Item {
    pub fn is(&self, kind: &str) -> bool {
        self.kind.as_deref() == Some(kind)
    }

    /// A value under the server's `aiostreams` extension.
    pub fn extension(&self, key: &str) -> Option<&Value> {
        self.aiostreams.as_ref()?.get(key)
    }

    /// Whether a catalog only answers with a genre chosen.
    pub fn needs_genre(&self) -> bool {
        self.extension("genreRequired") == Some(&Value::Bool(true))
    }
}
