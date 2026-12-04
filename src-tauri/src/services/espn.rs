use chrono::{DateTime, NaiveDateTime, Utc};
use serde::Deserialize;

use crate::models::{FootballLeague, FootballMatch, FootballStandingRow, MatchStatus};
use crate::services::fetch_text;

#[derive(Debug, Deserialize)]
struct EspnScoreboard {
    events: Option<Vec<EspnEvent>>,
}

#[derive(Debug, Deserialize)]
struct EspnEvent {
    id: String,
    date: Option<String>,
    competitions: Option<Vec<EspnCompetition>>,
    status: Option<EspnStatus>,
}

#[derive(Debug, Deserialize)]
struct EspnCompetition {
    date: Option<String>,
    competitors: Option<Vec<EspnCompetitor>>,
    status: Option<EspnStatus>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct EspnCompetitor {
    home_away: Option<String>,
    score: Option<String>,
    team: Option<EspnTeam>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct EspnTeam {
    id: Option<String>,
    display_name: Option<String>,
    short_display_name: Option<String>,
    abbreviation: Option<String>,
    logo: Option<String>,
    logos: Option<Vec<EspnLogo>>,
}

#[derive(Debug, Deserialize)]
struct EspnLogo {
    href: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct EspnStatus {
    display_clock: Option<String>,
    #[serde(rename = "type")]
    status_type: Option<EspnStatusType>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct EspnStatusType {
    state: Option<String>,
    short_detail: Option<String>,
}

#[derive(Debug, Deserialize)]
struct EspnStandingsResponse {
    children: Option<Vec<EspnStandingsChild>>,
    standings: Option<EspnStandingsContainer>,
}

#[derive(Debug, Deserialize)]
struct EspnStandingsChild {
    standings: Option<EspnStandingsContainer>,
}

#[derive(Debug, Deserialize)]
struct EspnStandingsContainer {
    entries: Option<Vec<EspnStandingEntry>>,
}

#[derive(Debug, Deserialize)]
struct EspnStandingEntry {
    team: Option<EspnTeam>,
    stats: Option<Vec<EspnStat>>,
}

#[derive(Debug, Deserialize)]
struct EspnStat {
    name: Option<String>,
    value: Option<f64>,
}

fn parse_espn_date(raw: &str) -> Option<DateTime<Utc>> {
    if let Ok(dt) = DateTime::parse_from_rfc3339(raw) {
        return Some(dt.with_timezone(&Utc));
    }
    if let Ok(naive) = NaiveDateTime::parse_from_str(raw, "%Y-%m-%dT%H:%MZ") {
        return Some(DateTime::<Utc>::from_naive_utc_and_offset(naive, Utc));
    }
    None
}

pub fn decode_matches(raw: &str) -> Result<Vec<FootballMatch>, String> {
    let parsed: EspnScoreboard = serde_json::from_str(raw).map_err(|e| e.to_string())?;
    let now = Utc::now();

    let mut matches: Vec<FootballMatch> = parsed
        .events
        .unwrap_or_default()
        .into_iter()
        .filter_map(|ev| {
            let comp = ev.competitions?.into_iter().next()?;
            let competitors = comp.competitors?;
            let home = competitors
                .iter()
                .find(|c| c.home_away.as_deref() == Some("home"))?;
            let away = competitors
                .iter()
                .find(|c| c.home_away.as_deref() == Some("away"))?;

            let date_str = comp.date.as_deref().or(ev.date.as_deref()).unwrap_or("");
            let kickoff = parse_espn_date(date_str).unwrap_or(now);

            let state = comp
                .status
                .as_ref()
                .and_then(|s| s.status_type.as_ref())
                .and_then(|t| t.state.as_deref())
                .or_else(|| {
                    ev.status
                        .as_ref()
                        .and_then(|s| s.status_type.as_ref())
                        .and_then(|t| t.state.as_deref())
                })
                .unwrap_or("pre");

            let status = match state {
                "in" => MatchStatus::Live,
                "post" => MatchStatus::Finished,
                _ => MatchStatus::Upcoming,
            };

            let home_score = if status == MatchStatus::Upcoming {
                None
            } else {
                home.score.as_deref().and_then(|s| s.parse::<i32>().ok())
            };
            let away_score = if status == MatchStatus::Upcoming {
                None
            } else {
                away.score.as_deref().and_then(|s| s.parse::<i32>().ok())
            };

            let home_team = home
                .team
                .as_ref()
                .and_then(|t| t.display_name.clone())
                .unwrap_or_else(|| "Heim".to_string());
            let away_team = away
                .team
                .as_ref()
                .and_then(|t| t.display_name.clone())
                .unwrap_or_else(|| "Gast".to_string());

            let home_short = home
                .team
                .as_ref()
                .and_then(|t| t.short_display_name.clone().or_else(|| t.abbreviation.clone()))
                .unwrap_or_else(|| home_team.clone());
            let away_short = away
                .team
                .as_ref()
                .and_then(|t| t.short_display_name.clone().or_else(|| t.abbreviation.clone()))
                .unwrap_or_else(|| away_team.clone());

            let status_detail = if status == MatchStatus::Live {
                comp.status.as_ref().and_then(|s| s.display_clock.clone())
            } else {
                comp.status
                    .as_ref()
                    .and_then(|s| s.status_type.as_ref())
                    .and_then(|t| t.short_detail.clone())
            };

            Some(FootballMatch {
                id: format!("espn-{}", ev.id),
                league: FootballLeague::Ucl,
                league_name: FootballLeague::Ucl.display_name().to_string(),
                home_team,
                away_team,
                home_short,
                away_short,
                home_icon_url: home.team.as_ref().and_then(|t| t.logo.clone()),
                away_icon_url: away.team.as_ref().and_then(|t| t.logo.clone()),
                home_score,
                away_score,
                kickoff_iso: kickoff.to_rfc3339(),
                status,
                status_detail,
                matchday_label: "Champions League".to_string(),
                goals: Vec::new(),
            })
        })
        .collect();

    matches.sort_by(|a, b| a.kickoff_iso.cmp(&b.kickoff_iso));
    Ok(matches)
}

pub fn decode_standings(raw: &str) -> Result<Vec<FootballStandingRow>, String> {
    let parsed: EspnStandingsResponse = serde_json::from_str(raw).map_err(|e| e.to_string())?;
    let entries = parsed
        .children
        .and_then(|c| c.into_iter().next())
        .and_then(|c| c.standings)
        .and_then(|s| s.entries)
        .or_else(|| parsed.standings.and_then(|s| s.entries))
        .unwrap_or_default();

    let mut rows: Vec<FootballStandingRow> = entries
        .into_iter()
        .enumerate()
        .map(|(idx, e)| {
            let stats = e.stats.unwrap_or_default();
            let stat = |name: &str| -> i32 {
                stats
                    .iter()
                    .find(|s| s.name.as_deref() == Some(name))
                    .and_then(|s| s.value)
                    .unwrap_or(0.0)
                    .round() as i32
            };
            let rank = stat("rank");
            let team_name = e
                .team
                .as_ref()
                .and_then(|t| t.display_name.clone())
                .unwrap_or_else(|| "Team".to_string());
            let short_name = e
                .team
                .as_ref()
                .and_then(|t| t.short_display_name.clone().or_else(|| t.abbreviation.clone()))
                .unwrap_or_else(|| team_name.clone());
            let icon_url = e
                .team
                .as_ref()
                .and_then(|t| t.logos.as_ref())
                .and_then(|l| l.first())
                .and_then(|l| l.href.clone());

            FootballStandingRow {
                id: format!(
                    "espn-row-{}",
                    e.team.and_then(|t| t.id).unwrap_or_else(|| idx.to_string())
                ),
                position: if rank > 0 { rank as usize } else { idx + 1 },
                team_name,
                short_name,
                icon_url,
                played: stat("gamesPlayed"),
                won: stat("wins"),
                drawn: stat("ties"),
                lost: stat("losses"),
                goals_for: stat("pointsFor"),
                goals_against: stat("pointsAgainst"),
                goal_difference: stat("pointDifferential"),
                points: stat("points"),
            }
        })
        .collect();

    rows.sort_by_key(|r| r.position);
    Ok(rows)
}

pub async fn fetch_ucl_matches() -> Result<Vec<FootballMatch>, String> {
    let url = "https://site.api.espn.com/apis/site/v2/sports/soccer/uefa.champions/scoreboard";
    let text = fetch_text(url).await?;
    decode_matches(&text)
}

pub async fn fetch_ucl_standings() -> Result<Vec<FootballStandingRow>, String> {
    let url = "https://site.api.espn.com/apis/v2/sports/soccer/uefa.champions/standings";
    let text = fetch_text(url).await?;
    decode_standings(&text)
}
