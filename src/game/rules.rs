use serde::{Deserialize, Serialize};

pub const AI_NAMES: &[&str] = &[
    "Rando Cardrissian",
    "HAL 9000",
    "GLaDOS",
    "Wheatley",
    "SHODAN",
    "Deep Thought",
    "Cortana",
    "J.A.R.V.I.S.",
    "Skynet",
    "Mr. House",
];

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum TimeLimitMode {
    #[default]
    Soft,
    Hard,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ComedyWriterRule {
    pub count: u16,
    pub exclusive: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CzarChoicesRule {
    pub choices: u8,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct HouseRules {
    #[serde(default)]
    pub rando_count: u8,
    #[serde(default)]
    pub comedy_writer: Option<ComedyWriterRule>,
    #[serde(default)]
    pub czar_choices: Option<CzarChoicesRule>,
    #[serde(default)]
    pub packing_heat: bool,
    #[serde(default)]
    pub reboot_cost: Option<u16>,
    #[serde(default)]
    pub never_have_i_ever: bool,
    #[serde(default)]
    pub winners_pick: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Rules {
    pub hand_size: u8,
    pub score_limit: Option<u16>,
    pub max_players: usize,
    pub time_limit_mode: TimeLimitMode,
    pub starting_seconds: Option<u16>,
    pub playing_seconds: Option<u16>,
    pub revealing_seconds: Option<u16>,
    pub judging_seconds: Option<u16>,
    pub dramatic_reveal: bool,
    pub house_rules: HouseRules,
}

impl Default for Rules {
    fn default() -> Self {
        Self {
            hand_size: 10,
            score_limit: Some(7),
            max_players: 12,
            time_limit_mode: TimeLimitMode::Soft,
            starting_seconds: Some(45),
            playing_seconds: None,
            revealing_seconds: None,
            judging_seconds: None,
            dramatic_reveal: true,
            house_rules: HouseRules::default(),
        }
    }
}

impl Rules {
    pub fn sanitize(&mut self, server_max_players: usize) {
        self.hand_size = self.hand_size.clamp(3, 20);
        self.score_limit = self.score_limit.map(|s| s.clamp(1, 100));
        self.max_players = self.max_players.clamp(3, server_max_players.max(3));

        let clamp_timer = |t: Option<u16>| t.map(|s| s.clamp(10, 600));
        self.starting_seconds = clamp_timer(self.starting_seconds);
        self.playing_seconds = clamp_timer(self.playing_seconds);
        self.revealing_seconds = clamp_timer(self.revealing_seconds);
        self.judging_seconds = clamp_timer(self.judging_seconds);

        self.house_rules.rando_count = self.house_rules.rando_count.min(10);
        if let Some(ref mut cw) = self.house_rules.comedy_writer {
            cw.count = cw.count.clamp(1, 500);
        }
        if let Some(ref mut cc) = self.house_rules.czar_choices {
            cc.choices = cc.choices.clamp(2, 5);
        }
        if let Some(ref mut rc) = self.house_rules.reboot_cost {
            *rc = (*rc).clamp(1, 20);
        }
    }
}
