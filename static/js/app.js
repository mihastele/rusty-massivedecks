import { el, clear, toast, openModal } from "./ui.js";
import {
  fetchPacks,
  fetchPublicLobbies,
  createLobby,
  joinLobby,
  LobbySocket,
} from "./api.js";
import { renderLobbyView } from "./lobby.js";
import { renderGameView, resetSelection } from "./game.js";

const mainView = document.getElementById("main-view");
const topbarActions = document.getElementById("topbar-actions");

let cachedPacks = [];
let currentSession = null; // { code, userId, token }
let socket = null;
let lobbyState = null;
let bigScreenMode = false;

async function init() {
  try {
    cachedPacks = await fetchPacks();
  } catch {
    toast("Could not load card packs", "error");
  }

  const params = new URLSearchParams(location.search);
  const joinCode = params.get("join");

  const saved = sessionStorage.getItem("md_session");
  if (saved && !joinCode) {
    try {
      const parsed = JSON.parse(saved);
      if (parsed?.code && parsed?.token) {
        connectToLobby(parsed);
        return;
      }
    } catch {
      sessionStorage.removeItem("md_session");
    }
  }

  renderHome(joinCode || "");
}

function connectToLobby(session) {
  currentSession = session;
  sessionStorage.setItem("md_session", JSON.stringify(session));
  resetSelection();

  if (socket) socket.close();
  socket = new LobbySocket(
    session.code,
    session.token,
    (newState) => {
      lobbyState = newState;
      renderActiveLobby();
    },
    (errMsg) => toast(errMsg, "error"),
    () => {
      toast("Disconnected from lobby", "error");
      leaveLobby();
    }
  );
}

function leaveLobby() {
  if (socket) {
    try {
      socket.sendAction({ action: "leave" });
    } catch {
      // Ignore if already closed
    }
    socket.close();
    socket = null;
  }
  currentSession = null;
  lobbyState = null;
  bigScreenMode = false;
  document.body.classList.remove("big-screen");
  sessionStorage.removeItem("md_session");
  history.replaceState({}, "", "/");
  renderHome("");
}

function renderActiveLobby() {
  if (!lobbyState) return;
  renderTopbar();

  if (lobbyState.game) {
    renderGameView(mainView, lobbyState, (act) => socket.sendAction(act));
  } else {
    renderLobbyView(mainView, lobbyState, cachedPacks, (act) => socket.sendAction(act));
  }
}

function renderTopbar() {
  clear(topbarActions);
  if (!lobbyState) return;

  const scoresBtn = el("button", {
    class: "btn-sm",
    type: "button",
    text: "Scoreboard",
    onClick: () => showScoreboardModal(lobbyState),
  });

  const tvBtn = el("button", {
    class: "btn-sm",
    type: "button",
    text: bigScreenMode ? "Exit TV Mode" : "TV Mode",
    onClick: () => {
      bigScreenMode = !bigScreenMode;
      document.body.classList.toggle("big-screen", bigScreenMode);
      renderTopbar();
    },
  });

  const leaveBtn = el("button", {
    class: "btn-sm btn-danger",
    type: "button",
    text: "Leave",
    onClick: leaveLobby,
  });

  topbarActions.append(scoresBtn, tvBtn, leaveBtn);
}

function showScoreboardModal(state) {
  const sorted = state.users
    .filter((u) => u.role === "player")
    .slice()
    .sort((a, b) => b.score - a.score);

  const rows = sorted.map((u) =>
    el(
      "div",
      { class: "roster-item" },
      el(
        "div",
        { style: "display:flex;gap:0.4rem;align-items:center;" },
        el("strong", { text: u.name }),
        u.is_ai ? el("span", { class: "badge badge-ai", text: "AI" }) : null,
        u.away ? el("span", { class: "badge badge-away", text: "Away" }) : null
      ),
      el("span", { class: "badge badge-czar", text: `${u.score} pts` })
    )
  );
  openModal("Scoreboard", el("div", {}, rows));
}

