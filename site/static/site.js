/*
    Everything here is extra: without it, every page still shows all of its content. It remembers
    the color picked on the home page, adds buttons that copy code, and makes the two pictures on
    the home page react.
*/
"use strict";

const PICKED = "kroma-accent";

/** Black or white, whichever is easier to read on a color such as #7c8cff. */
function readableOn(color) {
  const [red, green, blue] = [1, 3, 5].map((at) => {
    const part = parseInt(color.slice(at, at + 2), 16) / 255;
    return part <= 0.04045 ? part / 12.92 : ((part + 0.055) / 1.055) ** 2.4;
  });
  const light = 0.2126 * red + 0.7152 * green + 0.0722 * blue;
  return (light + 0.05) ** 2 > 1.05 * 0.05 ? "#000000" : "#ffffff";
}

function wear(color) {
  const { style } = document.documentElement;
  style.setProperty("--accent", color);
  style.setProperty("--on-accent", readableOn(color));
}

/** Storage can be switched off in a browser, and then the color lasts for one page. */
function remembered() {
  try {
    const color = localStorage.getItem(PICKED) ?? "";
    return /^#[0-9a-f]{6}$/.test(color) ? color : null;
  } catch {
    return null;
  }
}

function remember(color) {
  try {
    localStorage.setItem(PICKED, color);
  } catch {
    // The page wears the color anyway.
  }
}

function addCopyButtons() {
  if (!navigator.clipboard) return;
  for (const box of document.querySelectorAll(".code")) {
    const button = document.createElement("button");
    button.type = "button";
    button.className = "copy";
    button.textContent = "Copy";
    button.addEventListener("click", async () => {
      try {
        await navigator.clipboard.writeText(box.querySelector("pre").textContent.trimEnd() + "\n");
        button.textContent = "Copied";
      } catch {
        button.textContent = "Press Ctrl+C";
        getSelection().selectAllChildren(box.querySelector("code"));
      }
      setTimeout(() => (button.textContent = "Copy"), 2000);
    });
    box.append(button);
  }
}

/** Kroma's own pictures of the counter, from Count: 0 to this one. */
const LAST_COUNT = 9;

function startCounter(counter) {
  const button = counter.querySelector("button");
  const pictures = counter.querySelectorAll("img, source");
  const note = document.querySelector("#counter-note");
  const said = document.querySelector("#counter-said");
  const lines = [...document.querySelectorAll("#counter-code .line")];
  const ran = lines.filter((line) => /clicked|\+= 1/.test(line.textContent));
  let count = 0;
  let over = false;

  const named = (text) =>
    text.replace(/counter-\d(-over)?-/g, `counter-${count}${over ? "-over" : ""}-`);
  const show = () => {
    for (const picture of pictures) {
      picture.srcset = named(picture.srcset);
      if (picture.src) picture.src = named(picture.src);
    }
  };
  const hover = (now) => () => {
    over = now;
    show();
  };

  button.hidden = false;
  button.addEventListener("pointerenter", hover(true));
  button.addEventListener("pointerleave", hover(false));
  button.addEventListener("click", () => {
    if (count === LAST_COUNT) return;
    count += 1;
    show();
    said.textContent = `Count: ${count}`;
    for (const line of ran) {
      line.classList.remove("ran");
      void line.offsetWidth; // Without a new layout here, the glow would not start again.
      line.classList.add("ran");
    }
    if (count === LAST_COUNT) {
      button.setAttribute("aria-disabled", "true");
      note.textContent = "Nine is as far as the pictures go. The real program counts on.";
    }
  });
}

/* The shape of the wheel, as in site/lessons/examples/wheel.rs. */
const WHEEL = { size: 688, hues: 24, rings: 5, hole: 104, ring: 42, push: 10 };

function startWheel(wheel) {
  const picture = wheel.querySelector("img");
  const [slice, disk] = ["path", "circle"].map((name) => wheel.querySelector(`svg ${name}`));
  const label = wheel.querySelector("svg text");
  const [hue, shade] = wheel.querySelectorAll("input");
  const line = document.querySelector("#pick-line");
  const middle = WHEEL.size / 2;
  const each = 360 / WHEEL.hues;
  let pixels = null;

  const at = (distance, degrees) => {
    const angle = (degrees * Math.PI) / 180;
    return [middle + Math.cos(angle) * distance, middle + Math.sin(angle) * distance];
  };

  /** The color is read from Kroma's picture, so this script needs no list of its own. */
  const colorAt = (x, y) => {
    if (!pixels) {
      const canvas = document.createElement("canvas");
      canvas.width = canvas.height = WHEEL.size;
      pixels = canvas.getContext("2d", { willReadFrequently: true });
      pixels.drawImage(picture, 0, 0, WHEEL.size, WHEEL.size);
    }
    const [red, green, blue] = pixels.getImageData(x, y, 1, 1).data;
    return `#${[red, green, blue].map((part) => part.toString(16).padStart(2, "0")).join("")}`;
  };

  const pick = () => {
    if (!picture.complete || !picture.naturalWidth) return;
    const [column, ring] = [Number(hue.value), Number(shade.value)];
    const from = column * each;
    const [inner, outer] = [ring, ring + 1].map((step) => WHEEL.hole + WHEEL.ring * step);
    const color = colorAt(...at((inner + outer) / 2, from + each / 2));
    const [a, b, c, d] = [
      at(inner + 1.5, from + 0.5),
      at(outer - 1.5, from + 0.5),
      at(outer - 1.5, from + each - 0.5),
      at(inner + 1.5, from + each - 0.5),
    ];
    slice.setAttribute(
      "d",
      `M${a}L${b}A${outer} ${outer} 0 0 1 ${c}L${d}A${inner} ${inner} 0 0 0 ${a}Z`,
    );
    const [right, down] = at(WHEEL.push, from + each / 2).map((place) => place - middle);
    slice.setAttribute("transform", `translate(${right} ${down})`);
    slice.setAttribute("fill", color);
    disk.setAttribute("fill", color);
    label.setAttribute("fill", readableOn(color));
    label.textContent = color;
    for (const input of [hue, shade]) input.setAttribute("aria-valuetext", color);
    line.hidden = false;
    line.querySelector("code").textContent = `theme.accent(rgb(0x${color.slice(1)}))`;
    wear(color);
    remember(color);
  };

  wheel.classList.add("live");
  for (const extra of document.querySelectorAll(".unseen[hidden], .live-only")) extra.hidden = false;
  for (const input of [hue, shade]) input.addEventListener("input", pick);
  wheel.addEventListener("click", (event) => {
    if (event.target instanceof HTMLInputElement) return;
    const box = picture.getBoundingClientRect();
    const scale = WHEEL.size / box.width;
    const [x, y] = [
      (event.clientX - box.left) * scale - middle,
      (event.clientY - box.top) * scale - middle,
    ];
    const ring = Math.floor((Math.hypot(x, y) - WHEEL.hole) / WHEEL.ring);
    if (ring < 0 || ring >= WHEEL.rings) return;
    const degrees = ((Math.atan2(y, x) * 180) / Math.PI + 360) % 360;
    hue.value = Math.floor(degrees / each);
    shade.value = ring;
    pick();
  });
}

const color = remembered();
if (color) wear(color);

document.addEventListener("DOMContentLoaded", () => {
  addCopyButtons();
  const [counter, wheel] = [".counter", ".wheel"].map((name) => document.querySelector(name));
  if (counter) startCounter(counter);
  if (wheel) startWheel(wheel);
});
