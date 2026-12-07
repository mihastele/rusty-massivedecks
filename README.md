# Rust Massive Decks

A security-hardened, self-hostable **Cards Against Humanity** web game built with a **Rust (`axum` + `tokio`)** backend and a **zero-dependency pure HTML5 / CSS3 / vanilla JavaScript** frontend.

## Highlights

- **Supply-Chain Safe**: Zero `npm`, zero `node_modules`, zero JS bundlers, zero external CDNs. Pure safe Rust (`#![forbid(unsafe_code)]`) with a minimal crate tree.
- **Security Hardened**:
  - Strict `Content-Security-Policy`, `X-Frame-Options: DENY`, `X-Content-Type-Options: nosniff`, `Referrer-Policy: no-referrer`.
  - Zero `innerHTML` usage with user/card data in the frontend.
  - Constant-time password & token verification (`subtle`), CSPRNG (`OsRng`) lobby codes & tokens, first-message WebSocket auth handshake (tokens never in URLs).
  - Origin validation, per-IP token-bucket rate limiting, bounded lobbies/players/custom cards, and automatic idle lobby reaping.
- **427+ Built-in Packs + Custom Cards**: Powered by `Json-Against-Humanity` (`cah-all-compact.json` bundled out of the box), plus a lobby Custom Card builder with JSON/plaintext bulk import & export. Drop additional `.json` packs (like `md-all-compact.json`) into `data/decks/` and they load automatically.
- **Full Party Ruleset (Configurable in Lobby)**:
  - **Rando Cardrissian** (0–10 AI players)
  - **Comedy Writer** (blank white cards written on the spot)
  - **Czar Choices** (Card Czar picks from 2–5 black cards)
  - **Packing Heat** (extra draw on Pick 2+ rounds)
  - **Reboot the Universe** (spend points to redraw hand)
  - **Never Have I Ever** (publicly discard & swap an unknown card)
  - **Winner's Pick** (round winner becomes next Card Czar)
  - **Dramatic Reveal**, **Likes/Reactions**, **Round History**, **Spectator / TV Big Screen Mode**, and **Soft/Hard Stage Timers**.
- **Mobile-First UI**: Responsive touch-friendly cards, numbered multi-pick badges, and sticky action bar.

## Quick Start with Docker Compose

1. Copy `.env.example` to `.env` and adjust `HOST_PORT` or other settings if needed:
   ```bash
   cp .env.example .env
   ```
2. Build and start:
   ```bash
   docker compose up -d --build
   ```
3. Open `http://localhost:8080` in your browser!

## Configuration (Environment Variables)

| Variable | Default | Description |
| :--- | :--- | :--- |
| `HOST` | `0.0.0.0` | Bind IP inside container/process |
| `PORT` | `8080` | Listening HTTP/WS port |
| `HOST_PORT` | `8080` | Exposed host port in `compose.yaml` |
| `DATA_DIR` | `./data/decks` | Directory of `.json` card packs |
| `STATIC_DIR` | `./static` | Static frontend directory |
| `MAX_LOBBIES` | `100` | Maximum concurrent lobbies |
| `MAX_PLAYERS_PER_LOBBY` | `20` | Maximum human players per lobby |
| `MAX_CUSTOM_CARDS` | `200` | Maximum custom cards per lobby |
| `IDLE_LOBBY_TIMEOUT_SECS` | `3600` | Auto-close idle lobbies after N seconds |
| `RATE_LIMIT_PER_SEC` | `20` | Per-IP token refill rate |
| `RATE_LIMIT_BURST` | `60` | Per-IP burst capacity |
| `ALLOWED_ORIGINS` | *(empty)* | Comma-separated allowed origins (for reverse proxies) |
| `TRUST_PROXY_HEADERS` | `false` | Trust `X-Forwarded-For` when behind a reverse proxy |

## Running Locally with Cargo

```bash
cargo run --release
```

## Running Tests & Lints

```bash
cargo test
cargo clippy --all-targets -- -D warnings
```

## License

- Application code: AGPL-3.0-or-later
- Card dataset (`data/decks/cah-all-compact.json`): CC BY-NC-SA 4.0 (see `LICENSE-CARDS`)
