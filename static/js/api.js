export async function fetchPacks(query = "", official = null) {
  const params = new URLSearchParams();
  if (query.trim()) params.set("q", query.trim());
  if (official !== null) params.set("official", String(official));
  const res = await fetch(`/api/packs?${params.toString()}`);
  if (!res.ok) throw new Error("Failed to load card packs");
  return res.json();
}

export async function fetchPublicLobbies() {
  const res = await fetch("/api/lobbies");
  if (!res.ok) throw new Error("Failed to load lobbies");
  return res.json();
}

export async function createLobby(payload) {
  const res = await fetch("/api/lobbies", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify(payload),
  });
  const data = await res.json();
  if (!res.ok) throw new Error(data.error || "Failed to create lobby");
  return data;
}

export async function joinLobby(code, payload) {
  const res = await fetch(`/api/lobbies/${encodeURIComponent(code)}/join`, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify(payload),
  });
  const data = await res.json();
  if (!res.ok) throw new Error(data.error || "Failed to join lobby");
  return data;
}

export class LobbySocket {
  constructor(code, token, onState, onError, onClose) {
    this.code = code;
    this.token = token;
    this.onState = onState;
    this.onError = onError;
    this.onClose = onClose;
    this.ws = null;
    this.closedByClient = false;
    this.pingTimer = null;
    this.connect();
  }

  connect() {
    const proto = location.protocol === "https:" ? "wss:" : "ws:";
    const url = `${proto}//${location.host}/ws/${encodeURIComponent(this.code)}`;
    this.ws = new WebSocket(url);

    this.ws.addEventListener("open", () => {
      this.ws.send(JSON.stringify({ type: "auth", token: this.token }));
      this.pingTimer = setInterval(() => {
        if (this.ws && this.ws.readyState === WebSocket.OPEN) {
          this.ws.send(JSON.stringify({ type: "ping" }));
        }
      }, 25000);
    });

    this.ws.addEventListener("message", (ev) => {
      try {
        const msg = JSON.parse(ev.data);
        if (msg.type === "state" && msg.state) {
          this.onState(msg.state);
        } else if (msg.type === "error" && msg.message) {
          this.onError(msg.message);
        }
      } catch {
        // Ignore malformed frame
      }
    });

    this.ws.addEventListener("close", () => {
      if (this.pingTimer) {
        clearInterval(this.pingTimer);
        this.pingTimer = null;
      }
      if (!this.closedByClient) {
        this.onClose();
      }
    });
  }

  sendAction(actionObj) {
    if (!this.ws || this.ws.readyState !== WebSocket.OPEN) {
      this.onError("Not connected to server");
      return;
    }
    this.ws.send(JSON.stringify({ type: "action", ...actionObj }));
  }

  close() {
    this.closedByClient = true;
    if (this.pingTimer) {
      clearInterval(this.pingTimer);
      this.pingTimer = null;
    }
    if (this.ws) {
      this.ws.close();
      this.ws = null;
    }
  }
}
