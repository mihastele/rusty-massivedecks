import { el, clear, openModal, closeModal, renderBlackCard, renderWhiteCard } from "./ui.js";

let selectedCards = []; // Array of { card_id, custom_text }

export function resetSelection() {
  selectedCards = [];
}

export function renderGameView(container, state, sendAction) {
  clear(container);

  const game = state.game;
  const round = game.round;
  const isHost = state.my_id === state.owner_id;
  const isCzar = state.my_id === round.czar_id;
  const me = state.users.find((u) => u.id === state.my_id);
  const czarUser = state.users.find((u) => u.id === round.czar_id);
  const stage = round.stage_info;

  const userName = (uid) => state.users.find((u) => u.id === uid)?.name || "Unknown";

  // Prune selection if hand changed
  const handIds = new Set(game.my_hand.map((c) => c.id));
  selectedCards = selectedCards.filter((s) => handIds.has(s.card_id));

  const layout = el("div", { class: "game-layout" });
  container.appendChild(layout);

  // Game Over Banner
  if (game.winner_id) {
    const winName = userName(game.winner_id);
    layout.appendChild(
      el(
        "div",
        {
          class: "panel",
          style: "text-align:center;border-color:var(--accent-green);background:rgba(34,197,94,0.12);",
        },
        el("h2", { text: `${winName} wins the game!` }),
        el(
          "p",
          { style: "color:var(--text-muted);" },
          "Thanks for playing Massive Decks."
        ),
        isHost
          ? el("button", {
              class: "btn-primary",
              type: "button",
              text: "Back to Lobby Setup",
              onClick: () => sendAction({ action: "end_game" }),
            })
          : null
      )
    );
  }

  // Round status bar
  const statusPills = [
    el("span", { class: "badge", text: `Round ${round.number}` }),
    el("span", { class: "badge badge-czar", text: `Czar: ${czarUser ? czarUser.name : "?"}` }),
    round.seconds_remaining !== null && round.seconds_remaining !== undefined
      ? el("span", {
          class: "badge",
          text: round.timed_out ? "Time's Up!" : `${round.seconds_remaining}s`,
        })
      : null,
  ];

  const historyBtn = el("button", {
    class: "btn-sm",
    type: "button",
    text: `History (${game.history.length})`,
    onClick: () => showHistoryModal(game.history, userName),
  });

  const endBtn = isHost
    ? el("button", {
        class: "btn-sm btn-danger",
        type: "button",
        text: "End Game",
        onClick: () => sendAction({ action: "end_game" }),
      })
    : null;

  const advanceTimerBtn =
    round.timed_out
      ? el("button", {
          class: "btn-sm btn-primary",
          type: "button",
          text: "Advance Stage",
          onClick: () => sendAction({ action: "force_advance_timer" }),
        })
      : null;

  layout.appendChild(
    el(
      "div",
      { style: "display:flex;align-items:center;justify-content:space-between;flex-wrap:wrap;gap:0.5rem;" },
      el("div", { style: "display:flex;gap:0.4rem;flex-wrap:wrap;" }, statusPills),
      el("div", { style: "display:flex;gap:0.4rem;flex-wrap:wrap;" }, advanceTimerBtn, historyBtn, endBtn)
    )
  );

  if (game.announcement) {
    layout.appendChild(el("div", { class: "announcement", text: game.announcement }));
  }

  // Stage views
  if (stage.stage === "starting") {
    if (isCzar && stage.choices) {
      layout.appendChild(
        el(
          "div",
          { class: "panel" },
          el("h3", { text: "You are the Card Czar! Pick a Black Card:" }),
          el(
            "div",
            { class: "plays-grid" },
            stage.choices.map((c, idx) =>
              el(
                "button",
                {
                  class: "hand-card-btn",
                  type: "button",
                  onClick: () => sendAction({ action: "pick_call", index: idx }),
                },
                renderBlackCard(c)
              )
            )
          )
        )
      );
    } else {
      layout.appendChild(
        el(
          "div",
          { class: "panel", style: "text-align:center;" },
          el("h3", { text: `${userName(round.czar_id)} is choosing from ${stage.choice_count} Black Cards...` })
        )
      );
    }
    return;
  }

  // Black Card Stage (Playing / Revealing / Judging / Complete)
  const previewFills =
    stage.stage === "playing"
      ? selectedCards.map((s) => {
          const card = game.my_hand.find((c) => c.id === s.card_id);
          return s.custom_text || card?.text || "";
        })
      : [];

  layout.appendChild(
    el("div", { class: "black-stage" }, renderBlackCard(stage.call, previewFills))
  );

  if (stage.stage === "playing") {
    const waitingPlayers = state.users.filter(
      (u) =>
        u.role === "player" &&
        !u.away &&
        u.id !== round.czar_id &&
        !stage.submitted_player_ids.includes(u.id)
    );

    layout.appendChild(
      el(
        "div",
        { style: "text-align:center;color:var(--text-muted);font-size:0.9rem;" },
        waitingPlayers.length > 0
          ? `Waiting for: ${waitingPlayers.map((u) => u.name).join(", ")}`
          : "All players submitted!"
      )
    );

    if (isCzar) {
      layout.appendChild(
        el(
          "div",
          { class: "panel", style: "text-align:center;" },
          el("h3", { text: "You are the Card Czar this round." }),
          el("p", { style: "color:var(--text-muted);margin:0;", text: "Sit tight while everyone picks their funniest cards." })
        )
      );
      return;
    }

    if (me?.role === "spectator") {
      layout.appendChild(
        el("div", { class: "panel", style: "text-align:center;", text: "Spectating round..." })
      );
      return;
    }

    if (stage.my_submission) {
      layout.appendChild(
        el(
          "div",
          { class: "panel" },
          el("h3", { text: "Your Submitted Play" }),
          el("div", { class: "plays-grid" }, stage.my_submission.map((c) => renderWhiteCard(c))),
          el(
            "div",
            { style: "margin-top:0.75rem;" },
            el("button", {
              class: "btn-sm",
              type: "button",
              text: "Take Back Play",
              onClick: () => sendAction({ action: "take_back_play" }),
            })
          )
        )
      );
      return;
    }

    // Hand Section
    const pickNeeded = stage.call.pick;
    const handGrid = el(
      "div",
      { class: "hand-grid" },
      game.my_hand.map((card) => {
        const selIdx = selectedCards.findIndex((s) => s.card_id === card.id);
        const isSelected = selIdx !== -1;

        const btn = el(
          "button",
          {
            class: `hand-card-btn ${isSelected ? "selected" : ""}`,
            type: "button",
            onClick: () => {
              if (isSelected) {
                selectedCards.splice(selIdx, 1);
                renderGameView(container, state, sendAction);
                return;
              }
              if (selectedCards.length >= pickNeeded) {
                if (pickNeeded === 1) {
                  selectedCards = [];
                } else {
                  return;
                }
              }
              if (card.is_blank) {
                promptBlankCardText(card, (customText) => {
                  selectedCards.push({ card_id: card.id, custom_text: customText });
                  renderGameView(container, state, sendAction);
                });
              } else {
                selectedCards.push({ card_id: card.id, custom_text: null });
                renderGameView(container, state, sendAction);
              }
            },
          },
          renderWhiteCard(card)
        );

        if (isSelected) {
          btn.firstChild.appendChild(
            el("span", { class: "pick-badge", text: String(selIdx + 1) })
          );
        }
        return btn;
      })
    );

    layout.appendChild(
      el(
        "div",
        { class: "hand-section" },
        el("h3", { text: `Your Hand — Pick ${pickNeeded}` }),
        handGrid
      )
    );

    // Sticky Bottom Action Bar
    const submitBtn = el("button", {
      class: "btn-primary",
      type: "button",
      disabled: selectedCards.length !== pickNeeded,
      text: `Submit Play (${selectedCards.length}/${pickNeeded})`,
      onClick: () => {
        const payload = selectedCards.slice();
        selectedCards = [];
        sendAction({ action: "submit_play", cards: payload });
      },
    });

    const rebootBtn =
      state.rules.house_rules.reboot_cost &&
      me &&
      me.score >= state.rules.house_rules.reboot_cost
        ? el("button", {
            class: "btn-sm",
            type: "button",
            text: `Reboot Hand (-${state.rules.house_rules.reboot_cost} pt)`,
            onClick: () => sendAction({ action: "reboot_hand" }),
          })
        : null;

    const neverBtn =
      state.rules.house_rules.never_have_i_ever && selectedCards.length === 1
        ? el("button", {
            class: "btn-sm",
            type: "button",
            text: "Never Have I Ever (Swap)",
            onClick: () => {
              const cid = selectedCards[0].card_id;
              selectedCards = [];
              sendAction({ action: "never_have_i_ever", card_id: cid });
            },
          })
        : null;

    layout.appendChild(
      el("div", { class: "sticky-action-bar" }, submitBtn, neverBtn, rebootBtn)
    );
    return;
  }

  // Revealing / Judging / Complete
  const plays = stage.plays || [];
  const playsGrid = el(
    "div",
    { class: "plays-grid" },
    plays.map((play) => {
      const isWinner =
        stage.stage === "complete" && stage.winner_play_id === play.play_id;

      const likeBtn = el("button", {
        class: "btn-sm",
        type: "button",
        text: `${play.liked_by_me ? "♥" : "♡"} ${play.likes}`,
        onClick: () => sendAction({ action: "toggle_like", play_id: play.play_id }),
      });

      const pickWinnerBtn =
        stage.stage === "judging" && isCzar
          ? el("button", {
              class: "btn-sm btn-success",
              type: "button",
              text: "Pick Winner",
              onClick: () => sendAction({ action: "judge_winner", play_id: play.play_id }),
            })
          : null;

      const authorBadge =
        play.player_id
          ? el("span", {
              class: isWinner ? "badge badge-czar" : "badge",
              text: isWinner
                ? `WINNER: ${userName(play.player_id)}`
                : userName(play.player_id),
            })
          : null;

      return el(
        "div",
        { class: `play-group ${isWinner ? "winner" : ""}` },
        play.cards.map((c) => renderWhiteCard(c)),
        el(
          "div",
          { class: "play-group-footer" },
          el("div", { style: "display:flex;gap:0.4rem;align-items:center;" }, likeBtn, authorBadge),
          pickWinnerBtn
        )
      );
    })
  );

  if (stage.stage === "revealing") {
    layout.appendChild(
      el(
        "div",
        { style: "display:flex;align-items:center;justify-content:space-between;flex-wrap:wrap;gap:0.5rem;" },
        el("h3", {
          style: "margin:0;",
          text: `Revealing Plays (${stage.revealed_count}/${stage.total_plays})`,
        }),
        isCzar
          ? el(
              "div",
              { style: "display:flex;gap:0.5rem;" },
              el("button", {
                class: "btn-primary",
                type: "button",
                text: "Reveal Next Card",
                onClick: () => sendAction({ action: "reveal_next" }),
              }),
              el("button", {
                class: "btn-sm",
                type: "button",
                text: "Reveal All",
                onClick: () => sendAction({ action: "skip_reveal" }),
              })
            )
          : null
      )
    );
  } else if (stage.stage === "judging") {
    layout.appendChild(
      el("h3", {
        style: "margin:0;",
        text: isCzar ? "Pick the winning play!" : `${userName(round.czar_id)} is judging...`,
      })
    );
  } else if (stage.stage === "complete" && !game.winner_id) {
    layout.appendChild(
      el(
        "div",
        { style: "display:flex;align-items:center;justify-content:space-between;flex-wrap:wrap;gap:0.5rem;" },
        el("h3", { style: "margin:0;", text: `${userName(stage.winner_id)} won this round!` }),
        el("button", {
          class: "btn-primary",
          type: "button",
          text: "Next Round",
          onClick: () => sendAction({ action: "next_round" }),
        })
      )
    );
  }

  layout.appendChild(playsGrid);
}

