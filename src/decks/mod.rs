pub mod loader;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BlackCard {
    pub text: String,
    pub pick: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PackMeta {
    pub id: String,
    pub name: String,
    pub official: bool,
    pub category: String,
    pub language: String,
    pub white_count: usize,
    pub black_count: usize,
}

#[derive(Debug, Clone)]
pub struct Pack {
    pub meta: PackMeta,
    pub white_indices: Vec<usize>,
    pub black_indices: Vec<usize>,
}

#[derive(Debug, Default)]
pub struct DeckCatalog {
    pub white: Vec<String>,
    pub black: Vec<BlackCard>,
    pub packs: Vec<Pack>,
}

impl DeckCatalog {
    pub fn pack_by_id(&self, id: &str) -> Option<&Pack> {
        self.packs.iter().find(|p| p.meta.id == id)
    }

    pub fn search_packs(
        &self,
        query: Option<&str>,
        official_filter: Option<bool>,
    ) -> Vec<&PackMeta> {
        let q = query.map(|s| s.trim().to_lowercase()).unwrap_or_default();
        self.packs
            .iter()
            .filter(|p| {
                if let Some(off) = official_filter {
                    if p.meta.official != off {
                        return false;
                    }
                }
                if q.is_empty() {
                    return true;
                }
                p.meta.name.to_lowercase().contains(&q)
                    || p.meta.category.to_lowercase().contains(&q)
                    || p.meta.id.to_lowercase().contains(&q)
            })
            .map(|p| &p.meta)
            .collect()
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CustomDeck {
    pub white: Vec<String>,
    pub black: Vec<BlackCard>,
}

/// Normalize consecutive underscores (e.g. "____") to a single "_" and count blanks (1..=4).
pub fn parse_black_card_text(raw: &str) -> Result<BlackCard, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("Black card text cannot be empty".to_string());
    }
    if trimmed.chars().count() > 300 {
        return Err("Black card text exceeds 300 characters".to_string());
    }

    let mut normalized = String::with_capacity(trimmed.len());
    let mut prev_underscore = false;
    let mut blanks = 0u8;

    for ch in trimmed.chars() {
        if ch == '_' {
            if !prev_underscore {
                normalized.push('_');
                blanks = blanks.saturating_add(1);
                prev_underscore = true;
            }
        } else {
            prev_underscore = false;
            normalized.push(ch);
        }
    }

    if blanks > 4 {
        return Err("Black cards can have at most 4 blanks (_)".to_string());
    }

    let pick = if blanks == 0 { 1 } else { blanks };
    Ok(BlackCard {
        text: normalized,
        pick,
    })
}

pub fn validate_white_card_text(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("White card text cannot be empty".to_string());
    }
    if trimmed.chars().count() > 240 {
        return Err("White card text exceeds 240 characters".to_string());
    }
    Ok(trimmed.to_string())
}

impl CustomDeck {
    pub fn total_cards(&self) -> usize {
        self.white.len() + self.black.len()
    }

    pub fn add_white(&mut self, text: &str, max_cards: usize) -> Result<String, String> {
        if self.total_cards() >= max_cards {
            return Err(format!("Custom card limit ({max_cards}) reached"));
        }
        let clean = validate_white_card_text(text)?;
        if self.white.iter().any(|w| w.eq_ignore_ascii_case(&clean)) {
            return Err("Duplicate white card".to_string());
        }
        self.white.push(clean.clone());
        Ok(clean)
    }

    pub fn add_black(&mut self, text: &str, max_cards: usize) -> Result<BlackCard, String> {
        if self.total_cards() >= max_cards {
            return Err(format!("Custom card limit ({max_cards}) reached"));
        }
        let card = parse_black_card_text(text)?;
        if self
            .black
            .iter()
            .any(|b| b.text.eq_ignore_ascii_case(&card.text))
        {
            return Err("Duplicate black card".to_string());
        }
        self.black.push(card.clone());
        Ok(card)
    }

    /// Import from plaintext ("white...\n----------\nblack...") or JSON ({white: [], black: []}).
    pub fn import_bulk(&mut self, input: &str, max_cards: usize) -> Result<(usize, usize), String> {
        let trimmed = input.trim();
        if trimmed.is_empty() {
            return Err("Import text is empty".to_string());
        }
        if trimmed.len() > 200_000 {
            return Err("Import payload is too large".to_string());
        }

        let mut added_white = 0usize;
        let mut added_black = 0usize;

        if trimmed.starts_with('{') {
            #[derive(Deserialize)]
            #[serde(untagged)]
            enum BlackInput {
                Str(String),
                Obj {
                    text: String,
                    #[serde(default)]
                    _pick: Option<u8>,
                },
            }
            #[derive(Deserialize)]
            struct JsonImport {
                #[serde(default)]
                white: Vec<String>,
                #[serde(default)]
                black: Vec<BlackInput>,
            }

            let parsed: JsonImport = serde_json::from_str(trimmed)
                .map_err(|e| format!("Invalid JSON custom deck: {e}"))?;

            for w in parsed.white {
                if self.total_cards() >= max_cards {
                    break;
                }
                if self.add_white(&w, max_cards).is_ok() {
                    added_white += 1;
                }
            }
            for b in parsed.black {
                if self.total_cards() >= max_cards {
                    break;
                }
                let text = match b {
                    BlackInput::Str(s) => s,
                    BlackInput::Obj { text, _pick: _ } => text,
                };
                if self.add_black(&text, max_cards).is_ok() {
                    added_black += 1;
                }
            }
        } else {
            let mut in_black = false;
            for line in trimmed.lines() {
                let l = line.trim();
                if l.is_empty() {
                    continue;
                }
                if l.chars().all(|c| c == '-') && l.len() >= 3 {
                    in_black = true;
                    continue;
                }
                if self.total_cards() >= max_cards {
                    break;
                }
                if in_black {
                    if self.add_black(l, max_cards).is_ok() {
                        added_black += 1;
                    }
                } else if self.add_white(l, max_cards).is_ok() {
                    added_white += 1;
                }
            }
        }

        Ok((added_white, added_black))
    }

    #[allow(dead_code)]
    pub fn export_plaintext(&self) -> String {
        let mut out = String::new();
        for w in &self.white {
            out.push_str(w);
            out.push('\n');
        }
        if !self.black.is_empty() {
            out.push_str("----------\n");
            for b in &self.black {
                out.push_str(&b.text);
                out.push('\n');
            }
        }
        out
    }
}
