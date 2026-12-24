// This page only draws what Rust tells it to. All the thinking is in src-tauri/src/brain.rs.
const { core: { invoke, convertFileSrc }, webviewWindow: { getCurrentWebviewWindow } } = window.__TAURI__;
// Only news for this window. There can be another gremlin in another one.
const me = getCurrentWebviewWindow();
const listen = (name, then) => me.listen(name, then);
const him = document.getElementById("him");
const say = document.getElementById("say");
const pen = him.getContext("2d");
let pictures = {};
let now = ["idle", 0, true];
let size = 128, feet = 0, middle = 0;
// Extra room above his picture, as a part of it. Hats can stick out.
const HEAD = 0.2;
let hat = null; // [picture, how wide]
let spots = {}; // where the hat goes, for every move


function draw() {
  const [move, i, right] = now;
  const img = pictures[move]?.[i];
  if (!img?.complete || !img.naturalWidth) return; // keep the old picture until this one is ready
  // Stay sharp when he goes to a screen with another scale.
  const sharp = Math.round(size * devicePixelRatio);
  const top = Math.round(sharp * HEAD);
  if (him.width !== sharp) {
    him.width = sharp;
    him.height = sharp + top;
  }
  pen.setTransform(right ? 1 : -1, 0, 0, 1, right ? 0 : him.width, 0);
  pen.clearRect(0, 0, him.width, him.height);
  pen.drawImage(img, 0, top, sharp, sharp);
  const spot = spots[move]?.[i];
  if (!hat || !spot || !hat[0].complete || !hat[0].naturalWidth) return;
  const wide = hat[1] * sharp;
  pen.translate(spot[0] * sharp, top + spot[1] * sharp);
  pen.rotate(spot[2] * Math.PI / 180);
  // The middle of the brim is 80% down in every hat picture.
  pen.drawImage(hat[0], -wide / 2, -0.8 * wide, wide, wide);
}

// Spin around his middle, and squash towards his feet.
function shape([angle, wide, tall]) {
  const down = (feet - middle).toFixed(1);
  him.style.transform = `translateX(-50%) translateY(${down}px) scale(${wide / 100}, ${tall / 100}) translateY(${-down}px) rotate(${angle}deg)`;
}

function look({ no, body, feet: f, middle: m, under, moves, hat: wears }) {
  size = body;
  feet = f * body;
  middle = feet - m * body;
  him.style.transformOrigin = `50% ${middle + HEAD * body}px`;
  document.documentElement.style.setProperty("--under", under * body + "px");
  shape([0, 100, 100]);
  document.documentElement.style.setProperty("--body", body + "px");
  him.style.width = body + "px";
  him.style.height = body * (1 + HEAD) + "px";
  spots = Object.fromEntries(moves.map(([move, , at]) => [move, at]));
  hat = null;
  if (wears) {
    const img = new Image();
    img.onload = draw;
    img.src = `hats/${wears[0]}.png`;
    hat = [img, wears[1]];
  }
  pictures = Object.fromEntries(moves.map(([move, n]) => [move, Array.from({ length: n }, (_, i) => {
    const img = new Image();
    img.onload = () => { if (now[0] === move && now[1] === i) draw(); };
    img.src = convertFileSrc(`${no}~${move}~${i}`, "gremlin");
    return img;
  })]));
  draw();
}

listen("frame", (e) => { now = e.payload; draw(); });
listen("shape", (e) => shape(e.payload));
listen("look", (e) => look(e.payload));
listen("say", ({ payload }) => {
  say.hidden = !payload;
  if (!payload) return;
  document.getElementById("words").textContent = payload[0];
  document.getElementById("ask").hidden = !payload[2];
  // Slide it back onto the screen, but not out of this window.
  const most = Math.max(0, (innerWidth - say.offsetWidth) / 2);
  say.style.setProperty("--dx", Math.max(-most, Math.min(most, payload[1])) + "px");
});
invoke("ready").then((l) => l && look(l));

for (const id of ["yes", "no"]) {
  document.getElementById(id).addEventListener("click", () => invoke("answer", { yes: id === "yes" }));
}

him.addEventListener("pointerdown", (e) => {
  if (e.button !== 0) return;
  him.setPointerCapture(e.pointerId);
  him.classList.add("held");
  invoke("grab");
});
for (const end of ["pointerup", "pointercancel", "lostpointercapture"]) {
  him.addEventListener(end, () => {
    if (!him.classList.contains("held")) return;
    him.classList.remove("held");
    invoke("drop_him");
  });
}
addEventListener("resize", draw);
addEventListener("contextmenu", (e) => { e.preventDefault(); invoke("open_menu"); });
