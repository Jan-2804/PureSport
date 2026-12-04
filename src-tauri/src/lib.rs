pub mod models;
pub mod services;
pub mod store;

use std::sync::Mutex;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_notification::NotificationExt;

use crate::models::{F1Bundle, FavoritesConfig, FootballLeague, FootballLeagueBundle};
use crate::services::{espn, jolpica_f1, openligadb};
use crate::store::FavoritesStore;

pub struct AppState {
    pub store: FavoritesStore,
    pub config: Mutex<FavoritesConfig>,
}

#[tauri::command]
fn get_favorites(state: State<'_, AppState>) -> FavoritesConfig {
    state.config.lock().map(|c| c.clone()).unwrap_or_default()
}

#[tauri::command]
fn save_favorites(config: FavoritesConfig, state: State<'_, AppState>) -> Result<FavoritesConfig, String> {
    state.store.save(&config)?;
    if let Ok(mut guard) = state.config.lock() {
        *guard = config.clone();
    }
    Ok(config)
}

#[tauri::command]
async fn fetch_league_bundle(league: FootballLeague) -> Result<FootballLeagueBundle, String> {
    if league.is_openligadb() {
        let (matches_res, standings_res, teams_res) = tokio::join!(
            openligadb::fetch_matches(league),
            openligadb::fetch_standings(league),
            openligadb::fetch_teams(league),
        );
        Ok(FootballLeagueBundle {
            league,
            matches: matches_res.unwrap_or_else(|e| {
                eprintln!("[PureSport] Failed to fetch matches for {}: {e}", league.shortcut());
                Vec::new()
            }),
            standings: standings_res.unwrap_or_else(|e| {
                eprintln!("[PureSport] Failed to fetch standings for {}: {e}", league.shortcut());
                Vec::new()
            }),
            teams: teams_res.unwrap_or_else(|e| {
                eprintln!("[PureSport] Failed to fetch teams for {}: {e}", league.shortcut());
                Vec::new()
            }),
        })
    } else {
        let (matches_res, standings_res) =
            tokio::join!(espn::fetch_ucl_matches(), espn::fetch_ucl_standings());
        Ok(FootballLeagueBundle {
            league,
            matches: matches_res.unwrap_or_else(|e| {
                eprintln!("[PureSport] Failed to fetch UCL matches: {e}");
                Vec::new()
            }),
            standings: standings_res.unwrap_or_else(|e| {
                eprintln!("[PureSport] Failed to fetch UCL standings: {e}");
                Vec::new()
            }),
            teams: Vec::new(),
        })
    }
}

#[tauri::command]
async fn fetch_all_football(leagues: Vec<FootballLeague>) -> Result<Vec<FootballLeagueBundle>, String> {
    let mut handles = Vec::with_capacity(leagues.len());
    for league in leagues {
        handles.push(tokio::spawn(async move { fetch_league_bundle(league).await }));
    }
    let mut bundles = Vec::new();
    for handle in handles {
        if let Ok(Ok(bundle)) = handle.await {
            bundles.push(bundle);
        }
    }
    Ok(bundles)
}

#[tauri::command]
async fn fetch_f1_data() -> Result<F1Bundle, String> {
    Ok(jolpica_f1::fetch_f1_bundle().await)
}

