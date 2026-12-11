// Marco YouTube Bridge v1.2.0 — Direct localhost long-poll to Marco Companion (127.0.0.1:47291)
// Skips Next/Prev on your playing YouTube tab 100% silently in the background (zero focus steal!).

let polling = false;

function triggerYouTubeAction(action) {
  const isShorts = location.pathname.startsWith("/shorts");
  if (isShorts) {
    const sel =
      action === "next"
        ? '#navigation-button-down button, button[aria-label="Next video"]'
        : '#navigation-button-up button, button[aria-label="Previous video"]';
    const btn = document.querySelector(sel);
    if (btn && btn instanceof HTMLElement) {
      btn.click();
      return;
    }
  }

  if (action === "next") {
    const nextBtn = document.querySelector(".ytp-next-button");
    if (nextBtn && nextBtn instanceof HTMLElement) {
      nextBtn.click();
      return;
    }
    const video = document.querySelector("video");
    if (video && Number.isFinite(video.duration) && video.duration > 1) {
      video.currentTime = Math.max(0, video.duration - 0.2);
    }
  } else if (action === "prev") {
    const prevBtn = document.querySelector(".ytp-prev-button");
    if (
      prevBtn &&
      prevBtn instanceof HTMLElement &&
      prevBtn.getAttribute("aria-disabled") !== "true"
    ) {
      prevBtn.click();
      return;
    }
    if (window.history.length > 1) {
      window.history.back();
      return;
    }
    const video = document.querySelector("video");
    if (video) {
      video.currentTime = 0;
    }
  }
}

async function handleAction(action) {
  try {
    const tabs = await chrome.tabs.query({
      url: ["https://www.youtube.com/*", "https://music.youtube.com/*"],
    });
    if (!tabs || tabs.length === 0) return;

    // Pick the exact tab playing audio first; otherwise pick a /watch or /shorts tab
    const target =
      tabs.find((t) => t.audible) ||
      tabs.find((t) => t.url && (t.url.includes("/watch") || t.url.includes("/shorts"))) ||
      tabs[0];

    if (!target || target.id === undefined) return;

    await chrome.scripting.executeScript({
      target: { tabId: target.id },
      world: "MAIN",
      func: triggerYouTubeAction,
      args: [action],
    });
  } catch (_) {
    // Tab may have just closed or navigated
  }
}

async function pollLoop() {
  if (polling) return;
  polling = true;
  try {
    while (true) {
      try {
        const res = await fetch("http://127.0.0.1:47291/poll", { cache: "no-store" });
        if (res.ok) {
          const data = await res.json();
          if (data && (data.action === "next" || data.action === "prev")) {
            await handleAction(data.action);
          }
          continue;
        }
      } catch (_) {
        // Marco Companion not open yet — retry quietly every 2.5s
      }
      await new Promise((r) => setTimeout(r, 2500));
    }
  } finally {
    polling = false;
  }
}

chrome.runtime.onInstalled.addListener(() => {
  chrome.alarms.create("marco-keepalive", { periodInMinutes: 0.4 });
  pollLoop();
});

chrome.runtime.onStartup.addListener(() => {
  chrome.alarms.create("marco-keepalive", { periodInMinutes: 0.4 });
  pollLoop();
});

chrome.alarms.onAlarm.addListener((alarm) => {
  if (alarm.name === "marco-keepalive") {
    pollLoop();
  }
});

chrome.alarms.create("marco-keepalive", { periodInMinutes: 0.4 });
pollLoop();
