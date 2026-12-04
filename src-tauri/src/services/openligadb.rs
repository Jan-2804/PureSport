use chrono::{DateTime, Duration, NaiveDateTime, Utc};
use serde::Deserialize;

use crate::models::{
    FootballGoal, FootballLeague, FootballMatch, FootballStandingRow, FootballTeamOption,
    MatchStatus,
};
use crate::services::{current_football_season_year, fetch_text};

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct OlMatch {
    #[serde(rename = "matchID")]
    match_id: i64,
    match_date_time: Option<String>,
    #[serde(rename = "matchDateTimeUTC")]
    match_date_time_utc: Option<String>,
    match_is_finished: Option<bool>,
    group: Option<OlGroup>,
    team1: OlTeam,
    team2: OlTeam,
    match_results: Option<Vec<OlMatchResult>>,
    goals: Option<Vec<OlGoal>>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct OlGroup {
    group_name: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct OlTeam {
    team_id: i64,
    team_name: String,
    short_name: Option<String>,
    team_icon_url: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct OlMatchResult {
    #[serde(rename = "resultTypeID")]
    result_type_id: Option<i32>,
    #[serde(rename = "resultOrderID")]
    result_order_id: Option<i32>,
    points_team1: Option<i32>,
    points_team2: Option<i32>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct OlGoal {
    #[serde(rename = "goalID")]
    goal_id: Option<i64>,
    goal_getter_name: Option<String>,
    match_minute: Option<i32>,
    score_team1: Option<i32>,
    score_team2: Option<i32>,
    is_penalty: Option<bool>,
    is_own_goal: Option<bool>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct OlTableRow {
    team_info_id: Option<i64>,
    team_name: String,
    short_name: Option<String>,
    team_icon_url: Option<String>,
    points: Option<i32>,
    opponent_goals: Option<i32>,
    goals: Option<i32>,
    matches: Option<i32>,
    won: Option<i32>,
    lost: Option<i32>,
    draw: Option<i32>,
    goal_diff: Option<i32>,
}

fn parse_ol_datetime(raw: &str) -> Option<DateTime<Utc>> {
    if let Ok(dt) = DateTime::parse_from_rfc3339(raw) {
        return Some(dt.with_timezone(&Utc));
    }
    if let Ok(naive) = NaiveDateTime::parse_from_str(raw, "%Y-%m-%dT%H:%M:%S") {
        return Some(DateTime::<Utc>::from_naive_utc_and_offset(naive, Utc));
    }
    None
}

pub fn decode_matches(raw: &str, league: FootballLeague, now: DateTime<Utc>) -> Result<Vec<FootballMatch>, String> {
    let items: Vec<OlMatch> = serde_json::from_str(raw).map_err(|e| e.to_string())?;
    let mut matches: Vec<FootballMatch> = items
        .into_iter()
        .map(|m| {
            let kickoff_dt = m
                .match_date_time_utc
                .as_deref()
                .and_then(parse_ol_datetime)
                .or_else(|| m.match_date_time.as_deref().and_then(parse_ol_datetime))
                .unwrap_or(now);

            let is_finished = m.match_is_finished.unwrap_or(false);
            let is_live = !is_finished
                && kickoff_dt <= now
                && kickoff_dt + Duration::hours(3) >= now;

            let status = if is_finished {
                MatchStatus::Finished
            } else if is_live {
                MatchStatus::Live
            } else {
                MatchStatus::Upcoming
            };

            let results = m.match_results.unwrap_or_default();
            let final_res = results
                .iter()
                .find(|r| r.result_type_id == Some(2))
                .or_else(|| results.iter().max_by_key(|r| r.result_order_id.unwrap_or(0)));

            let (home_score, away_score) = if status == MatchStatus::Upcoming {
                (None, None)
            } else if let Some(res) = final_res {
                (res.points_team1.or(Some(0)), res.points_team2.or(Some(0)))
            } else {
                (Some(0), Some(0))
            };

            let mut goals: Vec<FootballGoal> = m
                .goals
                .unwrap_or_default()
                .into_iter()
                .enumerate()
                .map(|(i, g)| FootballGoal {
                    id: format!("{}-{}", m.match_id, g.goal_id.unwrap_or(i as i64)),
                    scorer_name: g
                        .goal_getter_name
                        .filter(|s| !s.trim().is_empty())
                        .unwrap_or_else(|| "Unbekannt".to_string()),
                    minute: g.match_minute,
                    score_team1: g.score_team1.unwrap_or(0),
                    score_team2: g.score_team2.unwrap_or(0),
                    is_penalty: g.is_penalty.unwrap_or(false),
                    is_own_goal: g.is_own_goal.unwrap_or(false),
                })
                .collect();
            goals.sort_by_key(|g| g.minute.unwrap_or(i32::MAX));

            let home_short = m
                .team1
                .short_name
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| m.team1.team_name.clone());
            let away_short = m
                .team2
                .short_name
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| m.team2.team_name.clone());

            FootballMatch {
                id: format!("ol-{}", m.match_id),
                league,
                league_name: league.display_name().to_string(),
                home_team: m.team1.team_name,
                away_team: m.team2.team_name,
                home_short,
                away_short,
                home_icon_url: m.team1.team_icon_url,
                away_icon_url: m.team2.team_icon_url,
                home_score,
                away_score,
                kickoff_iso: kickoff_dt.to_rfc3339(),
                status,
                status_detail: if is_live { Some("LIVE".to_string()) } else { None },
                matchday_label: m
                    .group
                    .and_then(|g| g.group_name)
                    .unwrap_or_else(|| league.display_name().to_string()),
                goals,
            }
        })
        .collect();

    matches.sort_by(|a, b| a.kickoff_iso.cmp(&b.kickoff_iso));
    Ok(matches)
}

pub fn decode_standings(raw: &str) -> Result<Vec<FootballStandingRow>, String> {
    let rows: Vec<OlTableRow> = serde_json::from_str(raw).map_err(|e| e.to_string())?;
    Ok(rows
        .into_iter()
        .enumerate()
        .map(|(idx, r)| FootballStandingRow {
            id: format!("ol-row-{}", r.team_info_id.unwrap_or(idx as i64)),
            position: idx + 1,
            short_name: r
                .short_name
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| r.team_name.clone()),
            team_name: r.team_name,
            icon_url: r.team_icon_url,
            played: r.matches.unwrap_or(0),
            won: r.won.unwrap_or(0),
            drawn: r.draw.unwrap_or(0),
            lost: r.lost.unwrap_or(0),
            goals_for: r.goals.unwrap_or(0),
            goals_against: r.opponent_goals.unwrap_or(0),
            goal_difference: r.goal_diff.unwrap_or(0),
            points: r.points.unwrap_or(0),
        })
        .collect())
}

pub fn decode_teams(raw: &str, league: FootballLeague) -> Result<Vec<FootballTeamOption>, String> {
    let teams: Vec<OlTeam> = serde_json::from_str(raw).map_err(|e| e.to_string())?;
    let mut out: Vec<FootballTeamOption> = teams
        .into_iter()
        .map(|t| FootballTeamOption {
            id: format!("{}-{}", league.shortcut(), t.team_id),
            short_name: t
                .short_name
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| t.team_name.clone()),
            name: t.team_name,
            icon_url: t.team_icon_url,
            league,
        })
        .collect();
    out.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(out)
}

pub async fn fetch_matches(league: FootballLeague) -> Result<Vec<FootballMatch>, String> {
    if !league.is_openligadb() {
        return Ok(Vec::new());
    }
    let season = current_football_season_year(Utc::now());
    let url = format!(
        "https://api.openligadb.de/getmatchdata/{}/{}",
        league.shortcut(),
        season
    );
    let text = fetch_text(&url).await?;
    decode_matches(&text, league, Utc::now())
}

pub async fn fetch_standings(league: FootballLeague) -> Result<Vec<FootballStandingRow>, String> {
    if !league.is_openligadb() || league == FootballLeague::Dfb {
        return Ok(Vec::new());
    }
    let season = current_football_season_year(Utc::now());
    let url = format!(
        "https://api.openligadb.de/getbltable/{}/{}",
        league.shortcut(),
        season
    );
    let text = fetch_text(&url).await?;
    decode_standings(&text)
}

pub async fn fetch_teams(league: FootballLeague) -> Result<Vec<FootballTeamOption>, String> {
    if !league.is_openligadb() {
        return Ok(Vec::new());
    }
    let season = current_football_season_year(Utc::now());
    let url = format!(
        "https://api.openligadb.de/getavailableteams/{}/{}",
        league.shortcut(),
        season
    );
    let text = fetch_text(&url).await?;
    decode_teams(&text, league)
}
