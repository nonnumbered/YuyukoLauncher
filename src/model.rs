use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum GameKind {
    Mainline,
    Spinoff,
    Fighting,
    Custom,
}

impl GameKind {
    pub fn label(self) -> &'static str {
        match self {
            GameKind::Mainline => "Mainline",
            GameKind::Spinoff => "Spin-off",
            GameKind::Fighting => "Fighting",
            GameKind::Custom => "Custom",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilterTab {
    All,
    Favorites,
    Mainline,
    Spinoff,
    Fighting,
    Custom,
}

impl FilterTab {
    pub const ALL: [FilterTab; 6] = [
        FilterTab::All,
        FilterTab::Favorites,
        FilterTab::Mainline,
        FilterTab::Spinoff,
        FilterTab::Fighting,
        FilterTab::Custom,
    ];

    pub fn label(self) -> &'static str {
        match self {
            FilterTab::All => "All",
            FilterTab::Favorites => "Favorites",
            FilterTab::Mainline => "Mainline",
            FilterTab::Spinoff => "Spin-offs",
            FilterTab::Fighting => "Fighting",
            FilterTab::Custom => "Custom",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SortMode {
    SeriesOrder,
    Title,
    MostPlayed,
    RecentlyPlayed,
}

impl SortMode {
    pub const ALL: [SortMode; 4] = [
        SortMode::SeriesOrder,
        SortMode::Title,
        SortMode::MostPlayed,
        SortMode::RecentlyPlayed,
    ];

    pub fn label(self) -> &'static str {
        match self {
            SortMode::SeriesOrder => "Series",
            SortMode::Title => "Title",
            SortMode::MostPlayed => "Most Played",
            SortMode::RecentlyPlayed => "Recent",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ViewMode {
    Grid,
    List,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThemeVariant {
    Hakugyokurou,
    SaigyouTwilight,
}

impl ThemeVariant {
    pub fn label(self) -> &'static str {
        match self {
            ThemeVariant::Hakugyokurou => "Hakugyokurou (Day)",
            ThemeVariant::SaigyouTwilight => "Saigyou Twilight",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameEntry {
    pub id: String,
    pub code: String,
    pub title: String,
    pub subtitle: String,
    pub japanese_title: String,
    pub year: u16,
    pub kind: GameKind,
    pub description: String,
    pub sort_order: u32,
    #[serde(default)]
    pub accent_shift: f32,
    #[serde(default)]
    pub exe_path: Option<String>,
    #[serde(default)]
    pub custom_exe_path: Option<String>,
    #[serde(default)]
    pub vpatch_path: Option<String>,
    #[serde(default)]
    pub use_vpatch: bool,
    #[serde(default)]
    pub use_thcrap: bool,
    #[serde(default)]
    pub thcrap_game_id: String,
    #[serde(default)]
    pub launch_args: String,
    #[serde(default)]
    pub favorite: bool,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub play_count: u32,
    #[serde(default)]
    pub total_play_secs: u64,
    #[serde(default)]
    pub last_played_unix: Option<u64>,
    #[serde(default)]
    pub exe_hints: Vec<String>,
    #[serde(default)]
    pub is_custom: bool,
}

#[derive(Debug, Clone, Default)]
pub struct GamePathStatus {
    pub exe_exists: bool,
    pub has_custom_exe: bool,
    pub game_dir: Option<PathBuf>,
}

impl GameEntry {
    pub fn is_configured(&self) -> bool {
        self.exe_path
            .as_deref()
            .is_some_and(|p| !p.trim().is_empty())
    }

    pub fn probe_path_status(&self) -> GamePathStatus {
        let exe_exists = self.exe_exists();
        let game_dir = self.game_dir();
        let has_custom_exe = self.effective_custom_exe().is_some();
        GamePathStatus {
            exe_exists,
            has_custom_exe,
            game_dir,
        }
    }

    pub fn build_search_haystack(&self) -> String {
        let mut s = String::with_capacity(
            self.code.len()
                + self.title.len()
                + self.subtitle.len()
                + self.japanese_title.len()
                + self.description.len()
                + self.notes.len()
                + 32,
        );
        s.push_str(&self.code.to_lowercase());
        s.push(' ');
        s.push_str(&self.title.to_lowercase());
        s.push(' ');
        s.push_str(&self.subtitle.to_lowercase());
        s.push(' ');
        s.push_str(&self.japanese_title.to_lowercase());
        s.push(' ');
        s.push_str(&self.description.to_lowercase());
        s.push(' ');
        s.push_str(&self.year.to_string());
        for t in &self.tags {
            s.push(' ');
            s.push_str(&t.to_lowercase());
        }
        if !self.notes.is_empty() {
            s.push(' ');
            s.push_str(&self.notes.to_lowercase());
        }
        s
    }

    pub fn exe_exists(&self) -> bool {
        self.exe_path
            .as_deref()
            .filter(|p| !p.trim().is_empty())
            .is_some_and(|p| PathBuf::from(p).is_file())
    }

    #[allow(dead_code)]
    pub fn has_custom_exe(&self) -> bool {
        self.custom_exe_path
            .as_deref()
            .filter(|p| !p.trim().is_empty())
            .is_some_and(|p| PathBuf::from(p).is_file())
            || self.detected_sibling("custom.exe").is_some()
    }

    pub fn effective_custom_exe(&self) -> Option<PathBuf> {
        if let Some(p) = self.custom_exe_path.as_deref().filter(|s| !s.trim().is_empty()) {
            let pb = PathBuf::from(p);
            if pb.is_file() {
                return Some(pb);
            }
        }
        self.detected_sibling("custom.exe")
    }

    pub fn effective_vpatch_exe(&self) -> Option<PathBuf> {
        if let Some(p) = self.vpatch_path.as_deref().filter(|s| !s.trim().is_empty()) {
            let pb = PathBuf::from(p);
            if pb.is_file() {
                return Some(pb);
            }
        }
        self.detected_sibling("vpatch.exe")
    }

    pub fn game_dir(&self) -> Option<PathBuf> {
        self.exe_path
            .as_deref()
            .filter(|p| !p.trim().is_empty())
            .and_then(|p| PathBuf::from(p).parent().map(PathBuf::from))
    }

    fn detected_sibling(&self, filename: &str) -> Option<PathBuf> {
        let dir = self.game_dir()?;
        let candidate = dir.join(filename);
        if candidate.is_file() {
            Some(candidate)
        } else {
            None
        }
    }

    #[allow(dead_code)]
    pub fn matches_query(&self, query: &str) -> bool {
        let q = query.trim().to_lowercase();
        if q.is_empty() {
            return true;
        }
        self.code.to_lowercase().contains(&q)
            || self.title.to_lowercase().contains(&q)
            || self.subtitle.to_lowercase().contains(&q)
            || self.japanese_title.to_lowercase().contains(&q)
            || self.description.to_lowercase().contains(&q)
            || self.year.to_string().contains(&q)
            || self.tags.iter().any(|t| t.to_lowercase().contains(&q))
            || self.notes.to_lowercase().contains(&q)
    }

    pub fn matches_filter(&self, tab: FilterTab) -> bool {
        match tab {
            FilterTab::All => true,
            FilterTab::Favorites => self.favorite,
            FilterTab::Mainline => self.kind == GameKind::Mainline,
            FilterTab::Spinoff => self.kind == GameKind::Spinoff,
            FilterTab::Fighting => self.kind == GameKind::Fighting,
            FilterTab::Custom => self.kind == GameKind::Custom || self.is_custom,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LauncherConfig {
    pub version: u32,
    pub theme: ThemeVariant,
    pub view_mode: ViewMode,
    pub sort_mode: SortMode,
    #[serde(default = "default_true")]
    pub show_particles: bool,
    #[serde(default)]
    pub hide_unconfigured: bool,
    #[serde(default)]
    pub thcrap_loader_path: Option<String>,
    #[serde(default = "default_thcrap_config")]
    pub thcrap_config_name: String,
    #[serde(default)]
    pub scan_directories: Vec<String>,
    #[serde(default)]
    pub selected_game_id: Option<String>,
    pub games: Vec<GameEntry>,
}

fn default_true() -> bool {
    true
}

fn default_thcrap_config() -> String {
    "en.js".to_string()
}

impl Default for LauncherConfig {
    fn default() -> Self {
        Self {
            version: 1,
            theme: ThemeVariant::Hakugyokurou,
            view_mode: ViewMode::Grid,
            sort_mode: SortMode::SeriesOrder,
            show_particles: true,
            hide_unconfigured: false,
            thcrap_loader_path: None,
            thcrap_config_name: default_thcrap_config(),
            scan_directories: Vec::new(),
            selected_game_id: Some("th07".to_string()),
            games: crate::catalog::default_catalog(),
        }
    }
}

impl LauncherConfig {
    pub fn config_path() -> PathBuf {
        if let Some(appdata) = std::env::var_os("APPDATA") {
            let dir = PathBuf::from(appdata).join("YuyukoLauncher");
            let _ = std::fs::create_dir_all(&dir);
            return dir.join("library.json");
        }
        PathBuf::from("yuyuko_launcher.json")
    }

    pub fn load() -> Self {
        let path = Self::config_path();
        if let Ok(raw) = std::fs::read_to_string(&path) {
            if let Ok(mut cfg) = serde_json::from_str::<LauncherConfig>(&raw) {
                cfg.merge_missing_catalog_entries();
                return cfg;
            }
        }
        // Fallback to legacy config folder if present
        if let Some(appdata) = std::env::var_os("APPDATA") {
            let legacy = PathBuf::from(appdata)
                .join("YuyukoTouhouLauncher")
                .join("library.json");
            if let Ok(raw) = std::fs::read_to_string(&legacy) {
                if let Ok(mut cfg) = serde_json::from_str::<LauncherConfig>(&raw) {
                    cfg.merge_missing_catalog_entries();
                    return cfg;
                }
            }
        }
        Self::default()
    }

    pub fn save(&self) -> Result<(), String> {
        let path = Self::config_path();
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| format!("Failed to create config folder: {e}"))?;
        }
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| format!("Failed to serialize config: {e}"))?;
        let tmp_path = path.with_extension("json.tmp");
        if std::fs::write(&tmp_path, &json).is_ok() {
            if std::fs::rename(&tmp_path, &path).is_ok() {
                return Ok(());
            }
            let _ = std::fs::remove_file(&tmp_path);
        }
        std::fs::write(&path, json).map_err(|e| format!("Failed to save config: {e}"))
    }

    fn merge_missing_catalog_entries(&mut self) {
        let defaults = crate::catalog::default_catalog();
        for entry in defaults {
            if !self.games.iter().any(|g| g.id == entry.id) {
                self.games.push(entry);
            }
        }
    }
}

pub fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn format_playtime(secs: u64) -> String {
    if secs == 0 {
        return "0m".to_string();
    }
    let hours = secs / 3600;
    let mins = (secs % 3600) / 60;
    if hours > 0 {
        format!("{hours}h {mins:02}m")
    } else if mins > 0 {
        format!("{mins}m")
    } else {
        "<1m".to_string()
    }
}

pub fn format_relative_time(unix: Option<u64>) -> String {
    let Some(ts) = unix else {
        return "Never".to_string();
    };
    let now = now_unix();
    let diff = now.saturating_sub(ts);
    if diff < 60 {
        "Just now".to_string()
    } else if diff < 3600 {
        format!("{}m ago", diff / 60)
    } else if diff < 86_400 {
        format!("{}h ago", diff / 3600)
    } else if diff < 86_400 * 30 {
        format!("{}d ago", diff / 86_400)
    } else {
        format!("{}mo ago", diff / (86_400 * 30))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_haystack_matches_all_fields() {
        let catalog = crate::catalog::default_catalog();
        let pcb = catalog.iter().find(|g| g.id == "th07").expect("th07 present");
        let haystack = pcb.build_search_haystack();
        assert!(haystack.contains("th07"));
        assert!(haystack.contains("perfect cherry blossom"));
        assert!(haystack.contains("東方妖々夢"));
        assert!(haystack.contains("yuyuko"));
        assert!(haystack.contains("2003"));
    }

    #[test]
    fn format_playtime_handles_edges() {
        assert_eq!(format_playtime(0), "0m");
        assert_eq!(format_playtime(45), "<1m");
        assert_eq!(format_playtime(600), "10m");
        assert_eq!(format_playtime(3665), "1h 01m");
    }

    #[test]
    fn default_config_roundtrips_json() {
        let cfg = LauncherConfig::default();
        let json = serde_json::to_string(&cfg).expect("serialize");
        let parsed: LauncherConfig = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(parsed.games.len(), cfg.games.len());
        assert_eq!(parsed.theme, cfg.theme);
    }
}
