use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FootballLeague {
    Bl1,
    Bl2,
    Bl3,
    Dfb,
    Ucl,
}

impl FootballLeague {
    pub fn shortcut(&self) -> &'static str {
        match self {
            Self::Bl1 => "bl1",
            Self::Bl2 => "bl2",
            Self::Bl3 => "bl3",
            Self::Dfb => "dfb",
            Self::Ucl => "ucl",
        }
    }

    pub fn display_name(&self) -> &'static str {
        match self {
            Self::Bl1 => "Bundesliga",
            Self::Bl2 => "2. Bundesliga",
            Self::Bl3 => "3. Liga",
            Self::Dfb => "DFB-Pokal",
            Self::Ucl => "Champions League",
        }
    }

    pub fn is_openligadb(&self) -> bool {
        !matches!(self, Self::Ucl)
    }

    pub fn from_shortcut(s: &str) -> Option<Self> {
        match s.to_lowercase().as_str() {
            "bl1" => Some(Self::Bl1),
            "bl2" => Some(Self::Bl2),
            "bl3" => Some(Self::Bl3),
            "dfb" => Some(Self::Dfb),
            "ucl" => Some(Self::Ucl),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MatchStatus {
    Upcoming,
    Live,
    Finished,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FootballGoal {
    pub id: String,
    pub scorer_name: String,
    pub minute: Option<i32>,
    pub score_team1: i32,
    pub score_team2: i32,
    pub is_penalty: bool,
    pub is_own_goal: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FootballMatch {
    pub id: String,
    pub league: FootballLeague,
    pub league_name: String,
    pub home_team: String,
    pub away_team: String,
    pub home_short: String,
    pub away_short: String,
    pub home_icon_url: Option<String>,
    pub away_icon_url: Option<String>,
    pub home_score: Option<i32>,
    pub away_score: Option<i32>,
    pub kickoff_iso: String,
    pub status: MatchStatus,
    pub status_detail: Option<String>,
    pub matchday_label: String,
    pub goals: Vec<FootballGoal>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FootballStandingRow {
    pub id: String,
    pub position: usize,
    pub team_name: String,
    pub short_name: String,
    pub icon_url: Option<String>,
    pub played: i32,
    pub won: i32,
    pub drawn: i32,
    pub lost: i32,
    pub goals_for: i32,
    pub goals_against: i32,
    pub goal_difference: i32,
    pub points: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FootballTeamOption {
    pub id: String,
    pub name: String,
    pub short_name: String,
    pub icon_url: Option<String>,
    pub league: FootballLeague,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct F1Session {
    pub id: String,
    pub name: String,
    pub date_iso: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct F1Race {
    pub id: String,
    pub round: u32,
    pub race_name: String,
    pub circuit_name: String,
    pub country: String,
    pub locality: String,
    pub race_date_iso: String,
    pub sessions: Vec<F1Session>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct F1DriverStanding {
    pub id: String,
    pub position: u32,
    pub full_name: String,
    pub code: String,
    pub constructor_name: String,
    pub points: f64,
    pub wins: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct F1ConstructorStanding {
    pub id: String,
    pub position: u32,
    pub name: String,
    pub nationality: String,
    pub points: f64,
    pub wins: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct F1RaceResult {
    pub id: String,
    pub position: String,
    pub driver_name: String,
    pub code: String,
    pub constructor_name: String,
    pub time_or_status: String,
    pub points: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct F1Bundle {
    pub races: Vec<F1Race>,
    pub drivers: Vec<F1DriverStanding>,
    pub constructors: Vec<F1ConstructorStanding>,
    pub last_race_name: String,
    pub last_race_results: Vec<F1RaceResult>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FootballLeagueBundle {
    pub league: FootballLeague,
    pub matches: Vec<FootballMatch>,
    pub standings: Vec<FootballStandingRow>,
    pub teams: Vec<FootballTeamOption>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FavoritesConfig {
    pub selected_leagues: Vec<FootballLeague>,
    pub favorite_teams: Vec<String>,
    pub favorite_f1_drivers: Vec<String>,
    pub favorite_f1_constructors: Vec<String>,
    pub follow_formula1: bool,
    pub notifications_enabled: bool,
    pub reminder_minutes_before: u32,
}

impl Default for FavoritesConfig {
    fn default() -> Self {
        Self {
            selected_leagues: vec![FootballLeague::Bl1, FootballLeague::Ucl, FootballLeague::Dfb],
            favorite_teams: Vec::new(),
            favorite_f1_drivers: Vec::new(),
            favorite_f1_constructors: Vec::new(),
            follow_formula1: true,
            notifications_enabled: true,
            reminder_minutes_before: 30,
        }
    }
}
