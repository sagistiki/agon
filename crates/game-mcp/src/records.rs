//! Game records: every game of the series can be saved as one JSON file, read back by a
//! model, and given an analysis afterwards. The store only knows files and a few shared
//! fields; what a record holds is each game's own business.
//!
//! Shared fields of a record (format "mcp-games.record/1"):
//! `game`, `id`, `started`, `saved`, `players`, `status`, `result`, `moves` (a list; each
//! entry has at least `ply`, `by`, `move`, `seconds`, `reason`) and `analysis` (null until a
//! model writes one).

use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};

pub const FORMAT: &str = "mcp-games.record/1";

/// A moment as UTC text: "2026-12-14T21:18:46Z".
pub fn utc(time: SystemTime) -> String {
    let secs = time
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64);
    let (days, rem) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    // Days since 1970-01-01 to a calendar date (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        rem / 3_600,
        rem % 3_600 / 60,
        rem % 60
    )
}

/// One saved game in a list.
#[derive(Clone, Debug, PartialEq)]
pub struct Summary {
    pub file: String,
    pub started: String,
    pub status: String,
    pub result: String,
    pub players: String,
    pub moves: usize,
    pub analysed: bool,
}

/// A folder of records of one game.
#[derive(Clone, Debug)]
pub struct Store {
    dir: PathBuf,
}

impl Store {
    pub fn new(dir: impl Into<PathBuf>) -> Store {
        Store { dir: dir.into() }
    }

    /// Where a game's records live: `$MCP_GAMES_DIR/<game>` when that is set, otherwise the
    /// user's own data folder ("Application Support/MCP Games" on a Mac).
    pub fn for_game(game: &str) -> Store {
        let root = match std::env::var_os("MCP_GAMES_DIR") {
            Some(dir) => PathBuf::from(dir),
            None => {
                let home = std::env::var_os("HOME")
                    .or_else(|| std::env::var_os("USERPROFILE"))
                    .map_or_else(std::env::temp_dir, PathBuf::from);
                if cfg!(target_os = "macos") {
                    home.join("Library/Application Support/MCP Games")
                } else {
                    home.join(".local/share/mcp-games")
                }
            }
        };
        Store::new(root.join(game))
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// A record's file name from its id: letters, digits, dashes and dots only.
    fn file_name(id: &str) -> String {
        let clean: String = id
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '.' { c } else { '-' })
            .collect();
        let clean = clean.trim_matches(['-', '.']).to_owned();
        let clean = if clean.is_empty() { "game".to_owned() } else { clean };
        if clean.ends_with(".json") {
            clean
        } else {
            format!("{clean}.json")
        }
    }

