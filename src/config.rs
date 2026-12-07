use std::env;
use std::net::IpAddr;
use std::path::PathBuf;

#[derive(Debug, Clone)]
pub struct AppConfig {
    pub host: IpAddr,
    pub port: u16,
    pub data_dir: PathBuf,
    pub static_dir: PathBuf,
    pub max_lobbies: usize,
    pub max_players_per_lobby: usize,
    pub max_custom_cards: usize,
    pub idle_lobby_timeout_secs: u64,
    pub empty_lobby_timeout_secs: u64,
    pub disconnect_away_grace_secs: u64,
    pub rate_limit_per_sec: u32,
    pub rate_limit_burst: u32,
    pub allowed_origins: Vec<String>,
    pub trust_proxy_headers: bool,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            host: IpAddr::from([0, 0, 0, 0]),
            port: 8080,
            data_dir: PathBuf::from("./data/decks"),
            static_dir: PathBuf::from("./static"),
            max_lobbies: 100,
            max_players_per_lobby: 20,
            max_custom_cards: 200,
            idle_lobby_timeout_secs: 3600,
            empty_lobby_timeout_secs: 60,
            disconnect_away_grace_secs: 30,
            rate_limit_per_sec: 20,
            rate_limit_burst: 60,
            allowed_origins: Vec::new(),
            trust_proxy_headers: false,
        }
    }
}

impl AppConfig {
    pub fn from_env() -> Self {
        let mut cfg = Self::default();

        if let Ok(v) = env::var("HOST") {
            if let Ok(ip) = v.parse::<IpAddr>() {
                cfg.host = ip;
            }
        }
        if let Ok(v) = env::var("PORT") {
            if let Ok(p) = v.parse::<u16>() {
                cfg.port = p;
            }
        }
        if let Ok(v) = env::var("DATA_DIR") {
            if !v.trim().is_empty() {
                cfg.data_dir = PathBuf::from(v);
            }
        }
        if let Ok(v) = env::var("STATIC_DIR") {
            if !v.trim().is_empty() {
                cfg.static_dir = PathBuf::from(v);
            }
        }
        if let Ok(v) = env::var("MAX_LOBBIES") {
            if let Ok(n) = v.parse::<usize>() {
                cfg.max_lobbies = n.clamp(1, 10_000);
            }
        }
        if let Ok(v) = env::var("MAX_PLAYERS_PER_LOBBY") {
            if let Ok(n) = v.parse::<usize>() {
                cfg.max_players_per_lobby = n.clamp(3, 50);
            }
        }
        if let Ok(v) = env::var("MAX_CUSTOM_CARDS") {
            if let Ok(n) = v.parse::<usize>() {
                cfg.max_custom_cards = n.clamp(10, 2000);
            }
        }
        if let Ok(v) = env::var("IDLE_LOBBY_TIMEOUT_SECS") {
            if let Ok(n) = v.parse::<u64>() {
                cfg.idle_lobby_timeout_secs = n.clamp(60, 86_400);
            }
        }
        if let Ok(v) = env::var("EMPTY_LOBBY_TIMEOUT_SECS") {
            if let Ok(n) = v.parse::<u64>() {
                cfg.empty_lobby_timeout_secs = n.clamp(5, 3600);
            }
        }
        if let Ok(v) = env::var("DISCONNECT_AWAY_GRACE_SECS") {
            if let Ok(n) = v.parse::<u64>() {
                cfg.disconnect_away_grace_secs = n.clamp(5, 600);
            }
        }
        if let Ok(v) = env::var("RATE_LIMIT_PER_SEC") {
            if let Ok(n) = v.parse::<u32>() {
                cfg.rate_limit_per_sec = n.clamp(1, 1000);
            }
        }
        if let Ok(v) = env::var("RATE_LIMIT_BURST") {
            if let Ok(n) = v.parse::<u32>() {
                cfg.rate_limit_burst = n.clamp(5, 5000);
            }
        }
        if let Ok(v) = env::var("ALLOWED_ORIGINS") {
            cfg.allowed_origins = v
                .split(',')
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect();
        }
        if let Ok(v) = env::var("TRUST_PROXY_HEADERS") {
            cfg.trust_proxy_headers = matches!(v.to_lowercase().as_str(), "1" | "true" | "yes");
        }

        cfg
    }
}
