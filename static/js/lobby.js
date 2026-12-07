import { el, clear, toast, openModal, closeModal } from "./ui.js";

let activeTab = "rules";

export function renderLobbyView(container, state, packs, sendAction) {
  clear(container);

  const isHost = state.my_id === state.owner_id;
  const me = state.users.find((u) => u.id === state.my_id);

  // Top summary banner
  const inviteUrl = `${location.origin}/?join=${encodeURIComponent(state.code)}`;
  const copyBtn = el("button", {
    class: "btn-sm btn-primary",
    type: "button",
    text: `Copy Invite (${state.code})`,
    onClick: async () => {
      try {
        await navigator.clipboard.writeText(inviteUrl);
        toast("Invite link copied!", "success");
      } catch {
        toast(`Share code: ${state.code}`, "info");
      }
    },
  });

  const startBtn = isHost
    ? el("button", {
        class: "btn-success",
        type: "button",
        text: "Start Game",
        onClick: () => sendAction({ action: "start_game" }),
      })
    : el("span", { class: "badge", text: "Waiting for host to start..." });

  const headerPanel = el(
    "div",
    {
      class: "panel",
      style: "display:flex;align-items:center;justify-content:space-between;flex-wrap:wrap;gap:0.75rem;",
    },
    el(
      "div",
      {},
      el("h2", { style: "margin:0 0 0.25rem;", text: state.name }),
      el(
        "div",
        { style: "display:flex;gap:0.4rem;flex-wrap:wrap;align-items:center;" },
        el("span", { class: "badge", text: state.is_public ? "Public" : "Private" }),
        state.has_password ? el("span", { class: "badge", text: "Passworded" }) : null,
        el("span", {
          class: "badge",
          text: `${state.selected_packs.length} Pack(s)`,
        }),
        el("span", {
          class: "badge",
          text: `${state.custom_deck.white.length + state.custom_deck.black.length} Custom Cards`,
        })
      )
    ),
    el("div", { style: "display:flex;gap:0.5rem;flex-wrap:wrap;" }, copyBtn, startBtn)
  );

  container.appendChild(headerPanel);

  // Navigation Tabs
  const tabs = [
    { id: "rules", label: "Rules & House Rules" },
    { id: "packs", label: `Card Packs (${state.selected_packs.length})` },
    {
      id: "custom",
      label: `Custom Cards (${state.custom_deck.white.length + state.custom_deck.black.length})`,
    },
    { id: "players", label: `Players (${state.users.length})` },
  ];

  const tabBar = el(
    "div",
    { class: "tabs" },
    tabs.map((t) =>
      el("button", {
        class: `tab-btn ${activeTab === t.id ? "active" : ""}`,
        type: "button",
        text: t.label,
        onClick: () => {
          activeTab = t.id;
          renderLobbyView(container, state, packs, sendAction);
        },
      })
    )
  );
  container.appendChild(tabBar);

  const tabBody = el("div");
  container.appendChild(tabBody);

  if (activeTab === "rules") {
    renderRulesTab(tabBody, state, isHost, sendAction);
  } else if (activeTab === "packs") {
    renderPacksTab(tabBody, state, packs, isHost, sendAction);
  } else if (activeTab === "custom") {
    renderCustomTab(tabBody, state, isHost, sendAction);
  } else {
    renderPlayersTab(tabBody, state, me, isHost, sendAction);
  }
}

function sendConfig(state, overrides, sendAction) {
  const rules = structuredClone(state.rules);
  if (overrides.rules) {
    Object.assign(rules, overrides.rules);
  }
  sendAction({
    action: "configure",
    name: overrides.name ?? state.name,
    is_public: overrides.is_public ?? state.is_public,
    password: overrides.password !== undefined ? overrides.password : null,
    selected_packs: overrides.selected_packs ?? state.selected_packs,
    rules,
  });
}

