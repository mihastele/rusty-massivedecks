use crate::decks::{CustomDeck, DeckCatalog};
use crate::error::AppError;
use crate::game::round::{
    BlackCardWithSource, CompletedRoundSummary, PlayEntry, PublicPlayEntry, PublicRound,
    PublicRoundStage, RoundStage, RoundState, SubmittedCard, WhiteCard,
};
use crate::game::rules::{Rules, TimeLimitMode, AI_NAMES};
use rand::rngs::OsRng;
use rand::seq::SliceRandom;
use rand::Rng;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::time::Instant;
use subtle::ConstantTimeEq;

const CODE_ALPHABET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";

pub fn generate_lobby_code() -> String {
    let mut rng = OsRng;
    (0..6)
        .map(|_| {
            let idx = rng.gen_range(0..CODE_ALPHABET.len());
            CODE_ALPHABET[idx] as char
        })
        .collect()
}

pub fn generate_token() -> String {
    let mut bytes = [0u8; 32];
    OsRng.fill(&mut bytes);
    let mut out = String::with_capacity(64);
    for b in bytes {
        use std::fmt::Write;
        let _ = write!(out, "{b:02x}");
    }
    out
}

pub fn constant_time_eq(a: &str, b: &str) -> bool {
    a.as_bytes().ct_eq(b.as_bytes()).into()
}

