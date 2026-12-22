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

function draw() {
  const [move, i, right] = now;
  const img = pictures[move]?.[i];
  if (!img?.complete || !img.naturalWidth) return; // keep the old picture until this one is ready
  // Stay sharp when he goes to a screen with another scale.
  const sharp = Math.round(size * devicePixelRatio);
  if (him.width !== sharp) him.width = him.height = sharp;
  pen.setTransform(right ? 1 : -1, 0, 0, 1, right ? 0 : him.width, 0);
  pen.clearRect(0, 0, him.width, him.height);
  pen.drawImage(img, 0, 0, him.width, him.height);
}


// Spin around his middle, and squash towards his feet.
function shape([angle, wide, tall]) {
  const down = (feet - middle).toFixed(1);
  him.style.transform = `translateX(-50%) translateY(${down}px) scale(${wide / 100}, ${tall / 100}) translateY(${-down}px) rotate(${angle}deg)`;
}

function look({ no, body, feet: f, middle: m, under, moves }) {
  size = body;
  feet = f * body;
  middle = feet - m * body;
  him.style.transformOrigin = `50% ${middle}px`;
  document.documentElement.style.setProperty("--under", under * body + "px");
  shape([0, 100, 100]);
  document.documentElement.style.setProperty("--body", body + "px");
  him.style.width = him.style.height = body + "px";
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
  say.style.setProperty("--dx", payload[1] + "px");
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