function renderRulesTab(container, state, isHost, sendAction) {
  const r = state.rules;
  const hr = r.house_rules;

  const lobbyNameInput = el("input", {
    type: "text",
    value: state.name,
    maxlength: 60,
    disabled: !isHost,
  });
  const publicChk = el("input", {
    type: "checkbox",
    checked: state.is_public,
    disabled: !isHost,
  });
  const passwordInput = el("input", {
    type: "password",
    placeholder: state.has_password ? "Leave blank to keep, or enter new" : "Optional lobby password",
    maxlength: 64,
    disabled: !isHost,
  });

  const handSizeInput = el("input", {
    type: "number",
    min: 3,
    max: 20,
    value: r.hand_size,
    disabled: !isHost,
  });
  const scoreLimitInput = el("input", {
    type: "number",
    min: 0,
    max: 100,
    value: r.score_limit ?? 0,
    disabled: !isHost,
  });
  const dramaticChk = el("input", {
    type: "checkbox",
    checked: r.dramatic_reveal,
    disabled: !isHost,
  });

  const randoInput = el("input", {
    type: "number",
    min: 0,
    max: 10,
    value: hr.rando_count,
    disabled: !isHost,
  });

  const cwEnabled = el("input", {
    type: "checkbox",
    checked: Boolean(hr.comedy_writer),
    disabled: !isHost,
  });
  const cwCount = el("input", {
    type: "number",
    min: 1,
    max: 500,
    value: hr.comedy_writer?.count ?? 20,
    disabled: !isHost,
  });
  const cwExclusive = el("input", {
    type: "checkbox",
    checked: Boolean(hr.comedy_writer?.exclusive),
    disabled: !isHost,
  });

  const czarChoicesChk = el("input", {
    type: "checkbox",
    checked: Boolean(hr.czar_choices),
    disabled: !isHost,
  });
  const czarChoicesNum = el("input", {
    type: "number",
    min: 2,
    max: 5,
    value: hr.czar_choices?.choices ?? 3,
    disabled: !isHost,
  });

  const packingHeatChk = el("input", {
    type: "checkbox",
    checked: hr.packing_heat,
    disabled: !isHost,
  });
  const neverChk = el("input", {
    type: "checkbox",
    checked: hr.never_have_i_ever,
    disabled: !isHost,
  });
  const winnersPickChk = el("input", {
    type: "checkbox",
    checked: hr.winners_pick,
    disabled: !isHost,
  });

  const rebootChk = el("input", {
    type: "checkbox",
    checked: hr.reboot_cost !== null && hr.reboot_cost !== undefined,
    disabled: !isHost,
  });
  const rebootCost = el("input", {
    type: "number",
    min: 1,
    max: 20,
    value: hr.reboot_cost ?? 1,
    disabled: !isHost,
  });

  const timeModeSelect = el(
    "select",
    { disabled: !isHost },
    el("option", { value: "soft", text: "Soft (Allow Skip/Nudge)", selected: r.time_limit_mode === "soft" }),
    el("option", { value: "hard", text: "Hard (Auto-Away / Auto-Pick)", selected: r.time_limit_mode === "hard" })
  );
  const playingSecsInput = el("input", {
    type: "number",
    min: 0,
    max: 600,
    value: r.playing_seconds ?? 0,
    disabled: !isHost,
  });
  const judgingSecsInput = el("input", {
    type: "number",
    min: 0,
    max: 600,
    value: r.judging_seconds ?? 0,
    disabled: !isHost,
  });

  const saveBtn = isHost
    ? el("button", {
        class: "btn-primary",
        type: "button",
        text: "Save Lobby Settings",
        onClick: () => {
          const scoreVal = parseInt(scoreLimitInput.value, 10);
          const playSec = parseInt(playingSecsInput.value, 10);
          const judgeSec = parseInt(judgingSecsInput.value, 10);

          const nextRules = {
            hand_size: parseInt(handSizeInput.value, 10) || 10,
            score_limit: scoreVal > 0 ? scoreVal : null,
            max_players: r.max_players,
            time_limit_mode: timeModeSelect.value,
            starting_seconds: r.starting_seconds,
            playing_seconds: playSec >= 10 ? playSec : null,
            revealing_seconds: r.revealing_seconds,
            judging_seconds: judgeSec >= 10 ? judgeSec : null,
            dramatic_reveal: dramaticChk.checked,
            house_rules: {
              rando_count: parseInt(randoInput.value, 10) || 0,
              comedy_writer: cwEnabled.checked
                ? {
                    count: parseInt(cwCount.value, 10) || 20,
                    exclusive: cwExclusive.checked,
                  }
                : null,
              czar_choices: czarChoicesChk.checked
                ? { choices: parseInt(czarChoicesNum.value, 10) || 3 }
                : null,
              packing_heat: packingHeatChk.checked,
              reboot_cost: rebootChk.checked ? parseInt(rebootCost.value, 10) || 1 : null,
              never_have_i_ever: neverChk.checked,
              winners_pick: winnersPickChk.checked,
            },
          };

          const pwVal = passwordInput.value.trim();
          sendConfig(
            state,
            {
              name: lobbyNameInput.value,
              is_public: publicChk.checked,
              password: pwVal.length > 0 ? pwVal : undefined,
              rules: nextRules,
            },
            sendAction
          );
          toast("Settings updated", "success");
        },
      })
    : null;

  const generalPanel = el(
    "div",
    { class: "panel" },
    el("h3", { text: "General & Timers" }),
    el("div", { class: "field" }, el("label", { text: "Lobby Name" }), lobbyNameInput),
    el(
      "div",
      { class: "checkbox-row" },
      el("span", { text: "List in Public Lobby Browser" }),
      publicChk
    ),
    el(
      "div",
      { class: "field", style: "margin-top:0.75rem;" },
      el("label", { text: "Lobby Password" }),
      passwordInput
    ),
    el(
      "div",
      { class: "grid-2" },
      el("div", { class: "field" }, el("label", { text: "Hand Size (3–20)" }), handSizeInput),
      el("div", { class: "field" }, el("label", { text: "Score Limit (0 = Endless)" }), scoreLimitInput)
    ),
    el(
      "div",
      { class: "checkbox-row" },
      el("span", { text: "Dramatic One-by-One Reveal" }),
      dramaticChk
    ),
    el(
      "div",
      { class: "field", style: "margin-top:0.75rem;" },
      el("label", { text: "Timer Mode" }),
      timeModeSelect
    ),
    el(
      "div",
      { class: "grid-2" },
      el("div", { class: "field" }, el("label", { text: "Playing Timer (sec, 0=Off)" }), playingSecsInput),
      el("div", { class: "field" }, el("label", { text: "Judging Timer (sec, 0=Off)" }), judgingSecsInput)
    )
  );

  const housePanel = el(
    "div",
    { class: "panel" },
    el("h3", { text: "House Rules" }),
    el(
      "div",
      { class: "field" },
      el("label", { text: "Rando Cardrissian AI Players (0–10)" }),
      randoInput
    ),
    el(
      "div",
      { class: "checkbox-row" },
      el("div", {}, el("strong", { text: "Comedy Writer" }), el("div", { style: "font-size:0.8rem;color:var(--text-muted);", text: "Adds blank cards players write when played" })),
      cwEnabled
    ),
    el(
      "div",
      { class: "grid-2", style: "margin-top:0.5rem;" },
      el("div", { class: "field" }, el("label", { text: "Blank Card Count" }), cwCount),
      el("div", { class: "checkbox-row" }, el("span", { text: "Blanks Only (Exclusive)" }), cwExclusive)
    ),
    el(
      "div",
      { class: "checkbox-row" },
      el("div", {}, el("strong", { text: "Czar Choices" }), el("div", { style: "font-size:0.8rem;color:var(--text-muted);", text: "Czar picks from multiple black cards" })),
      czarChoicesChk
    ),
    el("div", { class: "field", style: "margin-top:0.5rem;" }, el("label", { text: "Black Card Choices (2–5)" }), czarChoicesNum),
    el(
      "div",
      { class: "checkbox-row" },
      el("div", {}, el("strong", { text: "Packing Heat" }), el("div", { style: "font-size:0.8rem;color:var(--text-muted);", text: "Draw extra cards on Pick 2+ rounds" })),
      packingHeatChk
    ),
    el(
      "div",
      { class: "checkbox-row" },
      el("div", {}, el("strong", { text: "Never Have I Ever" }), el("div", { style: "font-size:0.8rem;color:var(--text-muted);", text: "Discard unknown card publicly for a new one" })),
      neverChk
    ),
    el(
      "div",
      { class: "checkbox-row" },
      el("div", {}, el("strong", { text: "Winner's Pick" }), el("div", { style: "font-size:0.8rem;color:var(--text-muted);", text: "Round winner becomes the next Card Czar" })),
      winnersPickChk
    ),
    el(
      "div",
      { class: "checkbox-row" },
      el("div", {}, el("strong", { text: "Reboot the Universe" }), el("div", { style: "font-size:0.8rem;color:var(--text-muted);", text: "Spend points to redraw your entire hand" })),
      rebootChk
    ),
    el("div", { class: "field", style: "margin-top:0.5rem;" }, el("label", { text: "Reboot Cost (Points)" }), rebootCost),
    saveBtn ? el("div", { style: "margin-top:1rem;" }, saveBtn) : null
  );

  container.appendChild(el("div", { class: "grid-2" }, generalPanel, housePanel));
}

