// Live countdown to the next prayer. Reloads when it reaches zero.
const el = document.querySelector(".countdown");
if (el) {
  const at = Number(el.dataset.at);
  const pad = (n) => String(n).padStart(2, "0");
  const tick = () => {
    const s = Math.max(0, Math.floor((at - Date.now()) / 1000));
    el.textContent = `${pad(Math.floor(s / 3600))}:${pad(Math.floor((s % 3600) / 60))}:${pad(s % 60)}`;
    if (s === 0) setTimeout(() => location.reload(), 2000);
  };
  tick();
  setInterval(tick, 1000);
}

// Ramadan Qada' multi-select mode (empty circles -> tap dates -> Save all at once)
function ramSync() {
  const grid = document.getElementById("ram-grid");
  if (!grid) return;
  const picked = [...grid.querySelectorAll(".ram-day.is-picked")].map((b) => b.dataset.date);
  const input = document.getElementById("ram-dates-input");
  const btn = document.getElementById("ram-save-btn");
  if (input) input.value = picked.join(",");
  if (btn) btn.textContent = `Save (${picked.length} ${picked.length === 1 ? "day" : "days"})`;
}

window.ramEnterSelect = () => {
  const card = document.getElementById("ramadan-card");
  if (!card || card.classList.contains("selecting")) return;
  card.classList.add("selecting");
  const bar = document.getElementById("ram-save-bar");
  const edit = document.getElementById("ram-edit-btn");
  const hint = document.getElementById("ram-hint");
  if (bar) bar.style.display = "flex";
  if (edit) edit.style.display = "none";
  if (hint) hint.textContent = "Tick all missed Ramadan dates, then tap Save";
  ramSync();
};

window.ramTapDate = (btn) => {
  const card = document.getElementById("ramadan-card");
  if (!card) return;
  if (!card.classList.contains("selecting")) {
    window.ramEnterSelect();
    return; // first tap enters select mode showing empty circles!
  }
  const picked = btn.classList.toggle("is-picked");
  const circle = btn.querySelector(".ram-circle");
  if (circle) circle.textContent = picked ? "✓" : "";
  ramSync();
};

window.ramCancelSelect = () => {
  const card = document.getElementById("ramadan-card");
  if (!card) return;
  const y = card.dataset.ramadan;
  if (window.htmx) htmx.ajax("GET", `/puasa/panel?tab=qada_puasa&ramadan=${y}`, { target: "#puasa-panel", swap: "outerHTML" });
};