    /// The path of a record by its file name. Only names inside the folder are taken: no
    /// slashes, no way up.
    fn path_of(&self, file: &str) -> io::Result<PathBuf> {
        let name = Store::file_name(file);
        if file.contains(['/', '\\']) || file.contains("..") {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "a record is named by its file name alone",
            ));
        }
        Ok(self.dir.join(name))
    }

    /// Writes a record under its id (`record["id"]`), replacing an older save of the same
    /// game but keeping the analysis that save had if the new one has none.
    pub fn save(&self, record: &Value) -> io::Result<PathBuf> {
        std::fs::create_dir_all(&self.dir)?;
        let id = record.get("id").and_then(Value::as_str).unwrap_or("game");
        let path = self.dir.join(Store::file_name(id));
        let mut record = record.clone();
        if record.get("analysis").is_none_or(Value::is_null)
            && let Ok(old) = self.read_path(&path)
            && let Some(analysis) = old.get("analysis").filter(|a| !a.is_null())
        {
            record["analysis"] = analysis.clone();
        }
        let text = serde_json::to_string_pretty(&record).map_err(io::Error::other)?;
        // Written beside it and moved into place: a reader never sees half a file.
        let partial = path.with_extension("json.part");
        std::fs::write(&partial, text)?;
        std::fs::rename(&partial, &path)?;
        Ok(path)
    }

    fn read_path(&self, path: &Path) -> io::Result<Value> {
        let text = std::fs::read_to_string(path)?;
        serde_json::from_str(&text).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
    }

    pub fn read(&self, file: &str) -> io::Result<Value> {
        self.read_path(&self.path_of(file)?)
    }

    /// The saved games, newest first.
    pub fn list(&self) -> Vec<Summary> {
        let Ok(entries) = std::fs::read_dir(&self.dir) else {
            return Vec::new();
        };
        let mut out: Vec<Summary> = entries
            .filter_map(Result::ok)
            .filter(|e| e.path().extension().is_some_and(|x| x == "json"))
            .filter_map(|e| {
                let record = self.read_path(&e.path()).ok()?;
                let text = |key: &str| {
                    record
                        .get(key)
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_owned()
                };
                let players = record.get("players").map_or(String::new(), |players| {
                    players
                        .as_object()
                        .map(|sides| {
                            // By side's name: the same whether serde_json keeps the written order
                            // (Ruffle turns that on) or sorts its maps.
                            let mut sides: Vec<String> = sides
                                .iter()
                                .map(|(side, who)| {
                                    format!(
                                        "{side}: {}",
                                        who.get("name").and_then(Value::as_str).unwrap_or("?")
                                    )
                                })
                                .collect();
                            sides.sort();
                            sides.join(", ")
                        })
                        .unwrap_or_default()
                });
                Some(Summary {
                    file: e.file_name().to_string_lossy().into_owned(),
                    started: text("started"),
                    status: text("status"),
                    result: text("result"),
                    players,
                    moves: record
                        .get("moves")
                        .and_then(Value::as_array)
                        .map_or(0, Vec::len),
                    analysed: record.get("analysis").is_some_and(|a| !a.is_null()),
                })
            })
            .collect();
        out.sort_by(|a, b| b.started.cmp(&a.started).then(b.file.cmp(&a.file)));
        out
    }

    /// Writes a model's analysis into a saved record, with when and by whom.
    pub fn set_analysis(&self, file: &str, mut analysis: Value, by: &str) -> io::Result<PathBuf> {
        let path = self.path_of(file)?;
        let mut record = self.read_path(&path)?;
        if let Some(object) = analysis.as_object_mut() {
            object.insert("written".to_owned(), json!(utc(SystemTime::now())));
            object.insert("by".to_owned(), json!(by));
        }
        record["analysis"] = analysis;
        let text = serde_json::to_string_pretty(&record).map_err(io::Error::other)?;
        let partial = path.with_extension("json.part");
        std::fs::write(&partial, text)?;
        std::fs::rename(&partial, &path)?;
        Ok(path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn utc_text() {
        assert_eq!(utc(UNIX_EPOCH), "1970-01-01T00:00:00Z");
        assert_eq!(
            utc(UNIX_EPOCH + Duration::from_secs(1_797_283_126)),
            "2026-12-14T21:18:46Z"
        );
        assert_eq!(
            utc(UNIX_EPOCH + Duration::from_secs(951_782_400)),
            "2000-02-29T00:00:00Z"
        );
    }

    #[test]
    fn save_list_read_analyse() {
        let dir = std::env::temp_dir().join(format!("mcp-games-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let store = Store::new(&dir);
        assert!(store.list().is_empty());
        let record = json!({
            "format": FORMAT, "game": "chess", "id": "2026-12-14T21-18-46Z",
            "started": "2026-12-14T21:18:46Z", "status": "finished", "result": "1-0",
            "players": {"white": {"name": "Person"}, "black": {"name": "Claude"}},
            "moves": [{"ply": 1, "by": "person", "move": "e4", "seconds": 2.0, "reason": null}],
            "analysis": null,
        });
        let path = store.save(&record).unwrap();
        assert!(path.ends_with("2026-12-14T21-18-46Z.json"));
        let list = store.list();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].moves, 1);
        assert_eq!(list[0].players, "black: Claude, white: Person");
        assert!(!list[0].analysed);

        store
            .set_analysis(&list[0].file, json!({"summary": "Short."}), "Claude")
            .unwrap();
        let back = store.read("2026-12-14T21-18-46Z").unwrap();
        assert_eq!(back["analysis"]["summary"], "Short.");
        assert_eq!(back["analysis"]["by"], "Claude");
        // Saving the game again keeps the analysis it had.
        store.save(&record).unwrap();
        assert!(store.list()[0].analysed);
        // No way out of the folder.
        assert!(store.read("../secrets").is_err());
        assert!(store.read("nope").is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
