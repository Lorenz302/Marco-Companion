// Marco YouTube Bridge v1.1 (MAIN world) — locks nexttrack & previoustrack in
// Windows Media Session so Next/Prev work 100% silently even on background tabs!
(() => {
  function goNext() {
    const btn = document.querySelector(".ytp-next-button");
    if (btn && btn instanceof HTMLElement) {
      btn.click();
      return;
    }
    const video = document.querySelector("video");
    if (video && Number.isFinite(video.duration) && video.duration > 1) {
      video.currentTime = Math.max(0, video.duration - 0.25);
    }
  }

  function goPrev() {
    const btn = document.querySelector(".ytp-prev-button");
    if (
      btn &&
      btn instanceof HTMLElement &&
      btn.getAttribute("aria-disabled") !== "true"
    ) {
      btn.click();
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

  // Intercept MediaSession.prototype.setActionHandler BEFORE YouTube's player
  // loads so YouTube can NEVER clear nexttrack/previoustrack back to null!
  if (typeof MediaSession !== "undefined" && MediaSession.prototype?.setActionHandler) {
    const origSet = MediaSession.prototype.setActionHandler;
    MediaSession.prototype.setActionHandler = function (action, handler) {
      if (action === "nexttrack" && !handler) {
        return origSet.call(this, "nexttrack", goNext);
      }
      if (action === "previoustrack" && !handler) {
        return origSet.call(this, "previoustrack", goPrev);
      }
      return origSet.call(this, action, handler);
    };

    const forceRegister = () => {
      if (!("mediaSession" in navigator)) return;
      try {
        origSet.call(navigator.mediaSession, "nexttrack", goNext);
        origSet.call(navigator.mediaSession, "previoustrack", goPrev);
      } catch (_) {}
    };

    forceRegister();
    window.addEventListener("yt-navigate-finish", forceRegister);
    document.addEventListener("playing", forceRegister, true);
    document.addEventListener("DOMContentLoaded", forceRegister);
    setInterval(forceRegister, 2000);
  }
})();