function promptBlankCardText(_card, onConfirm) {
  const input = el("input", {
    type: "text",
    placeholder: "Write your own white card...",
    maxlength: 200,
  });
  openModal(
    "Comedy Writer — Blank Card",
    el(
      "div",
      {},
      el("p", { style: "color:var(--text-muted);margin-top:0;", text: "Type anything to fill this blank card:" }),
      input,
      el(
        "div",
        { style: "margin-top:0.75rem;display:flex;justify-content:flex-end;" },
        el("button", {
          class: "btn-primary",
          type: "button",
          text: "Use Card",
          onClick: () => {
            if (!input.value.trim()) return;
            closeModal();
            onConfirm(input.value.trim());
          },
        })
      )
    )
  );
  setTimeout(() => input.focus(), 50);
}

function showHistoryModal(history, userName) {
  if (!history.length) {
    openModal("Round History", el("p", { style: "color:var(--text-muted);", text: "No completed rounds yet." }));
    return;
  }
  const items = history
    .slice()
    .reverse()
    .map((h) =>
      el(
        "div",
        { class: "roster-item", style: "flex-direction:column;align-items:flex-start;" },
        el("strong", { text: `Round ${h.number} — Winner: ${userName(h.winner_id)}` }),
        el("div", { style: "color:var(--text-muted);font-size:0.9rem;", text: h.call.text }),
        el("div", {
          style: "color:#86efac;font-size:0.9rem;font-weight:600;",
          text: h.winning_cards.map((c) => c.text).join(" / "),
        })
      )
    );
  openModal("Round History", el("div", {}, items));
}