#[tauri::command]
fn send_notification(app: AppHandle, title: String, body: String) -> Result<(), String> {
    app.notification()
        .builder()
        .title(title)
        .body(body)
        .show()
        .map_err(|e| e.to_string())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_notification::init())
        .setup(|app| {
            let app_dir = app
                .path()
                .app_data_dir()
                .unwrap_or_else(|_| std::env::temp_dir().join("puresport"));
            let store = FavoritesStore::new(&app_dir);
            let config = store.load();
            app.manage(AppState {
                store,
                config: Mutex::new(config),
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_favorites,
            save_favorites,
            fetch_league_bundle,
            fetch_all_football,
            fetch_f1_data,
            send_notification,
        ])
        .run(tauri::generate_context!())
        .expect("error while running PureSport");
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{TimeZone, Utc};
    use crate::models::MatchStatus;
    use crate::store::{is_match_favorite, is_team_favorite};

    #[test]
    fn test_openligadb_match_decoding() {
        let json = r#"[
          {
            "matchID": 12345,
            "matchDateTimeUTC": "2026-12-05T14:30:00Z",
            "matchIsFinished": true,
            "group": { "groupName": "13. Spieltag" },
            "team1": { "teamId": 40, "teamName": "FC Bayern München", "shortName": "Bayern", "teamIconUrl": null },
            "team2": { "teamId": 7, "teamName": "Borussia Dortmund", "shortName": "BVB", "teamIconUrl": null },
            "matchResults": [
              { "resultTypeID": 1, "resultOrderID": 1, "pointsTeam1": 1, "pointsTeam2": 0 },
              { "resultTypeID": 2, "resultOrderID": 2, "pointsTeam1": 2, "pointsTeam2": 1 }
            ],
            "goals": [
              { "goalID": 1, "goalGetterName": "Harry Kane", "matchMinute": 12, "scoreTeam1": 1, "scoreTeam2": 0, "isPenalty": false, "isOwnGoal": false }
            ]
          }
        ]"#;

        let now = Utc.with_ymd_and_hms(2026, 12, 5, 18, 0, 0).unwrap();
        let matches = openligadb::decode_matches(json, FootballLeague::Bl1, now).unwrap();
        assert_eq!(matches.len(), 1);
        assert_eq!(matches[0].home_short, "Bayern");
        assert_eq!(matches[0].away_short, "BVB");
        assert_eq!(matches[0].home_score, Some(2));
        assert_eq!(matches[0].away_score, Some(1));
        assert_eq!(matches[0].status, MatchStatus::Finished);
        assert_eq!(matches[0].goals[0].scorer_name, "Harry Kane");
    }

    #[test]
    fn test_jolpica_f1_calendar_decoding() {
        let json = r#"{
          "MRData": {
            "RaceTable": {
              "Races": [
                {
                  "season": "2026",
                  "round": "1",
                  "raceName": "Australian Grand Prix",
                  "Circuit": {
                    "circuitName": "Albert Park Grand Prix Circuit",
                    "Location": { "locality": "Melbourne", "country": "Australia" }
                  },
                  "date": "2026-03-08",
                  "time": "04:00:00Z",
                  "Qualifying": { "date": "2026-03-07", "time": "05:00:00Z" }
                }
              ]
            }
          }
        }"#;

        let races = jolpica_f1::decode_calendar(json).unwrap();
        assert_eq!(races.len(), 1);
        assert_eq!(races[0].race_name, "Australian Grand Prix");
        assert_eq!(races[0].sessions.len(), 2);
        assert_eq!(races[0].sessions[0].name, "Qualifying");
        assert_eq!(races[0].sessions[1].name, "Rennen");
    }

    #[test]
    fn test_favorites_matching_and_persistence() {
        let mut cfg = FavoritesConfig::default();
        cfg.favorite_teams.push("FC Bayern München".to_string());

        assert!(is_team_favorite(&cfg, "FC Bayern München"));
        assert!(is_team_favorite(&cfg, "Bayern"));
        assert!(!is_team_favorite(&cfg, "Borussia Dortmund"));

        let tmp = std::env::temp_dir().join("puresport_test_store");
        let _ = std::fs::remove_dir_all(&tmp);
        let store = FavoritesStore::new(&tmp);
        store.save(&cfg).unwrap();
        let loaded = store.load();
        assert_eq!(loaded.favorite_teams, vec!["FC Bayern München"]);

        let sample_match = crate::models::FootballMatch {
            id: "1".into(),
            league: FootballLeague::Bl1,
            league_name: "Bundesliga".into(),
            home_team: "FC Bayern München".into(),
            away_team: "RB Leipzig".into(),
            home_short: "Bayern".into(),
            away_short: "Leipzig".into(),
            home_icon_url: None,
            away_icon_url: None,
            home_score: None,
            away_score: None,
            kickoff_iso: "2026-12-06T14:30:00Z".into(),
            status: MatchStatus::Upcoming,
            status_detail: None,
            matchday_label: "13. Spieltag".into(),
            goals: vec![],
        };
        assert!(is_match_favorite(&loaded, &sample_match));
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn test_season_year() {
        let dec = Utc.with_ymd_and_hms(2026, 12, 4, 12, 0, 0).unwrap();
        let feb = Utc.with_ymd_and_hms(2026, 2, 15, 12, 0, 0).unwrap();
        assert_eq!(services::current_football_season_year(dec), 2026);
        assert_eq!(services::current_football_season_year(feb), 2025);
    }

    #[test]
    fn test_espn_matches_and_standings_decoding() {
        let matches_json = r#"{
          "events": [
            {
              "id": "7001",
              "date": "2026-12-09T20:00Z",
              "competitions": [
                {
                  "date": "2026-12-09T20:00Z",
                  "status": {
                    "displayClock": "67'",
                    "type": { "state": "in", "shortDetail": "67'" }
                  },
                  "competitors": [
                    {
                      "homeAway": "home",
                      "score": "2",
                      "team": { "id": "10", "displayName": "Real Madrid", "shortDisplayName": "Real Madrid", "abbreviation": "RMA", "logo": null }
                    },
                    {
                      "homeAway": "away",
                      "score": "1",
                      "team": { "id": "20", "displayName": "FC Bayern München", "shortDisplayName": "Bayern", "abbreviation": "FCB", "logo": null }
                    }
                  ]
                }
              ]
            }
          ]
        }"#;

        let matches = espn::decode_matches(matches_json).unwrap();
        assert_eq!(matches.len(), 1);
        assert_eq!(matches[0].status, MatchStatus::Live);
        assert_eq!(matches[0].home_score, Some(2));
        assert_eq!(matches[0].away_score, Some(1));
        assert_eq!(matches[0].status_detail.as_deref(), Some("67'"));

        let standings_json = r#"{
          "children": [
            {
              "standings": {
                "entries": [
                  {
                    "team": { "id": "10", "displayName": "Liverpool", "shortDisplayName": "Liverpool", "abbreviation": "LIV" },
                    "stats": [
                      { "name": "rank", "value": 1.0 },
                      { "name": "gamesPlayed", "value": 5.0 },
                      { "name": "wins", "value": 5.0 },
                      { "name": "ties", "value": 0.0 },
                      { "name": "losses", "value": 0.0 },
                      { "name": "pointsFor", "value": 12.0 },
                      { "name": "pointsAgainst", "value": 1.0 },
                      { "name": "pointDifferential", "value": 11.0 },
                      { "name": "points", "value": 15.0 }
                    ]
                  }
                ]
              }
            }
          ]
        }"#;

        let standings = espn::decode_standings(standings_json).unwrap();
        assert_eq!(standings.len(), 1);
        assert_eq!(standings[0].position, 1);
        assert_eq!(standings[0].points, 15);
        assert_eq!(standings[0].goal_difference, 11);
    }

    #[test]
    fn test_jolpica_f1_standings_and_results_decoding() {
        let drivers_json = r#"{
          "MRData": {
            "StandingsTable": {
              "StandingsLists": [
                {
                  "DriverStandings": [
                    {
                      "position": "1",
                      "points": "390",
                      "wins": "8",
                      "Driver": { "driverId": "verstappen", "code": "VER", "givenName": "Max", "familyName": "Verstappen" },
                      "Constructors": [ { "constructorId": "red_bull", "name": "Red Bull", "nationality": "Austrian" } ]
                    }
                  ]
                }
              ]
            }
          }
        }"#;
        let drivers = jolpica_f1::decode_driver_standings(drivers_json).unwrap();
        assert_eq!(drivers.len(), 1);
        assert_eq!(drivers[0].full_name, "Max Verstappen");
        assert_eq!(drivers[0].points, 390.0);

        let constructors_json = r#"{
          "MRData": {
            "StandingsTable": {
              "StandingsLists": [
                {
                  "ConstructorStandings": [
                    {
                      "position": "1",
                      "points": "608",
                      "wins": "6",
                      "Constructor": { "constructorId": "mclaren", "name": "McLaren", "nationality": "British" }
                    }
                  ]
                }
              ]
            }
          }
        }"#;
        let constructors = jolpica_f1::decode_constructor_standings(constructors_json).unwrap();
        assert_eq!(constructors.len(), 1);
        assert_eq!(constructors[0].name, "McLaren");
        assert_eq!(constructors[0].points, 608.0);
    }
}
