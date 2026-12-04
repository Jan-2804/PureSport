const invoke = window.__TAURI__?.core?.invoke;

const LEAGUES = [
  { id: "bl1", name: "Bundesliga", short: "1. BL" },
  { id: "bl2", name: "2. Bundesliga", short: "2. BL" },
  { id: "bl3", name: "3. Liga", short: "3. Liga" },
  { id: "dfb", name: "DFB-Pokal", short: "DFB" },
  { id: "ucl", name: "Champions League", short: "UCL" },
];

const state = {
  activeTab: "myday",
  favorites: {
    selectedLeagues: ["bl1", "ucl", "dfb"],
    favoriteTeams: [],
    favoriteF1Drivers: [],
    favoriteF1Constructors: [],
    followFormula1: true,
    notificationsEnabled: true,
    reminderMinutesBefore: 30,
  },
  footballByLeague: {},
  f1: { races: [], drivers: [], constructors: [], lastRaceName: "Letztes Rennen", lastRaceResults: [] },
  activeFootballLeague: "bl1",
  footballViewMode: "matches",
  footballOnlyFavs: false,
  f1Section: "calendar",
  pickerLeague: "bl1",
  teamSearch: "",
  loading: false,
  scheduledTimers: [],
};

function esc(str) {
  return String(str ?? "")
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;")
    .replace(/'/g, "&#39;");
}

function norm(s) {
  return String(s ?? "").trim().toLowerCase();
}

function isTeamFav(name) {
  const n = norm(name);
  if (!n) return false;
  return state.favorites.favoriteTeams.some((f) => {
    const fn = norm(f);
    return fn && (n === fn || n.includes(fn) || fn.includes(n));
  });
}

function isMatchFav(m) {
  return isTeamFav(m.homeTeam) || isTeamFav(m.awayTeam) || isTeamFav(m.homeShort) || isTeamFav(m.awayShort);
}

function parseDate(iso) {
  if (!iso) return null;
  const d = new Date(iso);
  return Number.isNaN(d.getTime()) ? null : d;
}

function fmtTime(iso) {
  const d = parseDate(iso);
  return d ? d.toLocaleTimeString("de-DE", { hour: "2-digit", minute: "2-digit" }) : "";
}

function fmtDateTime(iso) {
  const d = parseDate(iso);
  return d
    ? d.toLocaleString("de-DE", {
        weekday: "short",
        day: "2-digit",
        month: "short",
        hour: "2-digit",
        minute: "2-digit",
      })
    : "";
}

function isToday(iso) {
  const d = parseDate(iso);
  if (!d) return false;
  const now = new Date();
  return d.getFullYear() === now.getFullYear() && d.getMonth() === now.getMonth() && d.getDate() === now.getDate();
}

async function saveFavorites() {
  if (invoke) {
    state.favorites = await invoke("save_favorites", { config: state.favorites });
  } else {
    localStorage.setItem("puresport_favs", JSON.stringify(state.favorites));
  }
  scheduleLocalReminders();
}

async function loadFavorites() {
  if (invoke) {
    state.favorites = await invoke("get_favorites");
  } else {
    try {
      const raw = localStorage.getItem("puresport_favs");
      if (raw) {
        state.favorites = { ...state.favorites, ...JSON.parse(raw) };
      }
    } catch (err) {
      console.error("Failed to parse saved favorites:", err);
    }
  }
}

async function refreshAll() {
  if (state.loading) return;
  state.loading = true;
  render();
  try {
    if (invoke) {
      const [bundles, f1] = await Promise.all([
        invoke("fetch_all_football", { leagues: state.favorites.selectedLeagues }),
        invoke("fetch_f1_data"),
      ]);
      for (const b of bundles) {
        state.footballByLeague[b.league] = b;
      }
      state.f1 = f1;
    }
    const lu = document.getElementById("last-updated");
    if (lu) lu.textContent = `Stand ${new Date().toLocaleTimeString("de-DE", { hour: "2-digit", minute: "2-digit" })}`;
    scheduleLocalReminders();
  } catch (err) {
    console.error(err);
  } finally {
    state.loading = false;
    render();
  }
}

function scheduleLocalReminders() {
  for (const t of state.scheduledTimers) clearTimeout(t);
  state.scheduledTimers = [];
  if (!state.favorites.notificationsEnabled || !invoke) return;

  const leadMinutes = state.favorites.reminderMinutesBefore || 30;
  const leadMs = leadMinutes * 60 * 1000;
  const now = Date.now();
  const maxDelay = 12 * 3600 * 1000;

  const allMatches = Object.values(state.footballByLeague).flatMap((b) => b.matches || []);
  for (const m of allMatches) {
    if (m.status !== "upcoming" || !isMatchFav(m)) continue;
    const kickoff = parseDate(m.kickoffIso);
    if (!kickoff) continue;
    const delay = kickoff.getTime() - leadMs - now;
    if (delay > 0 && delay < maxDelay) {
      state.scheduledTimers.push(
        setTimeout(() => {
          invoke("send_notification", {
            title: `${m.leagueName}: ${m.homeShort} vs ${m.awayShort}`,
            body: `Anstoß in ${leadMinutes} Minuten.`,
          }).catch(console.error);
        }, delay)
      );
    }
  }

  if (state.favorites.followFormula1) {
    for (const race of state.f1.races || []) {
      for (const session of race.sessions || []) {
        const start = parseDate(session.dateIso);
        if (!start) continue;
        const delay = start.getTime() - leadMs - now;
        if (delay > 0 && delay < maxDelay) {
          state.scheduledTimers.push(
            setTimeout(() => {
              invoke("send_notification", {
                title: `F1 · ${race.raceName}`,
                body: `${session.name} beginnt in ${leadMinutes} Minuten.`,
              }).catch(console.error);
            }, delay)
          );
        }
      }
    }
  }
}

function renderMatchCard(m) {
  const fav = isMatchFav(m);
  const statusHtml =
    m.status === "live"
      ? `<span class="badge badge-live">● ${esc(m.statusDetail || "LIVE")}</span>`
      : m.status === "finished"
      ? `<span class="muted-text">Beendet</span>`
      : `<span class="muted-text">${esc(isToday(m.kickoffIso) ? "Heute · " + fmtTime(m.kickoffIso) : fmtDateTime(m.kickoffIso))}</span>`;

  const rightCol =
    m.status === "upcoming"
      ? `<div class="score-col"><span class="kickoff-time">${esc(fmtTime(m.kickoffIso))}</span></div>`
      : `<div class="score-col ${m.status === "live" ? "score-live" : ""}"><span>${m.homeScore ?? 0}</span><span>${m.awayScore ?? 0}</span></div>`;

  const logo = (url) => (url ? `<img class="team-logo" src="${esc(url)}" alt="" />` : `<span class="team-logo">🛡</span>`);

  return `
    <div class="card match-card" data-match-id="${esc(m.id)}">
      <div class="match-top">
        <div>
          <span class="badge">${esc(m.leagueName)}</span>
          ${fav ? `<span class="star-mark">★</span>` : ""}
        </div>
        ${statusHtml}
      </div>
      <div class="match-body">
        <div class="teams-col">
          <div class="team-row">${logo(m.homeIconUrl)}<span class="team-name">${esc(m.homeShort)}</span></div>
          <div class="team-row">${logo(m.awayIconUrl)}<span class="team-name">${esc(m.awayShort)}</span></div>
        </div>
        ${rightCol}
      </div>
    </div>
  `;
}

function renderMyDay() {
  const allMatches = Object.values(state.footballByLeague)
    .flatMap((b) => b.matches || [])
    .filter(isMatchFav)
    .sort((a, b) => a.kickoffIso.localeCompare(b.kickoffIso));

  const live = allMatches.filter((m) => m.status === "live");
  const today = allMatches.filter((m) => m.status !== "live" && isToday(m.kickoffIso));
  const upcoming = allMatches.filter((m) => m.status === "upcoming" && !isToday(m.kickoffIso));
  const finished = allMatches.filter((m) => m.status === "finished" && !isToday(m.kickoffIso)).reverse();
  const nextF1 = state.favorites.followFormula1
    ? (state.f1.races || []).find((r) => {
        const d = parseDate(r.raceDateIso);
        return d && d.getTime() > Date.now() - 6 * 3600 * 1000;
      })
    : null;

  if (state.favorites.favoriteTeams.length === 0 && !state.favorites.followFormula1) {
    return `
      <div class="empty-box">
        <h2>Dein persönlicher Feed</h2>
        <p>Keine News, keine Werbung — wähle deine Lieblingsteams oder Formel 1 aus.</p>
        <button class="btn-primary" data-action="switch-tab" data-value="favorites">Favoriten einrichten</button>
      </div>
    `;
  }

  let html = "";
  if (live.length) {
    html += `<div class="section-title">🔴 Jetzt Live</div><div class="card-grid">${live.map(renderMatchCard).join("")}</div>`;
  }
  if (today.length) {
    html += `<div class="section-title">📅 Heute</div><div class="card-grid">${today.map(renderMatchCard).join("")}</div>`;
  }
  if (nextF1) {
    const upcomingSessions = (nextF1.sessions || [])
      .filter((s) => {
        const d = parseDate(s.dateIso);
        return d && d.getTime() > Date.now() - 3600 * 1000;
      })
      .slice(0, 3);
    html += `
      <div class="section-title">🏁 Nächstes F1-Wochenende</div>
      <div class="card">
        <div class="match-top"><span class="badge badge-live">Runde ${nextF1.round}</span><span class="muted-text">${esc(nextF1.country)}</span></div>
        <h3 style="margin-bottom:4px">${esc(nextF1.raceName)}</h3>
        <div class="muted-text" style="margin-bottom:10px">${esc(nextF1.circuitName)}</div>
        ${upcomingSessions.map((s) => `<div class="row-between"><span>${esc(s.name)}</span><span class="muted-text">${esc(fmtDateTime(s.dateIso))}</span></div>`).join("")}
      </div>
    `;
  }
  if (upcoming.length) {
    html += `<div class="section-title">⏱ Demnächst (Favoriten)</div><div class="card-grid">${upcoming.slice(0, 10).map(renderMatchCard).join("")}</div>`;
  }
  if (finished.length) {
    html += `<div class="section-title">✓ Letzte Ergebnisse</div><div class="card-grid">${finished.slice(0, 6).map(renderMatchCard).join("")}</div>`;
  }
  if (state.favorites.favoriteTeams.length === 0) {
    html += `
      <div class="card" style="margin-top:16px">
        <h3 style="margin-bottom:6px">Noch keine Fußball-Favoriten</h3>
        <p class="muted-text" style="margin-bottom:10px">Wähle deine Vereine in den Favoriten aus, um hier nur ihre Spiele zu sehen.</p>
        <button class="btn-primary" data-action="switch-tab" data-value="favorites">Teams wählen</button>
      </div>
    `;
  } else if (!live.length && !today.length && !upcoming.length && !finished.length && !nextF1) {
    html += `
      <div class="empty-box">
        <p>${state.loading ? "Lade aktuelle Spieldaten…" : "Aktuell keine anstehenden Spiele deiner Favoriten gefunden."}</p>
      </div>
    `;
  }
  return html;
}

function orderFootballMatches(rawMatches, onlyFavs) {
  const filtered = onlyFavs ? rawMatches.filter(isMatchFav) : rawMatches;
  const live = filtered.filter((m) => m.status === "live");
  const upcoming = filtered.filter((m) => m.status === "upcoming");
  const finished = filtered.filter((m) => m.status === "finished").reverse();
  if (!onlyFavs && filtered.length > 40) {
    return [...live, ...upcoming.slice(0, 20), ...finished.slice(0, 20)];
  }
  return [...live, ...upcoming, ...finished];
}

function renderFootball() {
  const leagues = LEAGUES.filter((l) => state.favorites.selectedLeagues.includes(l.id));
  if (!leagues.some((l) => l.id === state.activeFootballLeague) && leagues.length) {
    state.activeFootballLeague = leagues[0].id;
  }
  const bundle = state.footballByLeague[state.activeFootballLeague] || { matches: [], standings: [] };
  const matches = orderFootballMatches(bundle.matches || [], state.footballOnlyFavs);

  let html = `
    <div class="chips-row">
      ${leagues.map((l) => `<button class="chip ${l.id === state.activeFootballLeague ? "active" : ""}" data-action="set-football-league" data-value="${l.id}">${esc(l.name)}</button>`).join("")}
      <button class="chip ${state.footballOnlyFavs ? "active" : ""}" data-action="toggle-football-favs">★ Nur Favoriten</button>
    </div>
  `;

  if (state.activeFootballLeague !== "dfb") {
    html += `
      <div class="segmented">
        <button class="${state.footballViewMode === "matches" ? "active" : ""}" data-action="set-football-mode" data-value="matches">Spiele</button>
        <button class="${state.footballViewMode === "standings" ? "active" : ""}" data-action="set-football-mode" data-value="standings">Tabelle</button>
      </div>
    `;
  }

  if (state.footballViewMode === "standings" && state.activeFootballLeague !== "dfb") {
    const rows = bundle.standings || [];
    html += rows.length
      ? `<div class="card"><table class="standings-table">
          <thead><tr><th>#</th><th>Team</th><th class="num-col">Sp</th><th class="num-col">TD</th><th class="num-col">Pkt</th></tr></thead>
          <tbody>
            ${rows
              .map(
                (r) => `
              <tr>
                <td>${r.position}</td>
                <td class="${isTeamFav(r.teamName) || isTeamFav(r.shortName) ? "fav-highlight" : ""}">${esc(r.shortName)}</td>
                <td class="num-col">${r.played}</td>
                <td class="num-col">${r.goalDifference}</td>
                <td class="num-col"><strong>${r.points}</strong></td>
              </tr>`
              )
              .join("")}
          </tbody>
        </table></div>`
      : `<div class="empty-box"><p>${state.loading ? "Lade Tabelle…" : "Keine Tabelle verfügbar."}</p></div>`;
  } else {
    html += matches.length
      ? `<div class="card-grid">${matches.map(renderMatchCard).join("")}</div>`
      : `<div class="empty-box"><p>${state.loading ? "Lade Spiele…" : "Keine Spiele gefunden."}</p></div>`;
  }
  return html;
}

function renderFormula1() {
  const sec = state.f1Section;
  let html = `
    <div class="segmented">
      <button class="${sec === "calendar" ? "active" : ""}" data-action="set-f1-section" data-value="calendar">Kalender</button>
      <button class="${sec === "drivers" ? "active" : ""}" data-action="set-f1-section" data-value="drivers">Fahrer</button>
      <button class="${sec === "constructors" ? "active" : ""}" data-action="set-f1-section" data-value="constructors">Teams</button>
      <button class="${sec === "last" ? "active" : ""}" data-action="set-f1-section" data-value="last">Letztes</button>
    </div>
  `;

  if (sec === "calendar") {
    const races = state.f1.races || [];
    html += races.length
      ? `<div class="card">${races
          .map(
            (r) => `
          <div class="row-between">
            <div>
              <strong>R${r.round} · ${esc(r.raceName)}</strong>
              <div class="muted-text">${esc(r.locality)}, ${esc(r.country)}</div>
            </div>
            <span class="muted-text">${esc(fmtDateTime(r.raceDateIso))}</span>
          </div>`
          )
          .join("")}</div>`
      : `<div class="empty-box"><p>${state.loading ? "Lade F1-Kalender…" : "Kein F1-Kalender verfügbar."}</p></div>`;
  } else if (sec === "drivers") {
    const drivers = state.f1.drivers || [];
    html += drivers.length
      ? `<div class="card">${drivers
          .map(
            (d) => `
          <div class="row-between">
            <div>
              <strong>${d.position}. ${esc(d.fullName)}</strong>
              <div class="muted-text">${esc(d.constructorName)}</div>
            </div>
            <span><strong>${d.points}</strong> Pkt</span>
          </div>`
          )
          .join("")}</div>`
      : `<div class="empty-box"><p>Noch keine Fahrerwertung verfügbar.</p></div>`;
  } else if (sec === "constructors") {
    const constructors = state.f1.constructors || [];
    html += constructors.length
      ? `<div class="card">${constructors
          .map(
            (c) => `
          <div class="row-between">
            <strong>${c.position}. ${esc(c.name)}</strong>
            <span><strong>${c.points}</strong> Pkt</span>
          </div>`
          )
          .join("")}</div>`
      : `<div class="empty-box"><p>Noch keine Teamwertung verfügbar.</p></div>`;
  } else {
    const res = state.f1.lastRaceResults || [];
    html += `<div class="section-title">${esc(state.f1.lastRaceName)}</div>
      <div class="card">${
        res.length
          ? res
              .map(
                (r) => `
        <div class="row-between">
          <div><strong>${esc(r.position)}. ${esc(r.driverName)}</strong><div class="muted-text">${esc(r.constructorName)}</div></div>
          <span class="muted-text">${esc(r.timeOrStatus)}</span>
        </div>`
              )
              .join("")
          : `<p class="muted-text">Noch keine Ergebnisse.</p>`
      }</div>`;
  }
  return html;
}

function renderPickerTeamsHtml() {
  const pickerTeams = (state.footballByLeague[state.pickerLeague]?.teams || []).filter((t) =>
    !state.teamSearch.trim() ? true : norm(t.name).includes(norm(state.teamSearch))
  );
  if (!pickerTeams.length) {
    return `<p class="muted-text">${state.loading ? "Lade Teams…" : "Keine passenden Teams gefunden."}</p>`;
  }
  return pickerTeams
    .map(
      (t) => `<div class="row-between">
        <span>${esc(t.name)}</span>
        <button class="${isTeamFav(t.name) ? "btn-primary" : "btn-secondary"}" data-action="toggle-fav-team" data-value="${esc(t.name)}">${isTeamFav(t.name) ? "★ Aktiv" : "Wählen"}</button>
      </div>`
    )
    .join("");
}

function renderFavorites() {
  return `
    <div class="section-title">Meine Fußball-Ligen</div>
    <div class="chips-row">
      ${LEAGUES.map((l) => `<button class="chip ${state.favorites.selectedLeagues.includes(l.id) ? "active" : ""}" data-action="toggle-league" data-value="${l.id}">${esc(l.name)}</button>`).join("")}
    </div>

    <div class="section-title">Meine Teams (${state.favorites.favoriteTeams.length})</div>
    <div class="card">
      ${
        state.favorites.favoriteTeams.length
          ? state.favorites.favoriteTeams
              .map(
                (t) => `<div class="row-between"><span>★ ${esc(t)}</span><button class="btn-secondary" data-action="toggle-fav-team" data-value="${esc(t)}">Entfernen</button></div>`
              )
              .join("")
          : `<p class="muted-text">Noch keine Teams gewählt.</p>`
      }
      <div class="input-row">
        <input id="custom-team-input" type="text" placeholder="Team hinzufügen (z.B. Real Madrid)" />
        <button class="btn-primary" data-action="add-custom-team">+</button>
      </div>
    </div>

    <div class="section-title">Teams aus Ligen wählen</div>
    <div class="card">
      <div class="chips-row">
        ${LEAGUES.filter((l) => l.id !== "ucl")
          .map((l) => `<button class="chip ${state.pickerLeague === l.id ? "active" : ""}" data-action="set-picker-league" data-value="${l.id}">${esc(l.short)}</button>`)
          .join("")}
      </div>
      <input id="team-search-input" type="text" placeholder="Team suchen…" value="${esc(state.teamSearch)}" style="width:100%;margin-bottom:10px" />
      <div id="picker-teams-list">${renderPickerTeamsHtml()}</div>
    </div>

    <div class="section-title">Formel 1 & Erinnerungen</div>
    <div class="card">
      <div class="row-between">
        <span>Formel 1 in "Mein Tag" anzeigen</span>
        <button class="${state.favorites.followFormula1 ? "btn-primary" : "btn-secondary"}" data-action="toggle-follow-f1">${state.favorites.followFormula1 ? "Aktiv" : "Aus"}</button>
      </div>
      <div class="row-between">
        <span>Erinnerungen vor Anstoß</span>
        <button class="${state.favorites.notificationsEnabled ? "btn-primary" : "btn-secondary"}" data-action="toggle-notifications">${state.favorites.notificationsEnabled ? "Aktiv" : "Aus"}</button>
      </div>
      <div class="row-between">
        <span>Vorlaufzeit</span>
        <select id="reminder-minutes-select" style="max-width:160px">
          <option value="15" ${state.favorites.reminderMinutesBefore === 15 ? "selected" : ""}>15 Minuten</option>
          <option value="30" ${state.favorites.reminderMinutesBefore === 30 ? "selected" : ""}>30 Minuten</option>
          <option value="60" ${state.favorites.reminderMinutesBefore === 60 ? "selected" : ""}>60 Minuten</option>
        </select>
      </div>
      <div style="margin-top:12px">
        <button class="btn-secondary" data-action="send-test-notification">Test-Benachrichtigung senden</button>
      </div>
    </div>
  `;
}

function render() {
  const main = document.getElementById("main-content");
  if (!main) return;

  if (state.activeTab === "myday") main.innerHTML = renderMyDay();
  else if (state.activeTab === "football") main.innerHTML = renderFootball();
  else if (state.activeTab === "f1") main.innerHTML = renderFormula1();
  else if (state.activeTab === "favorites") main.innerHTML = renderFavorites();

  document.querySelectorAll(".tab-btn").forEach((btn) => {
    const active = btn.dataset.tab === state.activeTab;
    btn.classList.toggle("active", active);
    btn.setAttribute("aria-current", active ? "page" : "false");
  });

  const refreshBtn = document.getElementById("refresh-btn");
  if (refreshBtn) {
    refreshBtn.classList.toggle("spinning", state.loading);
    refreshBtn.disabled = state.loading;
  }
}

function openMatchModal(matchId) {
  const all = Object.values(state.footballByLeague).flatMap((b) => b.matches || []);
  const m = all.find((x) => x.id === matchId);
  if (!m) return;

  document.getElementById("modal-title").textContent = `${m.leagueName} · ${m.matchdayLabel}`;
  const goalsHtml = (m.goals || []).length
    ? m.goals
        .map((g) => `<div class="row-between"><span>${g.minute ? g.minute + "' " : ""}${esc(g.scorerName)}</span><strong>${g.scoreTeam1} : ${g.scoreTeam2}</strong></div>`)
        .join("")
    : `<p class="muted-text">Keine Tordetails vorhanden.</p>`;

  document.getElementById("modal-body").innerHTML = `
    <div style="text-align:center;margin-bottom:14px">
      <div style="font-size:1.1rem;font-weight:700">${esc(m.homeTeam)} vs ${esc(m.awayTeam)}</div>
      <div style="font-size:1.8rem;font-weight:800;margin:8px 0">${m.status === "upcoming" ? esc(fmtTime(m.kickoffIso)) : `${m.homeScore ?? 0} : ${m.awayScore ?? 0}`}</div>
      <div class="muted-text">${esc(fmtDateTime(m.kickoffIso))}</div>
    </div>
    <div class="section-title">Tore</div>
    ${goalsHtml}
  `;
  document.getElementById("modal-backdrop").classList.remove("hidden");
}

function closeModal() {
  document.getElementById("modal-backdrop")?.classList.add("hidden");
}

function switchTab(tab) {
  state.activeTab = tab;
  render();
}

async function addCustomTeam() {
  const input = document.getElementById("custom-team-input");
  const val = input?.value?.trim();
  if (!val) return;
  if (!isTeamFav(val)) {
    state.favorites.favoriteTeams.push(val);
    await saveFavorites();
  }
  render();
}

const mainEl = document.getElementById("main-content");
if (mainEl) {
  mainEl.addEventListener("click", async (e) => {
    const actionEl = e.target.closest("[data-action]");
    if (actionEl) {
      const action = actionEl.dataset.action;
      const val = actionEl.dataset.value;

      if (action === "switch-tab") {
        switchTab(val);
      } else if (action === "set-football-league") {
        state.activeFootballLeague = val;
        if (val === "dfb") state.footballViewMode = "matches";
        render();
      } else if (action === "set-football-mode") {
        state.footballViewMode = val;
        render();
      } else if (action === "toggle-football-favs") {
        state.footballOnlyFavs = !state.footballOnlyFavs;
        render();
      } else if (action === "set-f1-section") {
        state.f1Section = val;
        render();
      } else if (action === "toggle-league") {
        const idx = state.favorites.selectedLeagues.indexOf(val);
        if (idx >= 0) {
          if (state.favorites.selectedLeagues.length > 1) state.favorites.selectedLeagues.splice(idx, 1);
        } else {
          state.favorites.selectedLeagues.push(val);
        }
        await saveFavorites();
        await refreshAll();
      } else if (action === "toggle-fav-team") {
        const idx = state.favorites.favoriteTeams.findIndex((t) => norm(t) === norm(val));
        if (idx >= 0) state.favorites.favoriteTeams.splice(idx, 1);
        else state.favorites.favoriteTeams.push(val);
        await saveFavorites();
        render();
      } else if (action === "add-custom-team") {
        await addCustomTeam();
      } else if (action === "set-picker-league") {
        state.pickerLeague = val;
        if (!state.footballByLeague[val] && invoke) {
          state.footballByLeague[val] = await invoke("fetch_league_bundle", { league: val });
        }
        render();
      } else if (action === "toggle-follow-f1") {
        state.favorites.followFormula1 = !state.favorites.followFormula1;
        await saveFavorites();
        render();
      } else if (action === "toggle-notifications") {
        state.favorites.notificationsEnabled = !state.favorites.notificationsEnabled;
        await saveFavorites();
        render();
      } else if (action === "send-test-notification") {
        if (invoke) {
          await invoke("send_notification", {
            title: "PureSport Erinnerung aktiv",
            body: "Benachrichtigungen funktionieren auf diesem Gerät.",
          });
        }
      }
      return;
    }

    const matchEl = e.target.closest("[data-match-id]");
    if (matchEl) {
      openMatchModal(matchEl.dataset.matchId);
    }
  });

  mainEl.addEventListener("input", (e) => {
    if (e.target.id === "team-search-input") {
      state.teamSearch = e.target.value;
      const listEl = document.getElementById("picker-teams-list");
      if (listEl) listEl.innerHTML = renderPickerTeamsHtml();
    }
  });

  mainEl.addEventListener("change", async (e) => {
    if (e.target.id === "reminder-minutes-select") {
      state.favorites.reminderMinutesBefore = Number(e.target.value) || 30;
      await saveFavorites();
    }
  });

  mainEl.addEventListener("keydown", async (e) => {
    if (e.target.id === "custom-team-input" && e.key === "Enter") {
      e.preventDefault();
      await addCustomTeam();
    }
  });

  mainEl.addEventListener(
    "error",
    (e) => {
      if (e.target.tagName === "IMG") {
        e.target.style.display = "none";
      }
    },
    true
  );
}

document.querySelectorAll(".tab-btn").forEach((btn) => {
  btn.addEventListener("click", () => switchTab(btn.dataset.tab));
});
document.getElementById("refresh-btn")?.addEventListener("click", refreshAll);
document.getElementById("modal-close")?.addEventListener("click", closeModal);
document.getElementById("modal-backdrop")?.addEventListener("click", (e) => {
  if (e.target.id === "modal-backdrop") closeModal();
});
document.addEventListener("keydown", (e) => {
  if (e.key === "Escape") closeModal();
});

(async function init() {
  await loadFavorites();
  render();
  await refreshAll();
})();
