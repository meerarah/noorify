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