pub fn sanitize_name(raw: &str, max_len: usize, fallback: &str) -> String {
    let cleaned: String = raw
        .trim()
        .chars()
        .filter(|c| !c.is_control())
        .take(max_len)
        .collect();
    if cleaned.is_empty() {
        fallback.to_string()
    } else {
        cleaned
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum UserRole {
    Player,
    Spectator,
}

#[derive(Debug, Clone)]
pub struct User {
    pub id: String,
    pub name: String,
    pub token: String,
    pub role: UserRole,
    pub is_ai: bool,
    pub away: bool,
    pub connected: bool,
    pub disconnected_at: Option<Instant>,
    pub score: u16,
    pub hand: Vec<WhiteCard>,
}

#[derive(Debug, Clone, Serialize)]
pub struct PublicUser {
    pub id: String,
    pub name: String,
    pub role: UserRole,
    pub is_ai: bool,
    pub away: bool,
    pub connected: bool,
    pub score: u16,
    pub is_host: bool,
}

#[derive(Debug, Clone)]
pub struct GameState {
    pub white_draw: Vec<WhiteCard>,
    pub white_discard: Vec<WhiteCard>,
    pub black_draw: Vec<BlackCardWithSource>,
    pub black_discard: Vec<BlackCardWithSource>,
    pub round: RoundState,
    pub czar_cursor: usize,
    pub history: Vec<CompletedRoundSummary>,
    pub winner_id: Option<String>,
    pub announcement: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct PublicGameState {
    pub round: PublicRound,
    pub my_hand: Vec<WhiteCard>,
    pub history: Vec<CompletedRoundSummary>,
    pub winner_id: Option<String>,
    pub announcement: Option<String>,
    pub white_remaining: usize,
    pub black_remaining: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct LobbySummary {
    pub code: String,
    pub name: String,
    pub player_count: usize,
    pub spectator_count: usize,
    pub has_password: bool,
    pub in_game: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct PublicLobbyState {
    pub code: String,
    pub name: String,
    pub is_public: bool,
    pub has_password: bool,
    pub owner_id: String,
    pub my_id: String,
    pub users: Vec<PublicUser>,
    pub selected_packs: Vec<String>,
    pub custom_deck: CustomDeck,
    pub rules: Rules,
    pub game: Option<PublicGameState>,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum ClientAction {
    Configure {
        name: String,
        is_public: bool,
        #[serde(default)]
        password: Option<String>,
        selected_packs: Vec<String>,
        rules: Rules,
    },
    AddCustomWhite {
        text: String,
    },
    RemoveCustomWhite {
        index: usize,
    },
    AddCustomBlack {
        text: String,
    },
    RemoveCustomBlack {
        index: usize,
    },
    ImportCustomDeck {
        data: String,
    },
    ClearCustomDeck,
    SetRole {
        role: UserRole,
    },
    SetAway {
        away: bool,
    },
    KickUser {
        user_id: String,
    },
    TransferHost {
        user_id: String,
    },
    SetUserAway {
        user_id: String,
        away: bool,
    },
    StartGame,
    EndGame,
    NextRound,
    PickCall {
        index: usize,
    },
    SubmitPlay {
        cards: Vec<SubmittedCard>,
    },
    TakeBackPlay,
    RebootHand,
    NeverHaveIEver {
        card_id: u64,
    },
    RevealNext,
    SkipReveal,
    JudgeWinner {
        play_id: String,
    },
    ToggleLike {
        play_id: String,
    },
    ForceAdvanceTimer,
    Leave,
}

pub struct Lobby {
    pub code: String,
    pub name: String,
    pub is_public: bool,
    pub password: Option<String>,
    pub owner_id: String,
    pub next_user_num: u64,
    pub users: Vec<User>,
    pub selected_packs: Vec<String>,
    pub custom_deck: CustomDeck,
    pub rules: Rules,
    pub game: Option<GameState>,
    pub last_activity: Instant,
    pub all_humans_offline_since: Option<Instant>,
}

impl Lobby {
    pub fn new(
        code: String,
        lobby_name: String,
        owner_name: String,
        is_public: bool,
        password: Option<String>,
        catalog: &DeckCatalog,
    ) -> (Self, String, String) {
        let owner_id = "u1".to_string();
        let owner_token = generate_token();
        let clean_lobby_name = sanitize_name(&lobby_name, 60, "Cards Against Humanity");
        let clean_owner_name = sanitize_name(&owner_name, 28, "Host");

        let clean_pw = password
            .map(|p| p.trim().chars().take(64).collect::<String>())
            .filter(|p| !p.is_empty());

        let mut default_packs = Vec::new();
        if let Some(main_pack) = catalog
            .packs
            .iter()
            .find(|p| p.meta.official && p.meta.name.to_lowercase().contains("main deck"))
        {
            default_packs.push(main_pack.meta.id.clone());
        } else if let Some(first) = catalog.packs.first() {
            default_packs.push(first.meta.id.clone());
        }

        let lobby = Self {
            code,
            name: clean_lobby_name,
            is_public,
            password: clean_pw,
            owner_id: owner_id.clone(),
            next_user_num: 2,
            users: vec![User {
                id: owner_id.clone(),
                name: clean_owner_name,
                token: owner_token.clone(),
                role: UserRole::Player,
                is_ai: false,
                away: false,
                connected: true,
                disconnected_at: None,
                score: 0,
                hand: Vec::new(),
            }],
            selected_packs: default_packs,
            custom_deck: CustomDeck::default(),
            rules: Rules::default(),
            game: None,
            last_activity: Instant::now(),
            all_humans_offline_since: None,
        };

        (lobby, owner_id, owner_token)
    }

    pub fn touch(&mut self) {
        self.last_activity = Instant::now();
    }

    pub fn human_count(&self) -> usize {
        self.users.iter().filter(|u| !u.is_ai).count()
    }

    pub fn find_user_by_token(&self, token: &str) -> Option<&User> {
        self.users
            .iter()
            .find(|u| !u.is_ai && constant_time_eq(&u.token, token))
    }

    pub fn join_user(
        &mut self,
        name: &str,
        password: Option<&str>,
        role: UserRole,
        server_max_players: usize,
    ) -> Result<(String, String), AppError> {
        if let Some(ref expected) = self.password {
            let provided = password.unwrap_or("");
            if !constant_time_eq(expected, provided) {
                return Err(AppError::Unauthorized("Incorrect lobby password".to_string()));
            }
        }

        let max_humans = self.rules.max_players.min(server_max_players);
        if self.human_count() >= max_humans {
            return Err(AppError::Conflict("Lobby is full".to_string()));
        }

        let clean_name = sanitize_name(name, 28, "Player");
        let id = format!("u{}", self.next_user_num);
        self.next_user_num += 1;
        let token = generate_token();

        let mut user = User {
            id: id.clone(),
            name: clean_name,
            token: token.clone(),
            role,
            is_ai: false,
            away: false,
            connected: true,
            disconnected_at: None,
            score: 0,
            hand: Vec::new(),
        };

        self.all_humans_offline_since = None;

        if role == UserRole::Player {
            if let Some(ref mut game) = self.game {
                let needed = self.rules.hand_size as usize;
                draw_white_cards(game, &mut user.hand, needed, false);
            }
        }

        self.users.push(user);
        self.touch();
        Ok((id, token))
    }

    pub fn summary(&self) -> LobbySummary {
        let player_count = self
            .users
            .iter()
            .filter(|u| u.role == UserRole::Player && !u.is_ai)
            .count();
        let spectator_count = self
            .users
            .iter()
            .filter(|u| u.role == UserRole::Spectator)
            .count();
        LobbySummary {
            code: self.code.clone(),
            name: self.name.clone(),
            player_count,
            spectator_count,
            has_password: self.password.is_some(),
            in_game: self.game.is_some(),
        }
    }

    pub fn public_state_for(&self, viewer_id: &str) -> PublicLobbyState {
        let users = self
            .users
            .iter()
            .map(|u| PublicUser {
                id: u.id.clone(),
                name: u.name.clone(),
                role: u.role,
                is_ai: u.is_ai,
                away: u.away,
                connected: u.connected,
                score: u.score,
                is_host: u.id == self.owner_id,
            })
            .collect();

        let game = self.game.as_ref().map(|g| {
            let my_hand = self
                .users
                .iter()
                .find(|u| u.id == viewer_id)
                .map(|u| u.hand.clone())
                .unwrap_or_default();

            PublicGameState {
                round: self.censor_round(&g.round, viewer_id),
                my_hand,
                history: g.history.clone(),
                winner_id: g.winner_id.clone(),
                announcement: g.announcement.clone(),
                white_remaining: g.white_draw.len(),
                black_remaining: g.black_draw.len(),
            }
        });

        PublicLobbyState {
            code: self.code.clone(),
            name: self.name.clone(),
            is_public: self.is_public,
            has_password: self.password.is_some(),
            owner_id: self.owner_id.clone(),
            my_id: viewer_id.to_string(),
            users,
            selected_packs: self.selected_packs.clone(),
            custom_deck: self.custom_deck.clone(),
            rules: self.rules.clone(),
            game,
        }
    }

    fn censor_round(&self, round: &RoundState, viewer_id: &str) -> PublicRound {
        let elapsed = round.stage_started_at.elapsed().as_secs();
        let stage_limit = match &round.stage {
            RoundStage::Starting { .. } => self.rules.starting_seconds,
            RoundStage::Playing { .. } => self.rules.playing_seconds,
            RoundStage::Revealing { .. } => self.rules.revealing_seconds,
            RoundStage::Judging { .. } => self.rules.judging_seconds,
            RoundStage::Complete { .. } => None,
        };
        let seconds_remaining = stage_limit.map(|lim| (lim as u64).saturating_sub(elapsed));

        let stage_info = match &round.stage {
            RoundStage::Starting { choices } => PublicRoundStage::Starting {
                choices: if viewer_id == round.czar_id {
                    Some(choices.clone())
                } else {
                    None
                },
                choice_count: choices.len(),
            },
            RoundStage::Playing { call, submissions } => PublicRoundStage::Playing {
                call: call.clone(),
                submitted_player_ids: submissions.keys().cloned().collect(),
                my_submission: submissions.get(viewer_id).cloned(),
            },
            RoundStage::Revealing {
                call,
                plays,
                revealed_count,
            } => {
                let visible = plays
                    .iter()
                    .take(*revealed_count)
                    .map(|p| PublicPlayEntry {
                        play_id: p.play_id.clone(),
                        player_id: None,
                        cards: p.cards.clone(),
                        likes: p.likes.len(),
                        liked_by_me: p.likes.contains(viewer_id),
                    })
                    .collect();
                PublicRoundStage::Revealing {
                    call: call.clone(),
                    plays: visible,
                    total_plays: plays.len(),
                    revealed_count: *revealed_count,
                }
            }
            RoundStage::Judging { call, plays } => {
                let visible = plays
                    .iter()
                    .map(|p| PublicPlayEntry {
                        play_id: p.play_id.clone(),
                        player_id: None,
                        cards: p.cards.clone(),
                        likes: p.likes.len(),
                        liked_by_me: p.likes.contains(viewer_id),
                    })
                    .collect();
                PublicRoundStage::Judging {
                    call: call.clone(),
                    plays: visible,
                }
            }
            RoundStage::Complete {
                call,
                plays,
                winner_id,
                winner_play_id,
            } => {
                let visible = plays
                    .iter()
                    .map(|p| PublicPlayEntry {
                        play_id: p.play_id.clone(),
                        player_id: Some(p.player_id.clone()),
                        cards: p.cards.clone(),
                        likes: p.likes.len(),
                        liked_by_me: p.likes.contains(viewer_id),
                    })
                    .collect();
                PublicRoundStage::Complete {
                    call: call.clone(),
                    plays: visible,
                    winner_id: winner_id.clone(),
                    winner_play_id: winner_play_id.clone(),
                }
            }
        };

        PublicRound {
            number: round.number,
            czar_id: round.czar_id.clone(),
            stage_info,
            seconds_remaining,
            timed_out: round.timed_out,
        }
    }

    pub fn sync_rando_users(&mut self) {
        let target = self.rules.house_rules.rando_count as usize;
        let current_ai: Vec<String> = self
            .users
            .iter()
            .filter(|u| u.is_ai)
            .map(|u| u.id.clone())
            .collect();

        if current_ai.len() > target {
            let to_remove = current_ai.len() - target;
            let remove_ids: HashSet<String> =
                current_ai.into_iter().rev().take(to_remove).collect();
            self.users.retain(|u| !remove_ids.contains(&u.id));
        } else if current_ai.len() < target {
            let existing_names: HashSet<String> =
                self.users.iter().map(|u| u.name.clone()).collect();
            let mut added = current_ai.len();
            for &ai_name in AI_NAMES {
                if added >= target {
                    break;
                }
                if existing_names.contains(ai_name) {
                    continue;
                }
                let id = format!("ai{}", self.next_user_num);
                self.next_user_num += 1;
                let mut hand = Vec::new();
                if let Some(ref mut game) = self.game {
                    draw_white_cards(game, &mut hand, self.rules.hand_size as usize, true);
                }
                self.users.push(User {
                    id,
                    name: ai_name.to_string(),
                    token: String::new(),
                    role: UserRole::Player,
                    is_ai: true,
                    away: false,
                    connected: true,
                    disconnected_at: None,
                    score: 0,
                    hand,
                });
                added += 1;
            }
        }
    }

    pub fn handle_action(
        &mut self,
        actor_id: &str,
        action: ClientAction,
        catalog: &DeckCatalog,
        server_max_players: usize,
        max_custom_cards: usize,
    ) -> Result<(), AppError> {
        self.touch();

        match action {
            ClientAction::Configure {
                name,
                is_public,
                password,
                selected_packs,
                mut rules,
            } => {
                self.require_host(actor_id)?;
                self.name = sanitize_name(&name, 60, "Cards Against Humanity");
                self.is_public = is_public;
                if let Some(pw) = password {
                    let trimmed: String = pw.trim().chars().take(64).collect();
                    self.password = if trimmed.is_empty() {
                        None
                    } else {
                        Some(trimmed)
                    };
                }
                self.selected_packs = selected_packs
                    .into_iter()
                    .filter(|id| catalog.pack_by_id(id).is_some())
                    .take(100)
                    .collect();
                rules.sanitize(server_max_players);
                self.rules = rules;
                self.sync_rando_users();
                Ok(())
            }
            ClientAction::AddCustomWhite { text } => {
                self.require_host(actor_id)?;
                self.custom_deck
                    .add_white(&text, max_custom_cards)
                    .map_err(AppError::BadRequest)?;
                Ok(())
            }
            ClientAction::RemoveCustomWhite { index } => {
                self.require_host(actor_id)?;
                if index < self.custom_deck.white.len() {
                    self.custom_deck.white.remove(index);
                }
                Ok(())
            }
            ClientAction::AddCustomBlack { text } => {
                self.require_host(actor_id)?;
                self.custom_deck
                    .add_black(&text, max_custom_cards)
                    .map_err(AppError::BadRequest)?;
                Ok(())
            }
            ClientAction::RemoveCustomBlack { index } => {
                self.require_host(actor_id)?;
                if index < self.custom_deck.black.len() {
                    self.custom_deck.black.remove(index);
                }
                Ok(())
            }
            ClientAction::ImportCustomDeck { data } => {
                self.require_host(actor_id)?;
                self.custom_deck
                    .import_bulk(&data, max_custom_cards)
                    .map_err(AppError::BadRequest)?;
                Ok(())
            }
            ClientAction::ClearCustomDeck => {
                self.require_host(actor_id)?;
                self.custom_deck.white.clear();
                self.custom_deck.black.clear();
                Ok(())
            }
            ClientAction::SetRole { role } => {
                let hand_size = self.rules.hand_size as usize;
                let user = self
                    .users
                    .iter_mut()
                    .find(|u| u.id == actor_id)
                    .ok_or_else(|| AppError::NotFound("User not found".to_string()))?;
                user.role = role;
                if role == UserRole::Player && user.hand.is_empty() {
                    if let Some(ref mut game) = self.game {
                        draw_white_cards(game, &mut user.hand, hand_size, false);
                    }
                }
                Ok(())
            }
            ClientAction::SetAway { away } => {
                let user = self
                    .users
                    .iter_mut()
                    .find(|u| u.id == actor_id)
                    .ok_or_else(|| AppError::NotFound("User not found".to_string()))?;
                user.away = away;
                self.check_auto_advance_playing();
                Ok(())
            }
            ClientAction::KickUser { user_id } => {
                self.require_host(actor_id)?;
                if user_id == self.owner_id {
                    return Err(AppError::BadRequest("Cannot kick the host".to_string()));
                }
                let before = self.users.len();
                self.users.retain(|u| u.id != user_id);
                if self.users.len() == before {
                    return Err(AppError::NotFound("User not found".to_string()));
                }
                self.check_auto_advance_playing();
                Ok(())
            }
            ClientAction::TransferHost { user_id } => {
                self.require_host(actor_id)?;
                let target = self
                    .users
                    .iter()
                    .find(|u| u.id == user_id && !u.is_ai)
                    .ok_or_else(|| AppError::BadRequest("Invalid host target".to_string()))?;
                self.owner_id = target.id.clone();
                Ok(())
            }
            ClientAction::SetUserAway { user_id, away } => {
                self.require_host(actor_id)?;
                let user = self
                    .users
                    .iter_mut()
                    .find(|u| u.id == user_id)
                    .ok_or_else(|| AppError::NotFound("User not found".to_string()))?;
                user.away = away;
                self.check_auto_advance_playing();
                Ok(())
            }
            ClientAction::StartGame => {
                self.require_host(actor_id)?;
                self.start_game(catalog)
            }
            ClientAction::EndGame => {
                self.require_host(actor_id)?;
                self.game = None;
                for u in &mut self.users {
                    u.score = 0;
                    u.hand.clear();
                }
                Ok(())
            }
            ClientAction::NextRound => {
                let next_czar = match self.game.as_ref().map(|g| (&g.round.stage, &g.winner_id)) {
                    Some((RoundStage::Complete { winner_id, .. }, None)) => {
                        if self.rules.house_rules.winners_pick {
                            Some(winner_id.clone())
                        } else {
                            None
                        }
                    }
                    _ => {
                        return Err(AppError::Conflict(
                            "Round is not ready for next round".to_string(),
                        ))
                    }
                };
                self.advance_to_next_round(next_czar.as_deref())
            }
            ClientAction::PickCall { index } => self.pick_call(actor_id, index),
            ClientAction::SubmitPlay { cards } => self.submit_play(actor_id, cards),
            ClientAction::TakeBackPlay => self.take_back_play(actor_id),
            ClientAction::RebootHand => self.reboot_hand(actor_id),
            ClientAction::NeverHaveIEver { card_id } => self.never_have_i_ever(actor_id, card_id),
            ClientAction::RevealNext => self.reveal_next(actor_id),
            ClientAction::SkipReveal => self.skip_reveal(actor_id),
            ClientAction::JudgeWinner { play_id } => self.judge_winner(actor_id, &play_id),
            ClientAction::ToggleLike { play_id } => self.toggle_like(actor_id, &play_id),
            ClientAction::ForceAdvanceTimer => self.force_advance_timer(actor_id),
            ClientAction::Leave => {
                self.remove_user(actor_id);
                Ok(())
            }
        }
    }

    pub fn mark_user_connected(&mut self, user_id: &str) {
        if let Some(u) = self.users.iter_mut().find(|u| u.id == user_id) {
            u.connected = true;
            u.disconnected_at = None;
            u.away = false;
        }
        self.all_humans_offline_since = None;
        self.touch();
    }

    pub fn mark_user_disconnected(&mut self, user_id: &str) {
        if let Some(u) = self.users.iter_mut().find(|u| u.id == user_id) {
            u.connected = false;
            u.disconnected_at = Some(Instant::now());
        }
        let any_human_connected = self.users.iter().any(|u| !u.is_ai && u.connected);
        if !any_human_connected && self.all_humans_offline_since.is_none() {
            self.all_humans_offline_since = Some(Instant::now());
        }
    }

    pub fn remove_user(&mut self, user_id: &str) {
        self.users.retain(|u| u.id != user_id);
        if self.owner_id == user_id {
            if let Some(next_host) = self
                .users
                .iter()
                .find(|u| !u.is_ai && u.connected)
                .or_else(|| self.users.iter().find(|u| !u.is_ai))
            {
                self.owner_id = next_host.id.clone();
            }
        }
        let any_human_connected = self.users.iter().any(|u| !u.is_ai && u.connected);
        if !any_human_connected && self.all_humans_offline_since.is_none() {
            self.all_humans_offline_since = Some(Instant::now());
        }
        self.check_auto_advance_playing();
    }

    pub fn tick_disconnects(&mut self, grace_secs: u64) -> bool {
        let mut changed = false;
        for u in &mut self.users {
            if !u.is_ai && !u.connected && !u.away {
                if let Some(disc_at) = u.disconnected_at {
                    if disc_at.elapsed().as_secs() >= grace_secs {
                        u.away = true;
                        changed = true;
                    }
                }
            }
        }

        if changed {
            let owner_offline = self
                .users
                .iter()
                .find(|u| u.id == self.owner_id)
                .is_some_and(|u| !u.connected && u.away);
            if owner_offline {
                if let Some(next_host) = self.users.iter().find(|u| !u.is_ai && u.connected) {
                    self.owner_id = next_host.id.clone();
                }
            }
            self.check_auto_advance_playing();
        }
        changed
    }

    fn require_host(&self, actor_id: &str) -> Result<(), AppError> {
        if self.owner_id != actor_id {
            return Err(AppError::Forbidden("Only the host can perform this action".to_string()));
        }
        Ok(())
    }

    fn start_game(&mut self, catalog: &DeckCatalog) -> Result<(), AppError> {
        self.sync_rando_users();

        let active_players: Vec<&User> = self
            .users
            .iter()
            .filter(|u| u.role == UserRole::Player && !u.away)
            .collect();
        let human_players = active_players.iter().filter(|u| !u.is_ai).count();

        if human_players < 1 || active_players.len() < 3 {
            return Err(AppError::BadRequest(
                "Need at least 3 active players (including Rando AI) to start".to_string(),
            ));
        }

        let mut white_pool: Vec<(String, String, bool)> = Vec::new();
        let mut black_pool: Vec<BlackCardWithSource> = Vec::new();

        let exclusive_blanks = self
            .rules
            .house_rules
            .comedy_writer
            .as_ref()
            .is_some_and(|cw| cw.exclusive);

        for pack_id in &self.selected_packs {
            if let Some(pack) = catalog.pack_by_id(pack_id) {
                if !exclusive_blanks {
                    for &w_idx in &pack.white_indices {
                        if let Some(text) = catalog.white.get(w_idx) {
                            white_pool.push((text.clone(), pack.meta.name.clone(), false));
                        }
                    }
                }
                for &b_idx in &pack.black_indices {
                    if let Some(b) = catalog.black.get(b_idx) {
                        black_pool.push(BlackCardWithSource {
                            text: b.text.clone(),
                            pick: b.pick,
                            source: pack.meta.name.clone(),
                        });
                    }
                }
            }
        }

        if !exclusive_blanks {
            for w in &self.custom_deck.white {
                white_pool.push((w.clone(), "Custom Deck".to_string(), false));
            }
        }
        for b in &self.custom_deck.black {
            black_pool.push(BlackCardWithSource {
                text: b.text.clone(),
                pick: b.pick,
                source: "Custom Deck".to_string(),
            });
        }

        if let Some(ref cw) = self.rules.house_rules.comedy_writer {
            for _ in 0..cw.count {
                white_pool.push((
                    "________ (Blank Card)".to_string(),
                    "Comedy Writer".to_string(),
                    true,
                ));
            }
        }

        if black_pool.is_empty() {
            return Err(AppError::BadRequest(
                "Selected packs & custom cards have no Black prompt cards".to_string(),
            ));
        }
        let min_white = active_players.len() * (self.rules.hand_size as usize);
        if white_pool.len() < min_white.max(15) {
            return Err(AppError::BadRequest(format!(
                "Not enough White cards ({} available, need at least {})",
                white_pool.len(),
                min_white.max(15)
            )));
        }

        white_pool.shuffle(&mut OsRng);
        black_pool.shuffle(&mut OsRng);

        let mut next_card_id = 1u64;
        let white_draw: Vec<WhiteCard> = white_pool
            .into_iter()
            .map(|(text, source, is_blank)| {
                let id = next_card_id;
                next_card_id += 1;
                WhiteCard {
                    id,
                    text,
                    source,
                    is_blank,
                }
            })
            .collect();

        for u in &mut self.users {
            u.score = 0;
            u.hand.clear();
        }

        let mut game = GameState {
            white_draw,
            white_discard: Vec::new(),
            black_draw: black_pool,
            black_discard: Vec::new(),
            round: RoundState {
                number: 0,
                czar_id: String::new(),
                stage: RoundStage::Starting { choices: vec![] },
                stage_started_at: Instant::now(),
                timed_out: false,
            },
            czar_cursor: 0,
            history: Vec::new(),
            winner_id: None,
            announcement: None,
        };

        let hand_size = self.rules.hand_size as usize;
        for u in &mut self.users {
            if u.role == UserRole::Player {
                draw_white_cards(&mut game, &mut u.hand, hand_size, u.is_ai);
            }
        }

        self.game = Some(game);
        self.advance_to_next_round(None)
    }

    fn pick_next_czar(&mut self, forced_czar_id: Option<&str>) -> Result<String, AppError> {
        let eligible: Vec<String> = self
            .users
            .iter()
            .filter(|u| u.role == UserRole::Player && !u.is_ai && !u.away)
            .map(|u| u.id.clone())
            .collect();

        if eligible.is_empty() {
            return Err(AppError::Conflict("No active human players to be Card Czar".to_string()));
        }

        if let Some(forced) = forced_czar_id {
            if eligible.iter().any(|id| id == forced) {
                return Ok(forced.to_string());
            }
        }

        let game = self.game.as_mut().unwrap();
        let idx = game.czar_cursor % eligible.len();
        game.czar_cursor = idx + 1;
        Ok(eligible[idx].clone())
    }

    fn advance_to_next_round(&mut self, forced_czar_id: Option<&str>) -> Result<(), AppError> {
        let czar_id = self.pick_next_czar(forced_czar_id)?;
        let czar_choices = self.rules.house_rules.czar_choices.as_ref().map(|c| c.choices);

        let next_num = {
            let game = self.game.as_mut().unwrap();
            game.announcement = None;
            game.round.number + 1
        };

        if let Some(choice_count) = czar_choices {
            let choices = {
                let game = self.game.as_mut().unwrap();
                draw_black_cards(game, choice_count as usize)
            };
            let game = self.game.as_mut().unwrap();
            game.round = RoundState {
                number: next_num,
                czar_id,
                stage: RoundStage::Starting { choices },
                stage_started_at: Instant::now(),
                timed_out: false,
            };
        } else {
            let call = {
                let game = self.game.as_mut().unwrap();
                draw_black_cards(game, 1).into_iter().next().ok_or_else(|| {
                    AppError::Conflict("No black cards available".to_string())
                })?
            };
            self.begin_playing_stage(next_num, czar_id, call);
        }

        Ok(())
    }

    fn begin_playing_stage(&mut self, round_num: u32, czar_id: String, call: BlackCardWithSource) {
        let pick = call.pick as usize;
        let packing_heat_extra = if self.rules.house_rules.packing_heat && pick >= 2 {
            pick - 1
        } else {
            0
        };
        let target_hand = (self.rules.hand_size as usize) + packing_heat_extra;

        let game = self.game.as_mut().unwrap();
        for u in &mut self.users {
            if u.role == UserRole::Player
                && u.id != czar_id
                && !u.away
                && u.hand.len() < target_hand
            {
                let need = target_hand - u.hand.len();
                draw_white_cards(game, &mut u.hand, need, u.is_ai);
            }
        }

        let mut submissions = HashMap::new();
        for u in &mut self.users {
            if u.is_ai && u.role == UserRole::Player && !u.away && u.hand.len() >= pick {
                let mut played = Vec::with_capacity(pick);
                for _ in 0..pick {
                    let idx = OsRng.gen_range(0..u.hand.len());
                    let mut card = u.hand.remove(idx);
                    if card.is_blank {
                        card.text = "[Rando's unprintable thoughts]".to_string();
                    }
                    played.push(card);
                }
                submissions.insert(u.id.clone(), played);
            }
        }

        game.round = RoundState {
            number: round_num,
            czar_id,
            stage: RoundStage::Playing { call, submissions },
            stage_started_at: Instant::now(),
            timed_out: false,
        };

        self.check_auto_advance_playing();
    }

    fn pick_call(&mut self, actor_id: &str, index: usize) -> Result<(), AppError> {
        let (round_num, czar_id, chosen) = {
            let game = self
                .game
                .as_mut()
                .ok_or_else(|| AppError::Conflict("No active game".to_string()))?;
            if game.round.czar_id != actor_id {
                return Err(AppError::Forbidden("Only the Card Czar can choose the prompt".to_string()));
            }
            let RoundStage::Starting { ref mut choices } = game.round.stage else {
                return Err(AppError::Conflict("Round is not in Starting stage".to_string()));
            };
            if index >= choices.len() {
                return Err(AppError::BadRequest("Invalid call choice index".to_string()));
            }
            let chosen = choices.remove(index);
            for unchosen in choices.drain(..) {
                game.black_discard.push(unchosen);
            }
            (game.round.number, game.round.czar_id.clone(), chosen)
        };

        self.begin_playing_stage(round_num, czar_id, chosen);
        Ok(())
    }

    fn submit_play(&mut self, actor_id: &str, cards: Vec<SubmittedCard>) -> Result<(), AppError> {
        let game = self
            .game
            .as_mut()
            .ok_or_else(|| AppError::Conflict("No active game".to_string()))?;

        if game.round.czar_id == actor_id {
            return Err(AppError::Forbidden("The Card Czar cannot play white cards".to_string()));
        }

        let RoundStage::Playing {
            ref call,
            ref mut submissions,
        } = game.round.stage
        else {
            return Err(AppError::Conflict("Round is not in Playing stage".to_string()));
        };

        if submissions.contains_key(actor_id) {
            return Err(AppError::Conflict("You have already submitted for this round".to_string()));
        }

        if cards.len() != call.pick as usize {
            return Err(AppError::BadRequest(format!(
                "Expected {} card(s), got {}",
                call.pick,
                cards.len()
            )));
        }

        let user = self
            .users
            .iter_mut()
            .find(|u| u.id == actor_id && u.role == UserRole::Player)
            .ok_or_else(|| AppError::Forbidden("Only active players can submit".to_string()))?;

        let mut seen_ids = HashSet::new();
        for sc in &cards {
            if !seen_ids.insert(sc.card_id) {
                return Err(AppError::BadRequest("Duplicate card in submission".to_string()));
            }
            if !user.hand.iter().any(|c| c.id == sc.card_id) {
                return Err(AppError::BadRequest("Card not in your hand".to_string()));
            }
        }

        let mut played = Vec::with_capacity(cards.len());
        for sc in cards {
            let pos = user.hand.iter().position(|c| c.id == sc.card_id).unwrap();
            let mut card = user.hand.remove(pos);
            if card.is_blank {
                let text = sc
                    .custom_text
                    .as_deref()
                    .map(|s| sanitize_name(s, 200, ""))
                    .unwrap_or_default();
                if text.is_empty() {
                    user.hand.push(card);
                    for p in played {
                        user.hand.push(p);
                    }
                    return Err(AppError::BadRequest(
                        "Blank Comedy Writer card requires custom text".to_string(),
                    ));
                }
                card.text = text;
            }
            played.push(card);
        }

        submissions.insert(actor_id.to_string(), played);
        self.check_auto_advance_playing();
        Ok(())
    }

    fn take_back_play(&mut self, actor_id: &str) -> Result<(), AppError> {
        let game = self
            .game
            .as_mut()
            .ok_or_else(|| AppError::Conflict("No active game".to_string()))?;
        let RoundStage::Playing {
            ref mut submissions, ..
        } = game.round.stage
        else {
            return Err(AppError::Conflict("Cannot take back cards after Playing stage".to_string()));
        };

        let cards = submissions
            .remove(actor_id)
            .ok_or_else(|| AppError::BadRequest("No submission to take back".to_string()))?;
        if let Some(user) = self.users.iter_mut().find(|u| u.id == actor_id) {
            for mut c in cards {
                if c.is_blank {
                    c.text = "________ (Blank Card)".to_string();
                }
                user.hand.push(c);
            }
        }
        Ok(())
    }

    fn reboot_hand(&mut self, actor_id: &str) -> Result<(), AppError> {
        let cost = self
            .rules
            .house_rules
            .reboot_cost
            .ok_or_else(|| AppError::Forbidden("Reboot the Universe is not enabled".to_string()))?;

        let game = self
            .game
            .as_mut()
            .ok_or_else(|| AppError::Conflict("No active game".to_string()))?;

        let RoundStage::Playing { ref submissions, .. } = game.round.stage else {
            return Err(AppError::Conflict("Can only reboot during Playing stage".to_string()));
        };
        if submissions.contains_key(actor_id) {
            return Err(AppError::Conflict("Take back your play before rebooting".to_string()));
        }

        let user = self
            .users
            .iter_mut()
            .find(|u| u.id == actor_id && u.role == UserRole::Player)
            .ok_or_else(|| AppError::NotFound("Player not found".to_string()))?;

        if user.score < cost {
            return Err(AppError::BadRequest(format!(
                "Need at least {cost} point(s) to reboot your hand"
            )));
        }

        user.score -= cost;
        game.white_discard.append(&mut user.hand);
        draw_white_cards(game, &mut user.hand, self.rules.hand_size as usize, false);
        game.announcement = Some(format!("{} rebooted the universe (-{} pts)!", user.name, cost));
        Ok(())
    }

    fn never_have_i_ever(&mut self, actor_id: &str, card_id: u64) -> Result<(), AppError> {
        if !self.rules.house_rules.never_have_i_ever {
            return Err(AppError::Forbidden("Never Have I Ever is not enabled".to_string()));
        }
        let game = self
            .game
            .as_mut()
            .ok_or_else(|| AppError::Conflict("No active game".to_string()))?;
        if !matches!(game.round.stage, RoundStage::Playing { .. }) {
            return Err(AppError::Conflict("Can only discard during Playing stage".to_string()));
        }

        let user = self
            .users
            .iter_mut()
            .find(|u| u.id == actor_id && u.role == UserRole::Player)
            .ok_or_else(|| AppError::NotFound("Player not found".to_string()))?;

        let pos = user
            .hand
            .iter()
            .position(|c| c.id == card_id)
            .ok_or_else(|| AppError::BadRequest("Card not in hand".to_string()))?;
        let discarded = user.hand.remove(pos);
        let discarded_text = discarded.text.clone();
        let user_name = user.name.clone();
        game.white_discard.push(discarded);
        draw_white_cards(game, &mut user.hand, 1, false);
        game.announcement = Some(format!(
            "{user_name} had no idea what \"{discarded_text}\" means and swapped it."
        ));
        Ok(())
    }

    fn check_auto_advance_playing(&mut self) {
        let Some(ref mut game) = self.game else {
            return;
        };
        let RoundStage::Playing {
            ref call,
            ref submissions,
        } = game.round.stage
        else {
            return;
        };

        let expected: Vec<String> = self
            .users
            .iter()
            .filter(|u| {
                u.role == UserRole::Player
                    && !u.away
                    && u.id != game.round.czar_id
            })
            .map(|u| u.id.clone())
            .collect();

        if expected.is_empty() {
            return;
        }

        let all_submitted = expected.iter().all(|id| submissions.contains_key(id));
        if !all_submitted {
            return;
        }

        let call_clone = call.clone();
        let mut entries: Vec<PlayEntry> = submissions
            .iter()
            .enumerate()
            .map(|(i, (player_id, cards))| PlayEntry {
                play_id: format!("p{}_{}", game.round.number, i + 1),
                player_id: player_id.clone(),
                cards: cards.clone(),
                likes: HashSet::new(),
            })
            .collect();
        entries.shuffle(&mut OsRng);

        game.round.stage_started_at = Instant::now();
        game.round.timed_out = false;
        if self.rules.dramatic_reveal {
            game.round.stage = RoundStage::Revealing {
                call: call_clone,
                plays: entries,
                revealed_count: 0,
            };
        } else {
            game.round.stage = RoundStage::Judging {
                call: call_clone,
                plays: entries,
            };
        }
    }

    fn reveal_next(&mut self, actor_id: &str) -> Result<(), AppError> {
        let game = self
            .game
            .as_mut()
            .ok_or_else(|| AppError::Conflict("No active game".to_string()))?;
        if game.round.czar_id != actor_id {
            return Err(AppError::Forbidden("Only the Card Czar can reveal plays".to_string()));
        }

        let RoundStage::Revealing {
            ref call,
            ref mut plays,
            ref mut revealed_count,
        } = game.round.stage
        else {
            return Err(AppError::Conflict("Round is not in Revealing stage".to_string()));
        };

        *revealed_count += 1;
        if *revealed_count >= plays.len() {
            let call_clone = call.clone();
            let plays_moved = std::mem::take(plays);
            game.round.stage = RoundStage::Judging {
                call: call_clone,
                plays: plays_moved,
            };
            game.round.stage_started_at = Instant::now();
            game.round.timed_out = false;
        }
        Ok(())
    }

    fn skip_reveal(&mut self, actor_id: &str) -> Result<(), AppError> {
        let game = self
            .game
            .as_mut()
            .ok_or_else(|| AppError::Conflict("No active game".to_string()))?;
        if game.round.czar_id != actor_id {
            return Err(AppError::Forbidden("Only the Card Czar can skip reveal".to_string()));
        }

        let RoundStage::Revealing {
            ref call,
            ref mut plays,
            ..
        } = game.round.stage
        else {
            return Err(AppError::Conflict("Round is not in Revealing stage".to_string()));
        };

        let call_clone = call.clone();
        let plays_moved = std::mem::take(plays);
        game.round.stage = RoundStage::Judging {
            call: call_clone,
            plays: plays_moved,
        };
        game.round.stage_started_at = Instant::now();
        game.round.timed_out = false;
        Ok(())
    }

    fn judge_winner(&mut self, actor_id: &str, play_id: &str) -> Result<(), AppError> {
        let game = self
            .game
            .as_mut()
            .ok_or_else(|| AppError::Conflict("No active game".to_string()))?;
        if game.round.czar_id != actor_id {
            return Err(AppError::Forbidden("Only the Card Czar can pick the winner".to_string()));
        }

        let RoundStage::Judging {
            ref call,
            ref mut plays,
        } = game.round.stage
        else {
            return Err(AppError::Conflict("Round is not in Judging stage".to_string()));
        };

        let winning_entry = plays
            .iter()
            .find(|p| p.play_id == play_id)
            .ok_or_else(|| AppError::BadRequest("Play not found".to_string()))?
            .clone();

        let winner_id = winning_entry.player_id.clone();
        let winner_play_id = winning_entry.play_id.clone();

        if let Some(winner) = self.users.iter_mut().find(|u| u.id == winner_id) {
            winner.score = winner.score.saturating_add(1);
            if let Some(limit) = self.rules.score_limit {
                if winner.score >= limit {
                    game.winner_id = Some(winner.id.clone());
                }
            }
        }

        let call_clone = call.clone();
        let plays_moved = std::mem::take(plays);
        for p in &plays_moved {
            for c in &p.cards {
                game.white_discard.push(c.clone());
            }
        }
        game.black_discard.push(call_clone.clone());

        game.history.push(CompletedRoundSummary {
            number: game.round.number,
            czar_id: game.round.czar_id.clone(),
            call: call_clone.clone(),
            winner_id: winner_id.clone(),
            winning_cards: winning_entry.cards,
        });

        game.round.stage = RoundStage::Complete {
            call: call_clone,
            plays: plays_moved,
            winner_id,
            winner_play_id,
        };
        game.round.stage_started_at = Instant::now();
        game.round.timed_out = false;
        Ok(())
    }

    fn toggle_like(&mut self, actor_id: &str, play_id: &str) -> Result<(), AppError> {
        let game = self
            .game
            .as_mut()
            .ok_or_else(|| AppError::Conflict("No active game".to_string()))?;

        let plays = match game.round.stage {
            RoundStage::Revealing { ref mut plays, .. }
            | RoundStage::Judging { ref mut plays, .. }
            | RoundStage::Complete { ref mut plays, .. } => plays,
            _ => return Err(AppError::Conflict("Likes are not available in this stage".to_string())),
        };

        let entry = plays
            .iter_mut()
            .find(|p| p.play_id == play_id)
            .ok_or_else(|| AppError::BadRequest("Play not found".to_string()))?;

        if entry.likes.contains(actor_id) {
            entry.likes.remove(actor_id);
        } else {
            entry.likes.insert(actor_id.to_string());
        }
        Ok(())
    }

    fn force_advance_timer(&mut self, actor_id: &str) -> Result<(), AppError> {
        let is_host = self.owner_id == actor_id;
        let is_timed_out = self.game.as_ref().is_some_and(|g| g.round.timed_out);
        if !is_host && !is_timed_out {
            return Err(AppError::Forbidden(
                "Only the host or any player after timeout can advance".to_string(),
            ));
        }
        self.execute_timeout_advance();
        Ok(())
    }

    pub fn tick(&mut self) -> bool {
        let Some(ref mut game) = self.game else {
            return false;
        };

        let limit = match game.round.stage {
            RoundStage::Starting { .. } => self.rules.starting_seconds,
            RoundStage::Playing { .. } => self.rules.playing_seconds,
            RoundStage::Revealing { .. } => self.rules.revealing_seconds,
            RoundStage::Judging { .. } => self.rules.judging_seconds,
            RoundStage::Complete { .. } => None,
        };

        let Some(limit_secs) = limit else {
            return false;
        };

        if game.round.stage_started_at.elapsed().as_secs() < limit_secs as u64 {
            return false;
        }

        match self.rules.time_limit_mode {
            TimeLimitMode::Soft => {
                if !game.round.timed_out {
                    game.round.timed_out = true;
                    return true;
                }
                false
            }
            TimeLimitMode::Hard => {
                self.execute_timeout_advance();
                true
            }
        }
    }

    fn execute_timeout_advance(&mut self) {
        let Some(ref game) = self.game else {
            return;
        };

        let stage_kind = match game.round.stage {
            RoundStage::Starting { .. } => 0,
            RoundStage::Playing { .. } => 1,
            RoundStage::Revealing { .. } => 2,
            RoundStage::Judging { .. } => 3,
            RoundStage::Complete { .. } => 4,
        };

        let czar_id = game.round.czar_id.clone();

        match stage_kind {
            0 => {
                let _ = self.pick_call(&czar_id, 0);
            }
            1 => {
                let submitted: HashSet<String> = match self.game.as_ref().unwrap().round.stage {
                    RoundStage::Playing { ref submissions, .. } => {
                        submissions.keys().cloned().collect()
                    }
                    _ => return,
                };
                for u in &mut self.users {
                    if u.role == UserRole::Player
                        && !u.is_ai
                        && u.id != czar_id
                        && !submitted.contains(&u.id)
                    {
                        u.away = true;
                    }
                }
                self.check_auto_advance_playing();
            }
            2 => {
                let _ = self.skip_reveal(&czar_id);
            }
            3 => {
                let first_play_id = match self.game.as_ref().unwrap().round.stage {
                    RoundStage::Judging { ref plays, .. } => {
                        plays.first().map(|p| p.play_id.clone())
                    }
                    _ => None,
                };
                if let Some(pid) = first_play_id {
                    let _ = self.judge_winner(&czar_id, &pid);
                }
            }
            _ => {}
        }
    }
}

fn draw_white_cards(game: &mut GameState, dest: &mut Vec<WhiteCard>, count: usize, skip_blanks: bool) {
    for _ in 0..count {
        if game.white_draw.is_empty() && !game.white_discard.is_empty() {
            game.white_discard.shuffle(&mut OsRng);
            game.white_draw.append(&mut game.white_discard);
        }
        if let Some(pos) = if skip_blanks {
            game.white_draw
                .iter()
                .position(|c| !c.is_blank)
                .or(if game.white_draw.is_empty() { None } else { Some(0) })
        } else if game.white_draw.is_empty() {
            None
        } else {
            Some(0)
        } {
            dest.push(game.white_draw.remove(pos));
        }
    }
}

fn draw_black_cards(game: &mut GameState, count: usize) -> Vec<BlackCardWithSource> {
    let mut out = Vec::with_capacity(count);
    for _ in 0..count {
        if game.black_draw.is_empty() && !game.black_discard.is_empty() {
            game.black_discard.shuffle(&mut OsRng);
            game.black_draw.append(&mut game.black_discard);
        }
        if let Some(card) = game.black_draw.pop() {
            out.push(card);
        }
    }
    out
}
