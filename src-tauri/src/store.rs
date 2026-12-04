use std::fs;
use std::path::{Path, PathBuf};

use crate::models::{FavoritesConfig, FootballMatch};

pub fn normalize_name(value: &str) -> String {
    value.trim().to_lowercase()
}

pub fn is_team_favorite(config: &FavoritesConfig, team_name: &str) -> bool {
    let target = normalize_name(team_name);
    if target.is_empty() {
        return false;
    }
    config.favorite_teams.iter().any(|fav| {
        let f = normalize_name(fav);
        !f.is_empty() && (target == f || target.contains(&f) || f.contains(&target))
    })
}

pub fn is_match_favorite(config: &FavoritesConfig, m: &FootballMatch) -> bool {
    is_team_favorite(config, &m.home_team)
        || is_team_favorite(config, &m.away_team)
        || is_team_favorite(config, &m.home_short)
        || is_team_favorite(config, &m.away_short)
}

pub struct FavoritesStore {
    path: PathBuf,
}

impl FavoritesStore {
    pub fn new(app_dir: &Path) -> Self {
        Self {
            path: app_dir.join("favorites.json"),
        }
    }

    pub fn load(&self) -> FavoritesConfig {
        if let Ok(raw) = fs::read_to_string(&self.path) {
            if let Ok(cfg) = serde_json::from_str::<FavoritesConfig>(&raw) {
                return cfg;
            }
        }
        FavoritesConfig::default()
    }

    pub fn save(&self, config: &FavoritesConfig) -> Result<(), String> {
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let json = serde_json::to_string_pretty(config).map_err(|e| e.to_string())?;
        fs::write(&self.path, json).map_err(|e| e.to_string())
    }
}