async function renderHome(prefillCode) {
  clear(topbarActions);
  clear(mainView);

  const hero = el(
    "div",
    { class: "hero" },
    el("h1", { text: "Cards Against Humanity, Hardened." }),
    el("p", {
      text: "Zero JS dependencies. Memory-safe Rust backend. 400+ card packs, Rando Cardrissian, custom cards, and mobile-first play.",
    })
  );
  mainView.appendChild(hero);

  // Create Lobby Form
  const cLobbyName = el("input", { type: "text", value: "Party Night", maxlength: 60 });
  const cPlayerName = el("input", { type: "text", placeholder: "Your nickname", maxlength: 28 });
  const cPassword = el("input", { type: "password", placeholder: "Optional password", maxlength: 64 });
  const cPublic = el("input", { type: "checkbox", checked: true });

  const createPanel = el(
    "div",
    { class: "panel" },
    el("h2", { text: "Create a Lobby" }),
    el("div", { class: "field" }, el("label", { text: "Lobby Name" }), cLobbyName),
    el("div", { class: "field" }, el("label", { text: "Your Name" }), cPlayerName),
    el("div", { class: "field" }, el("label", { text: "Password (Optional)" }), cPassword),
    el(
      "div",
      { class: "checkbox-row", style: "margin-bottom:0.9rem;" },
      el("span", { text: "Public Lobby" }),
      cPublic
    ),
    el("button", {
      class: "btn-primary",
      type: "button",
      text: "Create Lobby",
      onClick: async () => {
        try {
          const res = await createLobby({
            lobby_name: cLobbyName.value || "Party Night",
            player_name: cPlayerName.value || "Host",
            is_public: cPublic.checked,
            password: cPassword.value || null,
          });
          connectToLobby({ code: res.code, userId: res.user_id, token: res.token });
        } catch (err) {
          toast(err.message, "error");
        }
      },
    })
  );

  // Join Lobby Form
  const jCode = el("input", {
    type: "text",
    placeholder: "6-letter code (e.g. X7K9P2)",
    value: prefillCode,
    maxlength: 10,
  });
  const jName = el("input", { type: "text", placeholder: "Your nickname", maxlength: 28 });
  const jPassword = el("input", { type: "password", placeholder: "Password (if required)", maxlength: 64 });
  const jRole = el(
    "select",
    {},
    el("option", { value: "player", text: "Join as Player" }),
    el("option", { value: "spectator", text: "Join as Spectator / TV" })
  );

  const joinPanel = el(
    "div",
    { class: "panel" },
    el("h2", { text: "Join a Lobby" }),
    el("div", { class: "field" }, el("label", { text: "Lobby Code" }), jCode),
    el("div", { class: "field" }, el("label", { text: "Your Name" }), jName),
    el("div", { class: "field" }, el("label", { text: "Password" }), jPassword),
    el("div", { class: "field" }, el("label", { text: "Role" }), jRole),
    el("button", {
      class: "btn-primary",
      type: "button",
      text: "Join Lobby",
      onClick: async () => {
        const code = jCode.value.trim().toUpperCase();
        if (!code) {
          toast("Enter a lobby code", "error");
          return;
        }
        try {
          const res = await joinLobby(code, {
            player_name: jName.value || "Player",
            password: jPassword.value || null,
            role: jRole.value,
          });
          connectToLobby({ code: res.code, userId: res.user_id, token: res.token });
        } catch (err) {
          toast(err.message, "error");
        }
      },
    })
  );

  mainView.appendChild(el("div", { class: "grid-2" }, createPanel, joinPanel));

  // Public Lobbies List
  const lobbiesListNode = el("div", { text: "Loading public lobbies..." });
  const refreshBtn = el("button", {
    class: "btn-sm",
    type: "button",
    text: "Refresh",
    onClick: () => loadLobbies(),
  });

  mainView.appendChild(
    el(
      "div",
      { class: "panel" },
      el(
        "div",
        { style: "display:flex;align-items:center;justify-content:space-between;margin-bottom:0.75rem;" },
        el("h3", { style: "margin:0;", text: "Public Lobbies" }),
        refreshBtn
      ),
      lobbiesListNode
    )
  );

  async function loadLobbies() {
    try {
      const list = await fetchPublicLobbies();
      clear(lobbiesListNode);
      if (!list.length) {
        lobbiesListNode.appendChild(
          el("p", { style: "color:var(--text-muted);margin:0;", text: "No public lobbies active right now. Create one above!" })
        );
        return;
      }
      for (const l of list) {
        lobbiesListNode.appendChild(
          el(
            "div",
            { class: "roster-item" },
            el(
              "div",
              {},
              el("strong", { text: l.name }),
              el("div", {
                style: "font-size:0.8rem;color:var(--text-muted);",
                text: `Code: ${l.code} • ${l.player_count} Player(s) • ${l.in_game ? "In Game" : "Setting Up"}${l.has_password ? " • Passworded" : ""}`,
              })
            ),
            el("button", {
              class: "btn-sm btn-primary",
              type: "button",
              text: "Select",
              onClick: () => {
                jCode.value = l.code;
                jName.focus();
              },
            })
          )
        );
      }
    } catch {
      lobbiesListNode.textContent = "Failed to load lobbies.";
    }
  }

  loadLobbies();
}

init();
