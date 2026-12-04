use chrono::{DateTime, NaiveDate, Utc};
use serde::Deserialize;

use crate::models::{
    F1Bundle, F1ConstructorStanding, F1DriverStanding, F1Race, F1RaceResult, F1Session,
};
use crate::services::fetch_text;

#[derive(Debug, Deserialize)]
struct F1CalendarResponse {
    #[serde(rename = "MRData")]
    mr_data: F1CalendarMrData,
}

#[derive(Debug, Deserialize)]
struct F1CalendarMrData {
    #[serde(rename = "RaceTable")]
    race_table: F1RaceTable,
}

#[derive(Debug, Deserialize)]
struct F1RaceTable {
    #[serde(rename = "Races")]
    races: Vec<F1RawRace>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct F1RawRace {
    season: String,
    round: String,
    race_name: String,
    #[serde(rename = "Circuit")]
    circuit: F1Circuit,
    date: String,
    time: Option<String>,
    #[serde(rename = "FirstPractice")]
    first_practice: Option<F1SessionTime>,
    #[serde(rename = "SecondPractice")]
    second_practice: Option<F1SessionTime>,
    #[serde(rename = "ThirdPractice")]
    third_practice: Option<F1SessionTime>,
    #[serde(rename = "SprintQualifying")]
    sprint_qualifying: Option<F1SessionTime>,
    #[serde(rename = "Sprint")]
    sprint: Option<F1SessionTime>,
    #[serde(rename = "Qualifying")]
    qualifying: Option<F1SessionTime>,
    #[serde(rename = "Results")]
    results: Option<Vec<F1RawResult>>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct F1Circuit {
    circuit_name: String,
    #[serde(rename = "Location")]
    location: F1Location,
}

#[derive(Debug, Deserialize)]
struct F1Location {
    locality: String,
    country: String,
}

#[derive(Debug, Deserialize)]
struct F1SessionTime {
    date: Option<String>,
    time: Option<String>,
}

#[derive(Debug, Deserialize)]
struct F1DriverStandingsResponse {
    #[serde(rename = "MRData")]
    mr_data: F1DriverStandingsMrData,
}

#[derive(Debug, Deserialize)]
struct F1DriverStandingsMrData {
    #[serde(rename = "StandingsTable")]
    standings_table: F1DriverStandingsTable,
}

#[derive(Debug, Deserialize)]
struct F1DriverStandingsTable {
    #[serde(rename = "StandingsLists")]
    standings_lists: Vec<F1DriverStandingsList>,
}

#[derive(Debug, Deserialize)]
struct F1DriverStandingsList {
    #[serde(rename = "DriverStandings")]
    driver_standings: Vec<F1RawDriverStanding>,
}

#[derive(Debug, Deserialize)]
struct F1RawDriverStanding {
    position: String,
    points: String,
    wins: String,
    #[serde(rename = "Driver")]
    driver: F1Driver,
    #[serde(rename = "Constructors")]
    constructors: Vec<F1Constructor>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct F1Driver {
    driver_id: String,
    code: Option<String>,
    given_name: String,
    family_name: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct F1Constructor {
    constructor_id: String,
    name: String,
    nationality: Option<String>,
}

#[derive(Debug, Deserialize)]
struct F1ConstructorStandingsResponse {
    #[serde(rename = "MRData")]
    mr_data: F1ConstructorStandingsMrData,
}

#[derive(Debug, Deserialize)]
struct F1ConstructorStandingsMrData {
    #[serde(rename = "StandingsTable")]
    standings_table: F1ConstructorStandingsTable,
}

#[derive(Debug, Deserialize)]
struct F1ConstructorStandingsTable {
    #[serde(rename = "StandingsLists")]
    standings_lists: Vec<F1ConstructorStandingsList>,
}

#[derive(Debug, Deserialize)]
struct F1ConstructorStandingsList {
    #[serde(rename = "ConstructorStandings")]
    constructor_standings: Vec<F1RawConstructorStanding>,
}

#[derive(Debug, Deserialize)]
struct F1RawConstructorStanding {
    position: String,
    points: String,
    wins: String,
    #[serde(rename = "Constructor")]
    constructor: F1Constructor,
}

#[derive(Debug, Deserialize)]
struct F1RawResult {
    position: Option<String>,
    #[serde(rename = "positionText")]
    position_text: Option<String>,
    points: String,
    #[serde(rename = "Driver")]
    driver: F1Driver,
    #[serde(rename = "Constructor")]
    constructor: F1Constructor,
    #[serde(rename = "Time")]
    time: Option<F1ResultTime>,
    status: Option<String>,
}

#[derive(Debug, Deserialize)]
struct F1ResultTime {
    time: Option<String>,
}

fn parse_f1_datetime(date: &str, time: Option<&str>) -> Option<DateTime<Utc>> {
    if let Some(t) = time.filter(|s| !s.is_empty()) {
        let combined = format!("{}T{}", date, t);
        if let Ok(dt) = DateTime::parse_from_rfc3339(&combined) {
            return Some(dt.with_timezone(&Utc));
        }
    }
    NaiveDate::parse_from_str(date, "%Y-%m-%d")
        .ok()
        .and_then(|d| d.and_hms_opt(12, 0, 0))
        .map(|ndt| DateTime::<Utc>::from_naive_utc_and_offset(ndt, Utc))
}

pub fn decode_calendar(raw: &str) -> Result<Vec<F1Race>, String> {
    let parsed: F1CalendarResponse = serde_json::from_str(raw).map_err(|e| e.to_string())?;
    let mut races: Vec<F1Race> = parsed
        .mr_data
        .race_table
        .races
        .into_iter()
        .filter_map(|r| {
            let race_dt = parse_f1_datetime(&r.date, r.time.as_deref())?;
            let mut sessions: Vec<F1Session> = Vec::new();
            let candidates = [
                ("1. Freies Training", r.first_practice),
                ("2. Freies Training", r.second_practice),
                ("3. Freies Training", r.third_practice),
                ("Sprint-Qualifying", r.sprint_qualifying),
                ("Sprint", r.sprint),
                ("Qualifying", r.qualifying),
            ];
            for (label, opt) in candidates {
                if let Some(st) = opt {
                    if let Some(d) = st.date.as_deref() {
                        if let Some(dt) = parse_f1_datetime(d, st.time.as_deref()) {
                            sessions.push(F1Session {
                                id: format!("{}-{}", r.round, label),
                                name: label.to_string(),
                                date_iso: dt.to_rfc3339(),
                            });
                        }
                    }
                }
            }
            sessions.push(F1Session {
                id: format!("{}-Rennen", r.round),
                name: "Rennen".to_string(),
                date_iso: race_dt.to_rfc3339(),
            });
            sessions.sort_by(|a, b| a.date_iso.cmp(&b.date_iso));

            Some(F1Race {
                id: format!("f1-{}-{}", r.season, r.round),
                round: r.round.parse().unwrap_or(0),
                race_name: r.race_name,
                circuit_name: r.circuit.circuit_name,
                country: r.circuit.location.country,
                locality: r.circuit.location.locality,
                race_date_iso: race_dt.to_rfc3339(),
                sessions,
            })
        })
        .collect();

    races.sort_by_key(|r| r.round);
    Ok(races)
}

pub fn decode_driver_standings(raw: &str) -> Result<Vec<F1DriverStanding>, String> {
    let parsed: F1DriverStandingsResponse = serde_json::from_str(raw).map_err(|e| e.to_string())?;
    let list = parsed
        .mr_data
        .standings_table
        .standings_lists
        .into_iter()
        .next()
        .map(|l| l.driver_standings)
        .unwrap_or_default();

    Ok(list
        .into_iter()
        .map(|d| {
            let code = d.driver.code.unwrap_or_else(|| {
                d.driver
                    .family_name
                    .chars()
                    .take(3)
                    .collect::<String>()
                    .to_uppercase()
            });
            F1DriverStanding {
                id: d.driver.driver_id,
                position: d.position.parse().unwrap_or(0),
                full_name: format!("{} {}", d.driver.given_name, d.driver.family_name),
                code,
                constructor_name: d
                    .constructors
                    .into_iter()
                    .next()
                    .map(|c| c.name)
                    .unwrap_or_else(|| "-".to_string()),
                points: d.points.parse().unwrap_or(0.0),
                wins: d.wins.parse().unwrap_or(0),
            }
        })
        .collect())
}

pub fn decode_constructor_standings(raw: &str) -> Result<Vec<F1ConstructorStanding>, String> {
    let parsed: F1ConstructorStandingsResponse =
        serde_json::from_str(raw).map_err(|e| e.to_string())?;
    let list = parsed
        .mr_data
        .standings_table
        .standings_lists
        .into_iter()
        .next()
        .map(|l| l.constructor_standings)
        .unwrap_or_default();

    Ok(list
        .into_iter()
        .map(|c| F1ConstructorStanding {
            id: c.constructor.constructor_id,
            position: c.position.parse().unwrap_or(0),
            name: c.constructor.name,
            nationality: c.constructor.nationality.unwrap_or_default(),
            points: c.points.parse().unwrap_or(0.0),
            wins: c.wins.parse().unwrap_or(0),
        })
        .collect())
}

pub fn decode_last_race_results(raw: &str) -> Result<(String, Vec<F1RaceResult>), String> {
    let parsed: F1CalendarResponse = serde_json::from_str(raw).map_err(|e| e.to_string())?;
    let Some(race) = parsed.mr_data.race_table.races.into_iter().next() else {
        return Ok(("Letztes Rennen".to_string(), Vec::new()));
    };
    let race_name = race.race_name;
    let round = race.round;
    let results = race
        .results
        .unwrap_or_default()
        .into_iter()
        .map(|r| {
            let code = r.driver.code.unwrap_or_else(|| {
                r.driver
                    .family_name
                    .chars()
                    .take(3)
                    .collect::<String>()
                    .to_uppercase()
            });
            F1RaceResult {
                id: format!("{}-{}", round, r.driver.driver_id),
                position: r
                    .position_text
                    .or(r.position)
                    .unwrap_or_else(|| "-".to_string()),
                driver_name: format!("{} {}", r.driver.given_name, r.driver.family_name),
                code,
                constructor_name: r.constructor.name,
                time_or_status: r
                    .time
                    .and_then(|t| t.time)
                    .or(r.status)
                    .unwrap_or_else(|| "-".to_string()),
                points: r.points.parse().unwrap_or(0.0),
            }
        })
        .collect();
    Ok((race_name, results))
}

pub async fn fetch_f1_bundle() -> F1Bundle {
    let (cal_res, drv_res, con_res, last_res) = tokio::join!(
        fetch_text("https://api.jolpi.ca/ergast/f1/current.json"),
        fetch_text("https://api.jolpi.ca/ergast/f1/current/driverStandings.json"),
        fetch_text("https://api.jolpi.ca/ergast/f1/current/constructorStandings.json"),
        fetch_text("https://api.jolpi.ca/ergast/f1/current/last/results.json"),
    );

    let races = cal_res
        .ok()
        .and_then(|t| decode_calendar(&t).ok())
        .unwrap_or_default();
    let drivers = drv_res
        .ok()
        .and_then(|t| decode_driver_standings(&t).ok())
        .unwrap_or_default();
    let constructors = con_res
        .ok()
        .and_then(|t| decode_constructor_standings(&t).ok())
        .unwrap_or_default();
    let (last_race_name, last_race_results) = last_res
        .ok()
        .and_then(|t| decode_last_race_results(&t).ok())
        .unwrap_or_else(|| ("Letztes Rennen".to_string(), Vec::new()));

    F1Bundle {
        races,
        drivers,
        constructors,
        last_race_name,
        last_race_results,
    }
}