let packSearch = "";
let packFilter = "all";

function renderPacksTab(container, state, packs, isHost, sendAction) {
  const selectedSet = new Set(state.selected_packs);

  const searchInput = el("input", {
    type: "text",
    placeholder: "Search 400+ packs by name or category...",
    value: packSearch,
    onInput: (e) => {
      packSearch = e.target.value;
      renderPackList();
    },
  });

  const filterSelect = el(
    "select",
    {
      onChange: (e) => {
        packFilter = e.target.value;
        renderPackList();
      },
    },
    el("option", { value: "all", text: "All Packs", selected: packFilter === "all" }),
    el("option", { value: "official", text: "Official Only", selected: packFilter === "official" }),
    el("option", { value: "community", text: "Community / Fan", selected: packFilter === "community" })
  );

  const listNode = el("div", { class: "pack-list" });
  const summaryNode = el("div", { style: "margin:0.5rem 0;font-size:0.88rem;color:var(--text-muted);" });

  function updateSummary() {
    let whiteSum = 0;
    let blackSum = 0;
    for (const p of packs) {
      if (selectedSet.has(p.id)) {
        whiteSum += p.white_count;
        blackSum += p.black_count;
      }
    }
    summaryNode.textContent = `Selected: ${selectedSet.size} pack(s) — ${whiteSum} White cards, ${blackSum} Black cards`;
  }

  function renderPackList() {
    clear(listNode);
    const q = packSearch.trim().toLowerCase();
    const filtered = packs.filter((p) => {
      if (packFilter === "official" && !p.official) return false;
      if (packFilter === "community" && p.official) return false;
      if (!q) return true;
      return (
        p.name.toLowerCase().includes(q) ||
        p.category.toLowerCase().includes(q)
      );
    });

    const capped = filtered.slice(0, 150);
    for (const p of capped) {
      const checked = selectedSet.has(p.id);
      const chk = el("input", {
        type: "checkbox",
        checked,
        disabled: !isHost,
      });

      const toggle = () => {
        if (!isHost) return;
        if (selectedSet.has(p.id)) selectedSet.delete(p.id);
        else selectedSet.add(p.id);
        sendConfig(state, { selected_packs: Array.from(selectedSet) }, sendAction);
      };

      chk.addEventListener("click", (e) => {
        e.stopPropagation();
        toggle();
      });

      const row = el(
        "div",
        { class: "pack-item", onClick: toggle },
        el(
          "div",
          {},
          el("div", { style: "font-weight:600;", text: p.name }),
          el("div", {
            style: "font-size:0.78rem;color:var(--text-muted);",
            text: `${p.official ? "Official" : p.category} • ${p.white_count}W / ${p.black_count}B`,
          })
        ),
        chk
      );
      listNode.appendChild(row);
    }

    if (filtered.length > capped.length) {
      listNode.appendChild(
        el("div", {
          style: "padding:0.75rem;text-align:center;color:var(--text-muted);font-size:0.85rem;",
          text: `Showing first ${capped.length} of ${filtered.length} matching packs. Refine search to see more.`,
        })
      );
    }
  }

  updateSummary();
  renderPackList();

  const clearBtn = isHost
    ? el("button", {
        class: "btn-sm btn-danger",
        type: "button",
        text: "Clear All",
        onClick: () => sendConfig(state, { selected_packs: [] }, sendAction),
      })
    : null;

  container.appendChild(
    el(
      "div",
      { class: "panel" },
      el(
        "div",
        { class: "grid-2", style: "margin-bottom:0.5rem;" },
        searchInput,
        filterSelect
      ),
      el(
        "div",
        { style: "display:flex;align-items:center;justify-content:space-between;flex-wrap:wrap;gap:0.5rem;margin-bottom:0.5rem;" },
        summaryNode,
        clearBtn
      ),
      listNode
    )
  );
}

