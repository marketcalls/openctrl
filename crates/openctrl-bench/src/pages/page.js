// Tells the runner what a person can see now.
"use strict";
const run = document.body.dataset.run;

function tell(what, value) {
  const body = new URLSearchParams({ run, what, value });
  fetch("/report", { method: "POST", keepalive: true, body });
}

function shown() {
  if (document.visibilityState === "visible") tell("loaded", location.pathname);
}
addEventListener("pageshow", () => {
  shown();
  document.addEventListener("visibilitychange", shown);
});

let waiting = false;
addEventListener("scroll", () => {
  if (waiting) return;
  waiting = true;
  setTimeout(() => {
    waiting = false;
    tell("scrolled", Math.round(scrollY));
  }, 30);
});
