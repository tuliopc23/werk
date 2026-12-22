//! Seek bar pictures from the server's trickplay sheets
//! (`lib/playback/trickplay.ts`): tiles of one width, so many to a sheet.

use serde_json::Value;

/// The width of tile asked for where the server has several.
const WANTED: i64 = 320;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sheets {
    pub width: i64,
    pub height: i64,
    across: i64,
    down: i64,
    count: i64,
    interval_ms: i64,
}

/// Where one moment's tile is: its sheet, and its corner in it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tile {
    pub sheet: i64,
    pub x: i64,
    pub y: i64,
}

impl Sheets {
    /// The sheets of a version, or of the only one the title has.
    pub fn read(trickplay: &Value, version: &str) -> Option<Sheets> {
        let all = trickplay.as_object()?;
        let widths = all.get(version).or_else(|| all.values().next())?;
        let mut found: Vec<Sheets> = widths
            .as_object()?
            .values()
            .filter_map(|s| {
                let n = |key: &str| s[key].as_i64().filter(|n| *n > 0);
                Some(Sheets {
                    width: n("Width")?,
                    height: n("Height")?,
                    across: n("TileWidth")?,
                    down: n("TileHeight")?,
                    count: n("ThumbnailCount")?,
                    interval_ms: n("Interval")?,
                })
            })
            .collect();
        found.sort_by_key(|s| s.width);
        let wide_enough = found.iter().find(|s| s.width >= WANTED);
        wide_enough.or(found.last()).copied()
    }

    pub fn tile(&self, at_ms: i64) -> Tile {
        let index = (at_ms / self.interval_ms).clamp(0, self.count - 1);
        let per = self.across * self.down;
        let place = index % per;
        Tile {
            sheet: index / per,
            x: self.width * (place % self.across),
            y: self.height * (place / self.across),
        }
    }

    /// A whole sheet's size.
    pub fn sheet_size(&self) -> (i64, i64) {
        (self.width * self.across, self.height * self.down)
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_moment_lands_on_its_sheet_and_tile() {
        let width = |w: i64| {
            json!({"Width": w, "Height": 180, "TileWidth": 2, "TileHeight": 2,
                "ThumbnailCount": 9, "Interval": 10_000})
        };
        let all = json!({"v1": {"160": width(160), "320": width(320)}});
        let sheets = Sheets::read(&all, "other").expect("sheets");
        assert_eq!((sheets.width, sheets.sheet_size()), (320, (640, 360)));
        assert_eq!(
            sheets.tile(70_000),
            Tile {
                sheet: 1,
                x: 320,
                y: 180
            }
        );
        assert_eq!(sheets.tile(9_000_000).sheet, 2);
        assert_eq!(Sheets::read(&json!({}), "v1"), None);
    }
}
