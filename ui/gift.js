// Draws a picture he brought. What is on it comes from src-tauri/src/pictures.rs.
const { core: { invoke, convertFileSrc } } = window.__TAURI__;
const gift = document.getElementById("gift");
const art = document.getElementById("art");

invoke("gift").then((card) => {
  if (!card) return;
  gift.className = card.words === null ? "photo" : `paper${card.paper}`;
  document.getElementById("note").textContent = card.words ?? "";
  art.src = convertFileSrc(card.src, "gremlin");
  // Linux makes small windows bigger, so the window itself can't say how big it is.
  gift.style.width = card.wide + "px";
  gift.style.height = card.tall + "px";
  gift.hidden = false;
});

// Rust moves the window along with the mouse.
gift.addEventListener("pointerdown", (e) => {
  if (e.button !== 0 || e.target.id === "close") return;
  gift.setPointerCapture(e.pointerId);
  invoke("hold_gift", { held: true });
});
for (const end of ["pointerup", "pointercancel"]) {
  gift.addEventListener(end, () => invoke("hold_gift", { held: false }));
}
document.getElementById("close").addEventListener("click", () => invoke("close_gift"));
addEventListener("contextmenu", (e) => e.preventDefault());
