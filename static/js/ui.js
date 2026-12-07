export function el(tag, attrs = {}, ...children) {
  const node = document.createElement(tag);
  for (const [k, v] of Object.entries(attrs || {})) {
    if (v === undefined || v === null || v === false) continue;
    if (k === "class") {
      node.className = v;
    } else if (k === "text") {
      node.textContent = String(v);
    } else if (k.startsWith("on") && typeof v === "function") {
      node.addEventListener(k.slice(2).toLowerCase(), v);
    } else if (k === "checked" || k === "disabled" || k === "selected") {
      node[k] = Boolean(v);
    } else if (k === "value") {
      node.value = String(v);
    } else {
      node.setAttribute(k, String(v));
    }
  }
  for (const child of children.flat()) {
    if (child === undefined || child === null || child === false) continue;
    if (typeof child === "string" || typeof child === "number") {
      node.appendChild(document.createTextNode(String(child)));
    } else {
      node.appendChild(child);
    }
  }
  return node;
}

export function clear(node) {
  while (node.firstChild) {
    node.removeChild(node.firstChild);
  }
}

export function toast(message, kind = "info") {
  const container = document.getElementById("toast-container");
  if (!container) return;
  const item = el("div", { class: `toast ${kind}`, text: message });
  container.appendChild(item);
  setTimeout(() => {
    item.remove();
  }, 3800);
}

export function openModal(title, contentNode) {
  const root = document.getElementById("modal-root");
  if (!root) return;
  clear(root);

  const closeBtn = el("button", {
    class: "btn-sm",
    type: "button",
    text: "Close",
    onClick: closeModal,
  });

  const header = el(
    "div",
    {
      style: "display:flex;align-items:center;justify-content:space-between;margin-bottom:1rem;gap:0.5rem;",
    },
    el("h3", { style: "margin:0;", text: title }),
    closeBtn
  );

  const card = el("div", { class: "modal-card" }, header, contentNode);
  root.appendChild(card);
  root.classList.remove("hidden");

  root.onclick = (e) => {
    if (e.target === root) closeModal();
  };
}

export function closeModal() {
  const root = document.getElementById("modal-root");
  if (!root) return;
  root.classList.add("hidden");
  clear(root);
}

/**
 * Safely renders a Black Card, interpolating filled white cards into `_` blanks using DOM nodes (no innerHTML).
 */
export function renderBlackCard(call, filledTexts = []) {
  const textNode = el("div", { class: "cah-card-text" });
  const parts = call.text.split("_");

  if (parts.length === 1) {
    textNode.appendChild(document.createTextNode(call.text));
    if (filledTexts.length > 0) {
      textNode.appendChild(document.createTextNode(" "));
      textNode.appendChild(
        el("span", { class: "cah-blank-fill", text: filledTexts.join(" / ") })
      );
    }
  } else {
    parts.forEach((part, idx) => {
      textNode.appendChild(document.createTextNode(part));
      if (idx < parts.length - 1) {
        const fill = filledTexts[idx];
        if (fill) {
          textNode.appendChild(
            el("span", { class: "cah-blank-fill", text: fill })
          );
        } else {
          textNode.appendChild(document.createTextNode("______"));
        }
      }
    });
  }

  const meta = el(
    "div",
    { class: "cah-card-meta" },
    el("span", { text: call.source || "Cards Against Humanity" }),
    el("span", { text: `PICK ${call.pick}` })
  );

  return el("div", { class: "cah-card cah-black" }, textNode, meta);
}

export function renderWhiteCard(card) {
  return el(
    "div",
    { class: "cah-card cah-white" },
    el("div", { class: "cah-card-text", text: card.text }),
    el(
      "div",
      { class: "cah-card-meta" },
      el("span", { text: card.source || "White" }),
      card.is_blank ? el("span", { text: "BLANK" }) : null
    )
  );
}
