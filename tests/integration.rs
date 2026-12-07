use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use rust_massivedecks::config::AppConfig;
use rust_massivedecks::decks::loader::load_catalog_from_dir;
use rust_massivedecks::decks::{parse_black_card_text, CustomDeck, DeckCatalog};
use rust_massivedecks::game::round::{PublicRoundStage, SubmittedCard};
use rust_massivedecks::game::rules::{ComedyWriterRule, CzarChoicesRule, HouseRules, Rules};
use rust_massivedecks::game::engine::UserRole;
use rust_massivedecks::game::{ClientAction, Lobby};
use rust_massivedecks::server::{build_router, AppState};
use std::path::Path;
use tower::ServiceExt;

#[test]
fn loads_cah_compact_catalog() {
    let catalog = load_catalog_from_dir(Path::new("data/decks"));
    assert!(catalog.packs.len() >= 400, "expected 400+ packs");
    assert!(catalog.white.len() > 40_000, "expected 40k+ white cards");
    assert!(catalog.black.len() > 10_000, "expected 10k+ black cards");

    let official = catalog.search_packs(Some("main deck"), Some(true));
    assert!(!official.is_empty());
}

#[test]
fn custom_deck_parsing_and_bulk_import() {
    let card = parse_black_card_text("Why is ____ so ____?").unwrap();
    assert_eq!(card.text, "Why is _ so _?");
    assert_eq!(card.pick, 2);

    let mut deck = CustomDeck::default();
    let (w, b) = deck
        .import_bulk("White one\nWhite two\n----------\nBlack _ one", 50)
        .unwrap();
    assert_eq!(w, 2);
    assert_eq!(b, 1);
    assert_eq!(deck.white.len(), 2);
    assert_eq!(deck.black.len(), 1);
}

#[test]
fn full_round_with_rando_comedy_writer_and_censoring() {
    let catalog = load_catalog_from_dir(Path::new("data/decks"));
    let (mut lobby, host_id, _host_tok) = Lobby::new(
        "ABCDEF".to_string(),
        "Test Party".to_string(),
        "Alice".to_string(),
        true,
        Some("secret123".to_string()),
        &catalog,
    );

    // Wrong password rejected
    assert!(lobby
        .join_user("Bob", Some("wrong"), UserRole::Player, 20)
        .is_err());

    // Correct password accepted
    let (bob_id, _bob_tok) = lobby
        .join_user("Bob", Some("secret123"), UserRole::Player, 20)
        .unwrap();

    // Configure Rando + Comedy Writer + Czar Choices + Dramatic Reveal + Winners Pick
    let rules = Rules {
        score_limit: Some(1),
        dramatic_reveal: true,
        house_rules: HouseRules {
            rando_count: 1,
            comedy_writer: Some(ComedyWriterRule {
                count: 30,
                exclusive: true,
            }),
            czar_choices: Some(CzarChoicesRule { choices: 2 }),
            packing_heat: true,
            reboot_cost: Some(1),
            never_have_i_ever: true,
            winners_pick: true,
        },
        ..Default::default()
    };

    lobby
        .handle_action(
            &host_id,
            ClientAction::Configure {
                name: "Test Party".to_string(),
                is_public: true,
                password: None,
                selected_packs: lobby.selected_packs.clone(),
                rules,
            },
            &catalog,
            20,
            200,
        )
        .unwrap();

    assert_eq!(lobby.users.iter().filter(|u| u.is_ai).count(), 1);

    lobby
        .handle_action(&host_id, ClientAction::StartGame, &catalog, 20, 200)
        .unwrap();

    // Round 1 starts in Starting stage (Czar Choices)
    let czar_id = lobby.game.as_ref().unwrap().round.czar_id.clone();
    let non_czar_id = if czar_id == host_id {
        bob_id.clone()
    } else {
        host_id.clone()
    };

    // Censoring check: non-czar must not see choices
    let non_czar_view = lobby.public_state_for(&non_czar_id);
    match non_czar_view.game.as_ref().unwrap().round.stage_info {
        PublicRoundStage::Starting { ref choices, .. } => assert!(choices.is_none()),
        _ => panic!("expected Starting stage"),
    }

    // Czar picks choice 0
    lobby
        .handle_action(&czar_id, ClientAction::PickCall { index: 0 }, &catalog, 20, 200)
        .unwrap();

    // Non-czar submits blank cards for pick count
    let (pick_count, hand_ids): (usize, Vec<u64>) = {
        let g = lobby.game.as_ref().unwrap();
        let pick = match &g.round.stage {
            rust_massivedecks::game::round::RoundStage::Playing { call, .. } => call.pick as usize,
            _ => panic!("expected Playing stage"),
        };
        let u = lobby.users.iter().find(|u| u.id == non_czar_id).unwrap();
        (pick, u.hand.iter().take(pick).map(|c| c.id).collect())
    };

    let submitted: Vec<SubmittedCard> = hand_ids
        .into_iter()
        .map(|card_id| SubmittedCard {
            card_id,
            custom_text: Some("Hilarious custom answer".to_string()),
        })
        .collect();
    assert_eq!(submitted.len(), pick_count);

    lobby
        .handle_action(
            &non_czar_id,
            ClientAction::SubmitPlay { cards: submitted },
            &catalog,
            20,
            200,
        )
        .unwrap();

    // All plays submitted (human + Rando) -> auto-advanced to Revealing!
    let view = lobby.public_state_for(&non_czar_id);
    assert!(matches!(
        view.game.as_ref().unwrap().round.stage_info,
        PublicRoundStage::Revealing { .. }
    ));

    // Czar skips reveal -> Judging
    lobby
        .handle_action(&czar_id, ClientAction::SkipReveal, &catalog, 20, 200)
        .unwrap();

    // Censoring check: in Judging, player_id must be None!
    let judging_view = lobby.public_state_for(&czar_id);
    let first_play_id = match &judging_view.game.as_ref().unwrap().round.stage_info {
        PublicRoundStage::Judging { plays, .. } => {
            assert_eq!(plays.len(), 2);
            assert!(plays.iter().all(|p| p.player_id.is_none()));
            plays[0].play_id.clone()
        }
        _ => panic!("expected Judging stage"),
    };

    // Like & judge winner
    lobby
        .handle_action(
            &non_czar_id,
            ClientAction::ToggleLike {
                play_id: first_play_id.clone(),
            },
            &catalog,
            20,
            200,
        )
        .unwrap();

    lobby
        .handle_action(
            &czar_id,
            ClientAction::JudgeWinner {
                play_id: first_play_id,
            },
            &catalog,
            20,
            200,
        )
        .unwrap();

    let final_view = lobby.public_state_for(&host_id);
    assert!(final_view.game.as_ref().unwrap().winner_id.is_some());
}

