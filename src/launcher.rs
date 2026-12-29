use crate::model::GameEntry;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::time::Instant;

pub struct RunningProcess {
    pub game_id: String,
    pub game_title: String,
    pub child: Child,
    pub started_at: Instant,
}

pub enum LaunchMode {
    Game,
    CustomConfig,
    Thcrap,
}

pub fn launch_entry(
    entry: &GameEntry,
    mode: LaunchMode,
    thcrap_loader: Option<&str>,
    thcrap_config: &str,
) -> Result<Option<RunningProcess>, String> {
    match mode {
        LaunchMode::Game => {
            if entry.use_thcrap {
                if let Some(loader) = thcrap_loader.filter(|s| !s.trim().is_empty()) {
                    return launch_thcrap(entry, loader, thcrap_config);
                }
            }

            if entry.use_vpatch {
                if let Some(vpatch) = entry.effective_vpatch_exe() {
                    let cwd = vpatch
                        .parent()
                        .map(PathBuf::from)
                        .or_else(|| entry.game_dir());
                    let mut cmd = Command::new(&vpatch);
                    if let Some(dir) = cwd {
                        cmd.current_dir(dir);
                    }
                    let child = cmd
                        .spawn()
                        .map_err(|e| format!("Could not launch vpatch.exe: {e}"))?;
                    return Ok(Some(RunningProcess {
                        game_id: entry.id.clone(),
                        game_title: entry.title.clone(),
                        child,
                        started_at: Instant::now(),
                    }));
                }
            }

            let exe_str = entry
                .exe_path
                .as_deref()
                .filter(|s| !s.trim().is_empty())
                .ok_or_else(|| "No executable path configured for this game yet.".to_string())?;
            let exe = PathBuf::from(exe_str);
            if !exe.is_file() {
                return Err(format!("Executable not found:\n{}", exe.display()));
            }

            let mut cmd = Command::new(&exe);
            if let Some(dir) = exe.parent() {
                cmd.current_dir(dir);
            }
            for arg in split_args(&entry.launch_args) {
                cmd.arg(arg);
            }

            let child = cmd
                .spawn()
                .map_err(|e| format!("Failed to launch {}: {e}", exe.display()))?;

            Ok(Some(RunningProcess {
                game_id: entry.id.clone(),
                game_title: entry.title.clone(),
                child,
                started_at: Instant::now(),
            }))
        }
        LaunchMode::CustomConfig => {
            let custom = entry
                .effective_custom_exe()
                .ok_or_else(|| "custom.exe was not found in this game's folder.".to_string())?;
            let mut cmd = Command::new(&custom);
            if let Some(dir) = custom.parent() {
                cmd.current_dir(dir);
            }
            cmd.spawn()
                .map_err(|e| format!("Failed to launch custom.exe: {e}"))?;
            Ok(None)
        }
        LaunchMode::Thcrap => {
            let loader = thcrap_loader
                .filter(|s| !s.trim().is_empty())
                .ok_or_else(|| "Configure thcrap_loader.exe in Settings first.".to_string())?;
            launch_thcrap(entry, loader, thcrap_config)
        }
    }
}

fn launch_thcrap(
    entry: &GameEntry,
    loader_str: &str,
    thcrap_config: &str,
) -> Result<Option<RunningProcess>, String> {
    let loader = PathBuf::from(loader_str);
    if !loader.is_file() {
        return Err(format!("thcrap loader not found:\n{}", loader.display()));
    }
    let cfg = if thcrap_config.trim().is_empty() {
        "en.js"
    } else {
        thcrap_config.trim()
    };
    let game_id = if entry.thcrap_game_id.trim().is_empty() {
        entry.id.as_str()
    } else {
        entry.thcrap_game_id.trim()
    };

    let mut cmd = Command::new(&loader);
    if let Some(dir) = loader.parent() {
        cmd.current_dir(dir);
    }
    cmd.arg(cfg).arg(game_id);

    let child = cmd
        .spawn()
        .map_err(|e| format!("Failed to launch via thcrap: {e}"))?;

    Ok(Some(RunningProcess {
        game_id: entry.id.clone(),
        game_title: entry.title.clone(),
        child,
        started_at: Instant::now(),
    }))
}

