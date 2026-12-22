// This page only draws what Rust tells it to. All the thinking is in src-tauri/src/brain.rs.
const { core: { invoke, convertFileSrc }, event: { listen } } = window.__TAURI__;
const him = document.getElementById("him");
const say = document.getElementById("say");
const pen = him.getContext("2d");
let pictures = {};
let now = ["idle", 0, true];

function draw() {
  const [move, i, right] = now;
  const img = pictures[move]?.[i];
  if (!img?.complete || !img.naturalWidth) return; // keep the old picture until this one is ready
  pen.setTransform(right ? 1 : -1, 0, 0, 1, right ? 0 : him.width, 0);
  pen.clearRect(0, 0, him.width, him.height);
  pen.drawImage(img, 0, 0, him.width, him.height);
}

function look({ no, body, moves }) {
  document.documentElement.style.setProperty("--body", body + "px");
  him.style.width = him.style.height = body + "px";
  him.width = him.height = Math.round(body * devicePixelRatio);
  pictures = Object.fromEntries(moves.map(([move, n]) => [move, Array.from({ length: n }, (_, i) => {
    const img = new Image();
    img.onload = () => { if (now[0] === move && now[1] === i) draw(); };
    img.src = convertFileSrc(`${no}~${move}~${i}`, "gremlin");
    return img;
  })]));
  draw();
}

listen("frame", (e) => { now = e.payload; draw(); });
listen("look", (e) => look(e.payload));
listen("say", ({ payload }) => {
  say.hidden = !payload;
  if (!payload) return;
  say.textContent = payload[0];
  say.style.setProperty("--dx", payload[1] + "px");
});
invoke("ready").then(look);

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
addEventListener("contextmenu", (e) => { e.preventDefault(); invoke("open_menu"); });