#[tokio::test]
async fn http_api_and_security_headers_work() {
    let cfg = AppConfig {
        rate_limit_burst: 100,
        ..Default::default()
    };
    let state = AppState::new(cfg, DeckCatalog::default());
    let app = build_router(state);

    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/health")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(res.status(), StatusCode::OK);
    assert!(res.headers().contains_key("content-security-policy"));
    assert_eq!(res.headers().get("x-frame-options").unwrap(), "DENY");
    assert_eq!(
        res.headers().get("x-content-type-options").unwrap(),
        "nosniff"
    );

    // Cross-origin POST should be rejected with 403
    let csrf_res = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/lobbies")
                .header("host", "localhost:8080")
                .header("origin", "https://evil.example.com")
                .header("content-type", "application/json")
                .body(Body::from(
                    r#"{"lobby_name":"Test","player_name":"Attacker"}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(csrf_res.status(), StatusCode::FORBIDDEN);
    let _ = csrf_res.into_body().collect().await;
}

#[test]
fn leave_transfers_host_and_disconnect_tracks_offline() {
    let catalog = DeckCatalog::default();
    let (mut lobby, host_id, _host_tok) = Lobby::new(
        "XYZ123".to_string(),
        "Cleanup Test".to_string(),
        "Alice".to_string(),
        true,
        None,
        &catalog,
    );
    let (bob_id, _bob_tok) = lobby.join_user("Bob", None, UserRole::Player, 20).unwrap();

    // Host disconnects -> all_humans_offline_since remains None because Bob is connected
    lobby.mark_user_disconnected(&host_id);
    assert!(lobby.all_humans_offline_since.is_none());

    // Host leaves -> Bob becomes host
    lobby
        .handle_action(&host_id, ClientAction::Leave, &catalog, 20, 200)
        .unwrap();
    assert_eq!(lobby.owner_id, bob_id);
    assert_eq!(lobby.human_count(), 1);

    // Bob disconnects -> all_humans_offline_since is now set
    lobby.mark_user_disconnected(&bob_id);
    assert!(lobby.all_humans_offline_since.is_some());

    // Bob leaves -> 0 humans left
    lobby
        .handle_action(&bob_id, ClientAction::Leave, &catalog, 20, 200)
        .unwrap();
    assert_eq!(lobby.human_count(), 0);
}