pub fn open_folder(path: &Path) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        Command::new("explorer")
            .arg(path)
            .spawn()
            .map_err(|e| format!("Failed to open folder: {e}"))?;
        Ok(())
    }
    #[cfg(not(target_os = "windows"))]
    {
        Command::new("xdg-open")
            .arg(path)
            .spawn()
            .map_err(|e| format!("Failed to open folder: {e}"))?;
        Ok(())
    }
}

#[derive(Debug, Clone)]
pub struct ScanTarget {
    pub id: String,
    pub code: String,
    pub exe_hints: Vec<String>,
    pub is_custom: bool,
}

impl From<&GameEntry> for ScanTarget {
    fn from(g: &GameEntry) -> Self {
        Self {
            id: g.id.clone(),
            code: g.code.clone(),
            exe_hints: g.exe_hints.clone(),
            is_custom: g.is_custom,
        }
    }
}

#[derive(Debug, Clone)]
pub struct ScanMatch {
    pub game_id: String,
    pub exe_path: String,
    pub custom_exe_path: Option<String>,
    pub vpatch_path: Option<String>,
}

#[derive(Debug, Clone)]
pub struct AsyncScanResult {
    pub folder: PathBuf,
    pub exes_scanned: usize,
    pub matches: Vec<ScanMatch>,
}

pub fn compute_scan_matches(root: &Path, targets: &[ScanTarget]) -> AsyncScanResult {
    let mut files = Vec::new();
    collect_executables(root, 0, 5, &mut files);

    // Precompute lowercase file names once instead of repeating per target & hint
    let indexed_files: Vec<(PathBuf, String)> = files
        .into_iter()
        .filter_map(|p| {
            let fname = p.file_name()?.to_str()?.to_lowercase();
            Some((p, fname))
        })
        .collect();

    let mut matches = Vec::new();

    for target in targets {
        if target.is_custom {
            continue;
        }
        let mut found: Option<&PathBuf> = None;

        for hint in &target.exe_hints {
            let hint_lower = hint.to_lowercase();
            if let Some((path, _)) = indexed_files.iter().find(|(_, fl)| *fl == hint_lower) {
                found = Some(path);
                break;
            }
        }

        // Secondary fallback: match executable stem equal to exact code (e.g. "th07" or "th07e")
        if found.is_none() {
            let code_lower = target.code.to_lowercase().replace('.', "");
            let code_e = format!("{code_lower}e");
            if let Some((path, _)) = indexed_files.iter().find(|(_, fl)| {
                if fl == "custom.exe"
                    || fl == "vpatch.exe"
                    || fl.contains("unins")
                    || fl.contains("setup")
                    || fl.contains("config")
                    || fl.contains("update")
                {
                    return false;
                }
                let stem = fl.trim_end_matches(".exe");
                stem == code_lower || stem == code_e
            }) {
                found = Some(path);
            }
        }

        if let Some(path) = found {
            let mut custom_exe_path = None;
            let mut vpatch_path = None;
            if let Some(dir) = path.parent() {
                let custom = dir.join("custom.exe");
                if custom.is_file() {
                    custom_exe_path = Some(custom.to_string_lossy().to_string());
                }
                let vpatch = dir.join("vpatch.exe");
                if vpatch.is_file() {
                    vpatch_path = Some(vpatch.to_string_lossy().to_string());
                }
            }
            matches.push(ScanMatch {
                game_id: target.id.clone(),
                exe_path: path.to_string_lossy().to_string(),
                custom_exe_path,
                vpatch_path,
            });
        }
    }

    AsyncScanResult {
        folder: root.to_path_buf(),
        exes_scanned: indexed_files.len(),
        matches,
    }
}