function renderCustomTab(container, state, isHost, sendAction) {
  const whiteInput = el("input", {
    type: "text",
    placeholder: "e.g., A suspiciously sticky keyboard.",
    maxlength: 240,
    disabled: !isHost,
  });
  const blackInput = el("input", {
    type: "text",
    placeholder: "e.g., Why did the deploy fail? _.",
    maxlength: 300,
    disabled: !isHost,
  });

  const addWhiteBtn = el("button", {
    class: "btn-primary",
    type: "button",
    text: "Add White",
    disabled: !isHost,
    onClick: () => {
      if (!whiteInput.value.trim()) return;
      sendAction({ action: "add_custom_white", text: whiteInput.value });
      whiteInput.value = "";
    },
  });

  const addBlackBtn = el("button", {
    class: "btn-primary",
    type: "button",
    text: "Add Black",
    disabled: !isHost,
    onClick: () => {
      if (!blackInput.value.trim()) return;
      sendAction({ action: "add_custom_black", text: blackInput.value });
      blackInput.value = "";
    },
  });

  const importBtn = el("button", {
    class: "btn-sm",
    type: "button",
    text: "Bulk Import (JSON / Text)",
    disabled: !isHost,
    onClick: () => {
      const ta = el("textarea", {
        rows: 8,
        placeholder:
          "Paste white cards one per line,\n----------\nthen black cards (use _ for blanks).\nOr paste JSON: {\"white\":[...],\"black\":[...]}",
      });
      openModal(
        "Import Custom Cards",
        el(
          "div",
          {},
          ta,
          el(
            "div",
            { style: "margin-top:0.75rem;display:flex;justify-content:flex-end;gap:0.5rem;" },
            el("button", {
              class: "btn-primary",
              type: "button",
              text: "Import",
              onClick: () => {
                sendAction({ action: "import_custom_deck", data: ta.value });
                closeModal();
              },
            })
          )
        )
      );
    },
  });

  const exportBtn = el("button", {
    class: "btn-sm",
    type: "button",
    text: "Export JSON",
    onClick: () => {
      const json = JSON.stringify(state.custom_deck, null, 2);
      navigator.clipboard?.writeText(json).then(
        () => toast("Custom deck JSON copied!", "success"),
        () => openModal("Custom Deck JSON", el("textarea", { rows: 10, value: json }))
      );
    },
  });

  const clearBtn = isHost
    ? el("button", {
        class: "btn-sm btn-danger",
        type: "button",
        text: "Clear Custom",
        onClick: () => sendAction({ action: "clear_custom_deck" }),
      })
    : null;

  const whiteList = el(
    "div",
    {},
    state.custom_deck.white.map((w, idx) =>
      el(
        "div",
        { class: "roster-item" },
        el("span", { text: w }),
        isHost
          ? el("button", {
              class: "btn-sm btn-danger",
              type: "button",
              text: "Remove",
              onClick: () => sendAction({ action: "remove_custom_white", index: idx }),
            })
          : null
      )
    )
  );

  const blackList = el(
    "div",
    {},
    state.custom_deck.black.map((b, idx) =>
      el(
        "div",
        { class: "roster-item" },
        el("span", { text: `${b.text} (Pick ${b.pick})` }),
        isHost
          ? el("button", {
              class: "btn-sm btn-danger",
              type: "button",
              text: "Remove",
              onClick: () => sendAction({ action: "remove_custom_black", index: idx }),
            })
          : null
      )
    )
  );

  container.appendChild(
    el(
      "div",
      { class: "panel" },
      el(
        "div",
        { style: "display:flex;gap:0.5rem;flex-wrap:wrap;margin-bottom:1rem;" },
        importBtn,
        exportBtn,
        clearBtn
      ),
      el(
        "div",
        { class: "grid-2" },
        el(
          "div",
          {},
          el("h3", { text: `White Cards (${state.custom_deck.white.length})` }),
          el("div", { style: "display:flex;gap:0.5rem;margin-bottom:0.75rem;" }, whiteInput, addWhiteBtn),
          whiteList
        ),
        el(
          "div",
          {},
          el("h3", { text: `Black Cards (${state.custom_deck.black.length})` }),
          el("div", { style: "display:flex;gap:0.5rem;margin-bottom:0.75rem;" }, blackInput, addBlackBtn),
          blackList
        )
      )
    )
  );
}

