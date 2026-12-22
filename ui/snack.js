// Draws the snack. Where it is and how much is left comes from src-tauri/src/food.rs.
const { core: { invoke }, webviewWindow: { getCurrentWebviewWindow } } = window.__TAURI__;
const img = document.getElementById("snack");

function show(snack) {
  img.hidden = !snack;
  if (!snack) return;
  const [food, bites, right, size] = snack;
  img.src = `snacks/${food}_${bites}.png`;
  img.style.width = img.style.height = size + "px";
  img.style.top = 80 - size + "px";
  // The bites are on the side of his mouth.
  img.style.transform = `translateX(-50%) scaleX(${right ? 1 : -1})`;
}

getCurrentWebviewWindow().listen("snack", (e) => show(e.payload)).then(() => invoke("snack")).then(show);