pub fn apply_scan_matches(
    games: &mut [GameEntry],
    exes_scanned: usize,
    matches: Vec<ScanMatch>,
) -> ScanSummary {
    let mut matched = 0usize;
    let mut updated = 0usize;

    for m in matches {
        if let Some(game) = games.iter_mut().find(|g| g.id == m.game_id) {
            let already_same = game.exe_path.as_deref() == Some(m.exe_path.as_str());
            if !already_same {
                let was_empty = !game.is_configured();
                game.exe_path = Some(m.exe_path);
                if m.custom_exe_path.is_some() {
                    game.custom_exe_path = m.custom_exe_path;
                }
                if m.vpatch_path.is_some() {
                    game.vpatch_path = m.vpatch_path;
                }
                if was_empty {
                    matched += 1;
                } else {
                    updated += 1;
                }
            }
        }
    }

    ScanSummary {
        exes_scanned,
        newly_linked: matched,
        updated,
    }
}

#[allow(dead_code)]
pub fn scan_directory_for_games(root: &Path, games: &mut [GameEntry]) -> ScanSummary {
    let targets: Vec<ScanTarget> = games.iter().map(ScanTarget::from).collect();
    let res = compute_scan_matches(root, &targets);
    apply_scan_matches(games, res.exes_scanned, res.matches)
}

pub struct ScanSummary {
    pub exes_scanned: usize,
    pub newly_linked: usize,
    pub updated: usize,
}

fn collect_executables(dir: &Path, depth: usize, max_depth: usize, out: &mut Vec<PathBuf>) {
    if depth > max_depth {
        return;
    }
    let Ok(read_dir) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in read_dir.flatten() {
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        let path = entry.path();
        if file_type.is_dir() {
            if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                if name.starts_with('.')
                    || name.starts_with('$')
                    || name.eq_ignore_ascii_case("node_modules")
                    || name.eq_ignore_ascii_case("System Volume Information")
                {
                    continue;
                }
            }
            collect_executables(&path, depth + 1, max_depth, out);
        } else if file_type.is_file()
            && path
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("exe"))
        {
            out.push(path);
        }
    }
}

pub(crate) fn split_args(raw: &str) -> Vec<String> {
    let mut args = Vec::new();
    let mut current = String::new();
    let mut in_quotes = false;
    for ch in raw.chars() {
        match ch {
            '"' => in_quotes = !in_quotes,
            c if c.is_whitespace() && !in_quotes => {
                if !current.is_empty() {
                    args.push(std::mem::take(&mut current));
                }
            }
            c => current.push(c),
        }
    }
    if !current.is_empty() {
        args.push(current);
    }
    args
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn split_args_handles_quotes_and_spaces() {
        assert_eq!(
            split_args("-window --dir \"C:\\Touhou Games\\TH07\" -fps"),
            vec!["-window", "--dir", "C:\\Touhou Games\\TH07", "-fps"]
        );
        assert!(split_args("   ").is_empty());
    }

    #[test]
    fn async_scan_finds_games_and_siblings() {
        let tmp = std::env::temp_dir().join(format!("yuyuko_scan_test_{}", std::process::id()));
        let th07_dir = tmp.join("Touhou 07");
        let hidden_dir = tmp.join(".git");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&th07_dir).unwrap();
        std::fs::create_dir_all(&hidden_dir).unwrap();

        std::fs::write(th07_dir.join("th07.exe"), b"").unwrap();
        std::fs::write(th07_dir.join("custom.exe"), b"").unwrap();
        std::fs::write(th07_dir.join("vpatch.exe"), b"").unwrap();
        // Should be skipped because it's inside `.git`
        std::fs::write(hidden_dir.join("th06.exe"), b"").unwrap();

        let mut games = crate::catalog::default_catalog();
        let targets: Vec<ScanTarget> = games.iter().map(ScanTarget::from).collect();
        let res = compute_scan_matches(&tmp, &targets);
        assert_eq!(res.exes_scanned, 3);
        assert_eq!(res.matches.len(), 1);
        assert_eq!(res.matches[0].game_id, "th07");
        assert!(res.matches[0].custom_exe_path.is_some());
        assert!(res.matches[0].vpatch_path.is_some());

        let summary = apply_scan_matches(&mut games, res.exes_scanned, res.matches);
        assert_eq!(summary.newly_linked, 1);
        assert_eq!(summary.updated, 0);

        let th07 = games.iter().find(|g| g.id == "th07").unwrap();
        assert!(th07.probe_path_status().exe_exists);
        assert!(th07.probe_path_status().has_custom_exe);

        let _ = std::fs::remove_dir_all(&tmp);
    }
}