function renderPlayersTab(container, state, me, isHost, sendAction) {
  const roleToggle = me
    ? el("button", {
        class: "btn-sm",
        type: "button",
        text: me.role === "player" ? "Switch to Spectator" : "Switch to Player",
        onClick: () =>
          sendAction({
            action: "set_role",
            role: me.role === "player" ? "spectator" : "player",
          }),
      })
    : null;

  const list = state.users.map((u) => {
    const controls = [];
    if (isHost && u.id !== state.my_id && !u.is_ai) {
      controls.push(
        el("button", {
          class: "btn-sm",
          type: "button",
          text: "Make Host",
          onClick: () => sendAction({ action: "transfer_host", user_id: u.id }),
        }),
        el("button", {
          class: "btn-sm btn-danger",
          type: "button",
          text: "Kick",
          onClick: () => sendAction({ action: "kick_user", user_id: u.id }),
        })
      );
    }

    return el(
      "div",
      { class: "roster-item" },
      el(
        "div",
        { style: "display:flex;align-items:center;gap:0.4rem;flex-wrap:wrap;" },
        el("strong", { text: u.name }),
        u.is_host ? el("span", { class: "badge badge-host", text: "HOST" }) : null,
        u.is_ai ? el("span", { class: "badge badge-ai", text: "AI" }) : null,
        u.role === "spectator" ? el("span", { class: "badge", text: "Spectator" }) : null,
        !u.connected && !u.is_ai ? el("span", { class: "badge badge-away", text: "Offline" }) : null
      ),
      el("div", { style: "display:flex;gap:0.4rem;" }, controls)
    );
  });

  container.appendChild(
    el(
      "div",
      { class: "panel" },
      el(
        "div",
        { style: "display:flex;align-items:center;justify-content:space-between;margin-bottom:0.75rem;" },
        el("h3", { style: "margin:0;", text: "Lobby Roster" }),
        roleToggle
      ),
      list
    )
  );
}
