/*
    Everything here is extra: without it, every page still shows all of its content. It remembers
    the color picked on the home page, adds buttons that copy code, plays the film in its place,
    and makes the two pictures on the home page react.
*/
"use strict";

const PICKED = "kroma-accent";

/** What the WCAG accessibility rules ask of lines that mean something. */
const LINE_CONTRAST = 3;
/** From here on, a color can move toward its text under the mouse and still be readable. */
const AMPLE_CONTRAST = 10;

/** The red, green and blue of a color such as #7c8cff, each from 0 to 255. */
function partsOf(color) {
  return [1, 3, 5].map((at) => parseInt(color.slice(at, at + 2), 16));
}

function hexOf(parts) {
  return `#${parts.map((part) => Math.round(part).toString(16).padStart(2, "0")).join("")}`;
}

function luminance(color) {
  const [red, green, blue] = partsOf(color).map((part) => {
    const share = part / 255;
    return share <= 0.04045 ? share / 12.92 : ((share + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * red + 0.7152 * green + 0.0722 * blue;
}

function contrast(one, other) {
  const [low, high] = [luminance(one), luminance(other)].sort((a, b) => a - b);
  return (high + 0.05) / (low + 0.05);
}

/** Black or white, whichever is easier to read on a color. */
function readableOn(color) {
  return contrast(color, "#000000") > contrast(color, "#ffffff") ? "#000000" : "#ffffff";
}

/** The color itself, or as little darker or lighter as it takes to see a line of it. */
function lineOn(ground, color) {
  const goal = partsOf(readableOn(ground));
  const parts = partsOf(color);
  for (let step = 0; step <= 20; step += 1) {
    const mixed = hexOf(parts.map((part, index) => part + ((goal[index] - part) * step) / 20));
    if (contrast(mixed, ground) >= LINE_CONTRAST) return mixed;
  }
  return hexOf(goal);
}

function wear(color) {
  const { style } = document.documentElement;
  style.setProperty("--accent", color);
  const [on, off] = [readableOn(color), readableOn(readableOn(color))];
  style.setProperty("--on-accent", on);
  style.setProperty("--shade", contrast(color, on) > AMPLE_CONTRAST ? on : off);
  const used = getComputedStyle(document.documentElement);
  for (const theme of ["light", "dark"]) {
    const ground = used.getPropertyValue(`--${theme}-ground`).trim();
    style.setProperty(`--line-on-${theme}`, lineOn(ground, color));
  }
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
  for (const box of document.querySelectorAll(".code, .add")) {
    const button = document.createElement("button");
    button.type = "button";
    button.className = "copy";
    button.dataset.on = "";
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

/** Plays the film where its picture was. Without this, the link opens the film by itself. */
function startFilm(film) {
  const link = film.querySelector(".play");
  const screen = film.querySelector(".screen");
  link.addEventListener("click", (event) => {
    if (event.ctrlKey || event.metaKey || event.shiftKey) return;
    event.preventDefault();
    const picture = screen.querySelector("img");
    const video = document.createElement("video");
    Object.assign(video, {
      src: link.href,
      poster: picture.currentSrc,
      width: picture.width,
      height: picture.height,
      controls: true,
      loop: true,
      muted: true,
      playsInline: true,
      autoplay: true,
    });
    video.setAttribute("aria-label", picture.alt);
    screen.replaceChildren(video);
    link.hidden = true;
    video.focus();
  });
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
  let state = "";

  const named = (text) =>
    text.replace(/counter-\d(-over|-down)?-/g, `counter-${count}${state}-`);
  const show = () => {
    for (const picture of pictures) {
      picture.srcset = named(picture.srcset);
      if (picture.src) picture.src = named(picture.src);
    }
  };
  const turn = (now) => () => {
    state = now;
    show();
  };

  button.hidden = false;
  button.addEventListener("pointerenter", turn("-over"));
  button.addEventListener("pointerdown", turn("-down"));
  button.addEventListener("pointerup", turn("-over"));
  button.addEventListener("pointerleave", turn(""));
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
const WHEEL = { size: 688, hues: 24, rings: 5, hole: 104, ring: 42, gap: 1.5, degreesGap: 0.5 };
/** How far inside a picked color its line runs. */
const INSIDE = 5;

function startWheel(wheel) {
  const picture = wheel.querySelector("img");
  const [near, outline, disk] = wheel.querySelectorAll("svg path, svg circle");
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
    return hexOf([...pixels.getImageData(x, y, 1, 1).data.slice(0, 3)]);
  };

  const isLoaded = () => picture.complete && picture.naturalWidth > 0;
  const colorOf = (column, ring) =>
    colorAt(...at(WHEEL.hole + WHEEL.ring * (ring + 0.5), each * (column + 0.5)));

  /** Draws a line just inside the edges of a color. */
  const drawLine = (path, column, ring) => {
    const from = column * each;
    const start = WHEEL.hole + WHEEL.ring * ring;
    const [inner, outer] = [start + WHEEL.gap + INSIDE, start + WHEEL.ring - WHEEL.gap - INSIDE];
    // The same distance from every edge takes more degrees near the middle than further out.
    const ends = (radius) => {
      const space = WHEEL.degreesGap + (Math.asin(INSIDE / radius) * 180) / Math.PI;
      return [at(radius, from + space), at(radius, from + each - space)];
    };
    const [[a, d], [b, c]] = [ends(inner), ends(outer)];
    path.setAttribute(
      "d",
      `M${a}L${b}A${outer} ${outer} 0 0 1 ${c}L${d}A${inner} ${inner} 0 0 0 ${a}Z`,
    );
    path.setAttribute("stroke", readableOn(colorOf(column, ring)));
  };

  const pick = () => {
    if (!isLoaded()) return;
    const [column, ring] = [Number(hue.value), Number(shade.value)];
    const color = colorOf(column, ring);
    drawLine(outline, column, ring);
    near.removeAttribute("d");
    disk.setAttribute("fill", color);
    label.setAttribute("fill", readableOn(color));
    label.textContent = color;
    for (const input of [hue, shade]) input.setAttribute("aria-valuetext", color);
    line.classList.remove("waiting");
    line.querySelector("code").textContent = `theme.accent(rgb(0x${color.slice(1)}))`;
    wear(color);
    remember(color);
  };

  /** Shows the color that was picked on an earlier visit. */
  const pickAgain = () => {
    const earlier = remembered();
    for (let place = 0; earlier && place < WHEEL.hues * WHEEL.rings; place += 1) {
      const [column, ring] = [place % WHEEL.hues, Math.floor(place / WHEEL.hues)];
      if (colorOf(column, ring) === earlier) {
        [hue.value, shade.value] = [column, ring];
        pick();
        return;
      }
    }
  };

  /** The color under the mouse or finger, as its column and ring. */
  const colorUnder = (event) => {
    const box = picture.getBoundingClientRect();
    const scale = WHEEL.size / box.width;
    const [x, y] = [
      (event.clientX - box.left) * scale - middle,
      (event.clientY - box.top) * scale - middle,
    ];
    const ring = Math.floor((Math.hypot(x, y) - WHEEL.hole) / WHEEL.ring);
    if (ring < 0 || ring >= WHEEL.rings) return null;
    const degrees = ((Math.atan2(y, x) * 180) / Math.PI + 360) % 360;
    return [Math.floor(degrees / each), ring];
  };

  /** As in the program, the line is there but faint under the mouse. */
  const hover = (event) => {
    const under = event.pointerType === "mouse" && isLoaded() ? colorUnder(event) : null;
    wheel.classList.toggle("on-color", under !== null);
    const isPicked = outline.hasAttribute("d") && `${under}` === `${[hue.value, shade.value]}`;
    if (under && !isPicked) drawLine(near, ...under);
    else near.removeAttribute("d");
  };

  if (isLoaded()) pickAgain();
  else picture.addEventListener("load", pickAgain, { once: true });
  for (const extra of document.querySelectorAll(".unseen[hidden], .live-only")) extra.hidden = false;
  for (const input of [hue, shade]) input.addEventListener("input", pick);
  wheel.addEventListener("pointermove", hover);
  wheel.addEventListener("pointerleave", () => near.removeAttribute("d"));
  wheel.addEventListener("click", (event) => {
    if (event.target instanceof HTMLInputElement) return;
    const under = colorUnder(event);
    if (!under) return;
    [hue.value, shade.value] = under;
    pick();
  });
}

const color = remembered();
if (color) wear(color);

document.addEventListener("DOMContentLoaded", () => {
  addCopyButtons();
  const [film, counter, wheel] = [".film", ".counter", ".wheel"].map((name) =>
    document.querySelector(name),
  );
  if (film) startFilm(film);
  if (counter) startCounter(counter);
  if (wheel) startWheel(wheel);
});
