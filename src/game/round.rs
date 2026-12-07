use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::time::Instant;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WhiteCard {
    pub id: u64,
    pub text: String,
    pub source: String,
    pub is_blank: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BlackCardWithSource {
    pub text: String,
    pub pick: u8,
    pub source: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubmittedCard {
    pub card_id: u64,
    #[serde(default)]
    pub custom_text: Option<String>,
}

#[derive(Debug, Clone)]
pub struct PlayEntry {
    pub play_id: String,
    pub player_id: String,
    pub cards: Vec<WhiteCard>,
    pub likes: HashSet<String>,
}

#[derive(Debug, Clone)]
pub enum RoundStage {
    Starting {
        choices: Vec<BlackCardWithSource>,
    },
    Playing {
        call: BlackCardWithSource,
        submissions: HashMap<String, Vec<WhiteCard>>,
    },
    Revealing {
        call: BlackCardWithSource,
        plays: Vec<PlayEntry>,
        revealed_count: usize,
    },
    Judging {
        call: BlackCardWithSource,
        plays: Vec<PlayEntry>,
    },
    Complete {
        call: BlackCardWithSource,
        plays: Vec<PlayEntry>,
        winner_id: String,
        winner_play_id: String,
    },
}

#[derive(Debug, Clone)]
pub struct RoundState {
    pub number: u32,
    pub czar_id: String,
    pub stage: RoundStage,
    pub stage_started_at: Instant,
    pub timed_out: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct PublicPlayEntry {
    pub play_id: String,
    pub player_id: Option<String>,
    pub cards: Vec<WhiteCard>,
    pub likes: usize,
    pub liked_by_me: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "stage", rename_all = "snake_case")]
pub enum PublicRoundStage {
    Starting {
        choices: Option<Vec<BlackCardWithSource>>,
        choice_count: usize,
    },
    Playing {
        call: BlackCardWithSource,
        submitted_player_ids: Vec<String>,
        my_submission: Option<Vec<WhiteCard>>,
    },
    Revealing {
        call: BlackCardWithSource,
        plays: Vec<PublicPlayEntry>,
        total_plays: usize,
        revealed_count: usize,
    },
    Judging {
        call: BlackCardWithSource,
        plays: Vec<PublicPlayEntry>,
    },
    Complete {
        call: BlackCardWithSource,
        plays: Vec<PublicPlayEntry>,
        winner_id: String,
        winner_play_id: String,
    },
}

#[derive(Debug, Clone, Serialize)]
pub struct PublicRound {
    pub number: u32,
    pub czar_id: String,
    pub stage_info: PublicRoundStage,
    pub seconds_remaining: Option<u64>,
    pub timed_out: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct CompletedRoundSummary {
    pub number: u32,
    pub czar_id: String,
    pub call: BlackCardWithSource,
    pub winner_id: String,
    pub winning_cards: Vec<WhiteCard>,
}
