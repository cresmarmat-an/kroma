/*
    Runs Kroma's own `Path::cut` on the panels of a page, from the module that `site/live` becomes.
    Whatever is marked with `data-on` makes the panels beside it give way, which are marked with
    `data-panel`. Without this file, a plain ring around each thing keeps its distance.
*/
"use strict";

/* The numbers that each step of an outline starts with, as in site/live/src/lib.rs. */
const LETTERS = ["M", "L", "Q", "C", "Z"];
const NUMBERS = [2, 2, 4, 6, 0];

/** How far a corner is round, in pixels. */
function roundness(style, box) {
  const radius = style.borderTopLeftRadius;
  const size = parseFloat(radius);
  const shorter = Math.min(box.width, box.height);
  return Math.min(radius.endsWith("%") ? (shorter * size) / 100 : size, shorter / 2);
}

/** Where everything is on the screen, looked up only once for all panels. */
function measure(elements) {
  return elements
    .map((element) => {
      const [box, style] = [element.getBoundingClientRect(), getComputedStyle(element)];
      const [gap, lip] = ["--gap", "--lip"].map((name) => parseFloat(style.getPropertyValue(name)));
      return { element, box, round: roundness(style, box), gap, lip };
    })
    .filter(({ box }) => box.width > 0 && box.height > 0);
}

/** The menu has no panels beside it in the page's code, so it belongs to whichever it lies on. */
function isBeside(panel, thing) {
  const { parentElement } = thing.element;
  if (parentElement.querySelector("[data-panel]")) return parentElement.contains(panel.element);
  return isNear(panel, { ...thing, gap: 0, lip: 0 });
}

function isNear({ box }, { box: other, gap, lip }) {
  const reach = gap + lip;
  return (
    other.left - reach < box.right &&
    other.right + reach > box.left &&
    other.top - reach < box.bottom &&
    other.bottom + reach > box.top
  );
}

/** The outline that the module holds, as the text of an SVG path. */
function written(kroma) {
  const length = kroma.finish();
  const outline = new Float32Array(kroma.memory.buffer, kroma.outline(), length);
  let text = "";
  for (let at = 0; at < outline.length; ) {
    const step = outline[at];
    const points = outline.subarray(at + 1, at + 1 + NUMBERS[step]);
    text += LETTERS[step] + Array.from(points, (number) => number.toFixed(2)).join(" ");
    at += 1 + NUMBERS[step];
  }
  return text;
}

function cut(kroma, panels, things) {
  const measured = measure(things);
  for (const panel of measure(panels)) {
    const near = measured.filter((thing) => isBeside(panel, thing) && isNear(panel, thing));
    if (near.length === 0) {
      panel.element.style.clipPath = "";
      continue;
    }
    kroma.start(panel.box.width, panel.box.height, panel.round);
    for (const { box, round, gap, lip } of near) {
      const [x, y] = [box.left - panel.box.left, box.top - panel.box.top];
      kroma.make_way(x, y, box.width, box.height, round, gap, lip);
    }
    panel.element.style.clipPath = `path("${written(kroma)}")`;
  }
}

/** The pull towards its place that a button feels once it is let go, and what slows it down. */
const PULL = 260;
const DRAG = 24;
/** Closer than this to its place, in pixels, and as slow, it has arrived. */
const ARRIVED = 0.3;
/** The longest step in time, in seconds, for when the browser was busy. */
const LONGEST = 1 / 30;
/** How far one press of an arrow key goes, in pixels. */
const NUDGE = 20;
const KEYS = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] };

/** A button that can be dragged over a group of panels, and glides back when it is let go. */
function startMover(mover, recut) {
  const calm = matchMedia("(prefers-reduced-motion: reduce)");
  let place = [0, 0];
  let speed = [0, 0];
  let held = null;
  let frame = 0;

  const put = (next) => {
    place = next;
    mover.style.setProperty("--across", `${place[0]}px`);
    mover.style.setProperty("--down", `${place[1]}px`);
    recut();
  };
  /** The nearest place to a wanted one that is still over the panels. */
  const inside = ([across, down]) => {
    const [area, home] = [mover.offsetParent, mover];
    const within = (wanted, start, size, whole) =>
      Math.min(Math.max(wanted, -start), whole - size - start);
    return [
      within(across, home.offsetLeft, home.offsetWidth, area.clientWidth),
      within(down, home.offsetTop, home.offsetHeight, area.clientHeight),
    ];
  };
  const stop = () => {
    cancelAnimationFrame(frame);
    speed = [0, 0];
  };
  const goHome = () => {
    stop();
    if (calm.matches) {
      put([0, 0]);
      return;
    }
    let before = performance.now();
    const step = (now) => {
      const time = Math.min(Math.max(now - before, 0) / 1000, LONGEST);
      before = now;
      speed = speed.map((value, side) => value - (PULL * place[side] + DRAG * value) * time);
      const next = place.map((value, side) => value + speed[side] * time);
      const isThere = [...next, ...speed].every((value) => Math.abs(value) < ARRIVED);
      put(isThere ? [0, 0] : next);
      if (!isThere) frame = requestAnimationFrame(step);
    };
    frame = requestAnimationFrame(step);
  };
  const letGo = () => {
    if (!held) return;
    held = null;
    goHome();
  };

  mover.hidden = false;
  mover.addEventListener("pointerdown", (event) => {
    stop();
    mover.setPointerCapture(event.pointerId);
    held = [event.clientX - place[0], event.clientY - place[1]];
  });
  mover.addEventListener("pointermove", (event) => {
    if (held) put(inside([event.clientX - held[0], event.clientY - held[1]]));
  });
  mover.addEventListener("pointerup", letGo);
  mover.addEventListener("pointercancel", letGo);
  mover.addEventListener("blur", goHome);
  mover.addEventListener("keydown", (event) => {
    const way = KEYS[event.key];
    if (way) {
      event.preventDefault();
      stop();
      put(inside(place.map((value, side) => value + way[side] * NUDGE)));
    } else if (event.key === "Escape") {
      goHome();
    }
  });
}

async function start() {
  const { instance } = await WebAssembly.instantiateStreaming(fetch("live.wasm"));
  const kroma = instance.exports;
  const [panels, things] = ["[data-panel]", "[data-on]"].map((name) => [
    ...document.querySelectorAll(name),
  ]);
  const mover = document.querySelector(".mover");
  if (mover) {
    const group = mover.parentElement;
    const [over, on] = [panels, things].map((all) => all.filter((one) => group.contains(one)));
    const menu = document.querySelectorAll(".top [data-on]");
    startMover(mover, () => cut(kroma, over, [...on, ...menu]));
    document.querySelector("#mover-note").hidden = false;
  }

  const root = document.documentElement;
  let isWaiting = false;
  const recut = () => {
    if (isWaiting) return;
    isWaiting = true;
    requestAnimationFrame(() => {
      isWaiting = false;
      cut(kroma, panels, things);
      root.classList.add("cut");
    });
  };
  const watch = new ResizeObserver(recut);
  for (const element of [...panels, ...things]) watch.observe(element);
  // A letter of another font can move a thing without changing its size.
  document.fonts.ready.then(recut);
}

start();
