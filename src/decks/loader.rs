use super::{BlackCard, DeckCatalog, Pack, PackMeta};
use serde::Deserialize;
use std::collections::HashMap;
use std::fs;
use std::path::Path;
use tracing::{info, warn};

#[derive(Deserialize)]
struct CompactBlack {
    text: String,
    #[serde(default = "default_pick")]
    pick: u8,
}

fn default_pick() -> u8 {
    1
}

#[derive(Deserialize)]
struct CompactPack {
    name: String,
    #[serde(default)]
    official: bool,
    #[serde(default, rename = "sheetName")]
    sheet_name: Option<String>,
    #[serde(default)]
    language: Option<String>,
    #[serde(default)]
    code: Option<String>,
    #[serde(default)]
    white: Vec<usize>,
    #[serde(default)]
    black: Vec<usize>,
}

#[derive(Deserialize)]
struct CompactFile {
    white: Vec<String>,
    black: Vec<CompactBlack>,
    packs: Vec<CompactPack>,
}

#[derive(Deserialize)]
struct FullWhite {
    text: String,
}

#[derive(Deserialize)]
struct FullBlack {
    text: String,
    #[serde(default = "default_pick")]
    pick: u8,
}

#[derive(Deserialize)]
struct FullPack {
    name: String,
    #[serde(default)]
    official: bool,
    #[serde(default)]
    white: Vec<FullWhite>,
    #[serde(default)]
    black: Vec<FullBlack>,
}

fn slugify(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut prev_dash = false;
    for ch in input.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            prev_dash = false;
        } else if !prev_dash && !out.is_empty() {
            out.push('-');
            prev_dash = true;
        }
    }
    while out.ends_with('-') {
        out.pop();
    }
    if out.is_empty() {
        "pack".to_string()
    } else {
        out
    }
}

pub fn load_catalog_from_dir(dir: &Path) -> DeckCatalog {
    let mut catalog = DeckCatalog::default();
    let mut white_map: HashMap<String, usize> = HashMap::new();
    let mut black_map: HashMap<(String, u8), usize> = HashMap::new();
    let mut used_ids: HashMap<String, usize> = HashMap::new();

    if !dir.exists() {
        warn!(path = %dir.display(), "Deck directory does not exist; starting with empty catalog");
        return catalog;
    }

    let mut entries: Vec<_> = match fs::read_dir(dir) {
        Ok(rd) => rd.filter_map(Result::ok).map(|e| e.path()).collect(),
        Err(e) => {
            warn!(path = %dir.display(), error = %e, "Failed to read deck directory");
            return catalog;
        }
    };
    entries.sort();

    for path in entries {
        if path.extension().and_then(|s| s.to_str()) != Some("json") {
            continue;
        }
        let Ok(bytes) = fs::read(&path) else {
            warn!(path = %path.display(), "Failed to read deck file");
            continue;
        };

        if let Ok(compact) = serde_json::from_slice::<CompactFile>(&bytes) {
            ingest_compact(
                compact,
                &mut catalog,
                &mut white_map,
                &mut black_map,
                &mut used_ids,
            );
            info!(file = %path.display(), packs = catalog.packs.len(), "Loaded compact deck file");
        } else if let Ok(full_packs) = serde_json::from_slice::<Vec<FullPack>>(&bytes) {
            ingest_full(
                full_packs,
                &mut catalog,
                &mut white_map,
                &mut black_map,
                &mut used_ids,
            );
            info!(file = %path.display(), packs = catalog.packs.len(), "Loaded full deck file");
        } else {
            warn!(file = %path.display(), "Unrecognized JSON deck format, skipping");
        }
    }

    catalog
}

fn next_unique_id(base: &str, used_ids: &mut HashMap<String, usize>) -> String {
    let count = used_ids.entry(base.to_string()).or_insert(0);
    *count += 1;
    if *count == 1 {
        base.to_string()
    } else {
        format!("{base}-{}", *count)
    }
}

fn intern_white(
    text: String,
    catalog: &mut DeckCatalog,
    white_map: &mut HashMap<String, usize>,
) -> usize {
    if let Some(&idx) = white_map.get(&text) {
        idx
    } else {
        let idx = catalog.white.len();
        white_map.insert(text.clone(), idx);
        catalog.white.push(text);
        idx
    }
}

fn intern_black(
    text: String,
    pick: u8,
    catalog: &mut DeckCatalog,
    black_map: &mut HashMap<(String, u8), usize>,
) -> usize {
    let pick = pick.clamp(1, 4);
    let key = (text.clone(), pick);
    if let Some(&idx) = black_map.get(&key) {
        idx
    } else {
        let idx = catalog.black.len();
        black_map.insert(key, idx);
        catalog.black.push(BlackCard { text, pick });
        idx
    }
}

fn ingest_compact(
    compact: CompactFile,
    catalog: &mut DeckCatalog,
    white_map: &mut HashMap<String, usize>,
    black_map: &mut HashMap<(String, u8), usize>,
    used_ids: &mut HashMap<String, usize>,
) {
    for p in compact.packs {
        let mut white_indices = Vec::with_capacity(p.white.len());
        for w_idx in p.white {
            if let Some(text) = compact.white.get(w_idx) {
                if !text.trim().is_empty() {
                    white_indices.push(intern_white(text.clone(), catalog, white_map));
                }
            }
        }

        let mut black_indices = Vec::with_capacity(p.black.len());
        for b_idx in p.black {
            if let Some(b) = compact.black.get(b_idx) {
                if !b.text.trim().is_empty() {
                    black_indices.push(intern_black(b.text.clone(), b.pick, catalog, black_map));
                }
            }
        }

        if white_indices.is_empty() && black_indices.is_empty() {
            continue;
        }

        let base_id = p
            .code
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .map(slugify)
            .unwrap_or_else(|| slugify(&p.name));
        let id = next_unique_id(&base_id, used_ids);

        let category = p
            .sheet_name
            .unwrap_or_else(|| {
                if p.official {
                    "Official".to_string()
                } else {
                    "Community".to_string()
                }
            });

        let meta = PackMeta {
            id,
            name: p.name,
            official: p.official,
            category,
            language: p.language.unwrap_or_else(|| "en".to_string()),
            white_count: white_indices.len(),
            black_count: black_indices.len(),
        };

        catalog.packs.push(Pack {
            meta,
            white_indices,
            black_indices,
        });
    }
}

fn ingest_full(
    packs: Vec<FullPack>,
    catalog: &mut DeckCatalog,
    white_map: &mut HashMap<String, usize>,
    black_map: &mut HashMap<(String, u8), usize>,
    used_ids: &mut HashMap<String, usize>,
) {
    for p in packs {
        let mut white_indices = Vec::with_capacity(p.white.len());
        for w in p.white {
            if !w.text.trim().is_empty() {
                white_indices.push(intern_white(w.text, catalog, white_map));
            }
        }

        let mut black_indices = Vec::with_capacity(p.black.len());
        for b in p.black {
            if !b.text.trim().is_empty() {
                black_indices.push(intern_black(b.text, b.pick, catalog, black_map));
            }
        }

        if white_indices.is_empty() && black_indices.is_empty() {
            continue;
        }

        let id = next_unique_id(&slugify(&p.name), used_ids);
        let meta = PackMeta {
            id,
            name: p.name,
            official: p.official,
            category: if p.official {
                "Official".to_string()
            } else {
                "Custom".to_string()
            },
            language: "en".to_string(),
            white_count: white_indices.len(),
            black_count: black_indices.len(),
        };

        catalog.packs.push(Pack {
            meta,
            white_indices,
            black_indices,
        });
    }
}
