import { useEffect, useRef } from "react";

interface MarcoFaceCanvasProps {
  pose: number;
  connected: boolean;
  onBoop?: () => void;
}

const POSE_NAMES: Record<number, string> = {
  0: "Sleeping",
  1: "Sweating",
  2: "Vibing",
  3: "RAGE!!",
  4: "Sleepy Stir",
  5: "Chilling",
  6: "Blink",
  7: "Happy ^ ^",
  8: "UwU",
  9: "OwO",
  10: "Starry-Eyed",
  11: "Hearts",
  12: "Wink",
  13: "Wink",
  14: "Looking Left",
  15: "Looking Right",
  16: "Daydreaming",
  17: "Thinking",
  18: "Yawning",
  19: "Smug",
  20: "Sus",
  21: "Dizzy",
  22: "Shocked!",
  23: "Blep :P",
  24: "Cool Shades",
  25: "Cat Mode :3",
  26: "Pouty",
  27: "Glitch",
};

function roundRect(
  ctx: CanvasRenderingContext2D,
  x: number,
  y: number,
  w: number,
  h: number,
  r: number,
) {
  const rad = Math.min(r, w / 2, h / 2);
  ctx.beginPath();
  ctx.moveTo(x + rad, y);
  ctx.arcTo(x + w, y, x + w, y + h, rad);
  ctx.arcTo(x + w, y + h, x, y + h, rad);
  ctx.arcTo(x, y + h, x, y, rad);
  ctx.arcTo(x, y, x + w, y, rad);
  ctx.closePath();
  ctx.fill();
}

function drawHeart(ctx: CanvasRenderingContext2D, cx: number, cy: number, s: number, color: string) {
  ctx.fillStyle = color;
  ctx.beginPath();
  ctx.arc(cx - s * 0.5, cy - s * 0.2, s * 0.55, 0, Math.PI * 2);
  ctx.arc(cx + s * 0.5, cy - s * 0.2, s * 0.55, 0, Math.PI * 2);
  ctx.fill();
  ctx.beginPath();
  ctx.moveTo(cx - s * 1.05, cy);
  ctx.lineTo(cx + s * 1.05, cy);
  ctx.lineTo(cx, cy + s * 1.25);
  ctx.closePath();
  ctx.fill();
}

function drawStar4(ctx: CanvasRenderingContext2D, cx: number, cy: number, r: number, color: string) {
  ctx.fillStyle = color;
  ctx.beginPath();
  ctx.moveTo(cx, cy - r);
  ctx.lineTo(cx + r * 0.28, cy - r * 0.28);
  ctx.lineTo(cx + r, cy);
  ctx.lineTo(cx + r * 0.28, cy + r * 0.28);
  ctx.lineTo(cx, cy + r);
  ctx.lineTo(cx - r * 0.28, cy + r * 0.28);
  ctx.lineTo(cx - r, cy);
  ctx.lineTo(cx - r * 0.28, cy - r * 0.28);
  ctx.closePath();
  ctx.fill();
}

function drawBlush(ctx: CanvasRenderingContext2D, lx: number, rx: number, y: number) {
  ctx.fillStyle = "rgba(244, 114, 182, 0.35)";
  ctx.beginPath();
  ctx.ellipse(lx - 14, y, 16, 7, 0, 0, Math.PI * 2);
  ctx.fill();
  ctx.beginPath();
  ctx.ellipse(rx + 14, y, 16, 7, 0, 0, Math.PI * 2);
  ctx.fill();
}

function drawCatMouth(ctx: CanvasRenderingContext2D, mx: number, my: number, color: string) {
  ctx.strokeStyle = color;
  ctx.lineWidth = 4;
  ctx.lineCap = "round";
  ctx.beginPath();
  ctx.arc(mx - 8, my - 2, 8, 0.15 * Math.PI, 0.9 * Math.PI);
  ctx.stroke();
  ctx.beginPath();
  ctx.arc(mx + 8, my - 2, 8, 0.1 * Math.PI, 0.85 * Math.PI);
  ctx.stroke();
}

function drawAngerPop(ctx: CanvasRenderingContext2D, x: number, y: number, r: number, color: string) {
  ctx.strokeStyle = color;
  ctx.lineWidth = 3.5;
  ctx.lineCap = "round";
  const s = 9 + r;
  ctx.beginPath();
  ctx.moveTo(x - s, y - 3); ctx.lineTo(x - 3, y - 3); ctx.lineTo(x - 3, y - s);
  ctx.moveTo(x + s, y - 3); ctx.lineTo(x + 3, y - 3); ctx.lineTo(x + 3, y - s);
  ctx.moveTo(x - s, y + 3); ctx.lineTo(x - 3, y + 3); ctx.lineTo(x - 3, y + s);
  ctx.moveTo(x + s, y + 3); ctx.lineTo(x + 3, y + 3); ctx.lineTo(x + 3, y + s);
  ctx.stroke();
}

export function MarcoFaceCanvas({ pose, connected, onBoop }: MarcoFaceCanvasProps) {
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const poseRef = useRef(pose);
  const connRef = useRef(connected);
  poseRef.current = pose;
  connRef.current = connected;

  useEffect(() => {
    let raf = 0;
    const render = (now: number) => {
      const canvas = canvasRef.current;
      if (!canvas) return;
      const ctx = canvas.getContext("2d");
      if (!ctx) return;

      const styles = getComputedStyle(document.documentElement);
      const accent = styles.getPropertyValue("--color-sky-500").trim() || "#0ea5e9";
      const accentLt = styles.getPropertyValue("--color-sky-400").trim() || "#38bdf8";
      const bg = styles.getPropertyValue("--color-zinc-950").trim() || "#09090b";

      const p = connRef.current ? poseRef.current : (poseRef.current === 4 ? 4 : 0);
      const tick = Math.floor(now / 260);
      const fastTick = Math.floor(now / 95);

      ctx.clearRect(0, 0, 312, 150);
      ctx.fillStyle = bg;
      ctx.fillRect(0, 0, 312, 150);

      const lx = 98;
      const rx = 214;
      const cy = 72;
      const ew = 54;
      const eh = 64;
      const er = 15;
      const mx = 156;
      const my = 116;

      ctx.shadowColor = p === 3 ? "#ef4444" : accent;
      ctx.shadowBlur = p === 0 ? 0 : 14;

      switch (p) {
        case 0: { // POSE_SLEEP
          ctx.fillStyle = "#71717a";
          roundRect(ctx, lx - 24, cy + 2, 48, 8, 4);
          roundRect(ctx, rx - 24, cy + 2, 48, 8, 4);
          ctx.fillStyle = "#52525b";
          roundRect(ctx, mx - 12, my + 2, 24, 5, 3);
          const f = (Math.sin(now / 500) + 1) * 5;
          ctx.shadowBlur = 0;
          ctx.fillStyle = accentLt;
          ctx.font = "bold 18px ui-monospace, monospace";
          ctx.fillText("z", 248, 48 - f);
          ctx.font = "bold 24px ui-monospace, monospace";
          ctx.fillText("Z", 268, 34 - f * 1.2);
          break;
        }
        case 4: { // POSE_SLEEPY_STIR
          ctx.fillStyle = accentLt;
          roundRect(ctx, lx - 22, cy - 6, 44, 16, 7);
          roundRect(ctx, rx - 22, cy - 6, 44, 16, 7);
          ctx.fillStyle = bg;
          ctx.fillRect(lx - 24, cy - 10, 48, 8);
          ctx.fillRect(rx - 24, cy - 10, 48, 8);
          ctx.fillStyle = "#a1a1aa";
          ctx.beginPath();
          ctx.arc(mx, my + 4, 6, 0, Math.PI * 2);
          ctx.fill();
          ctx.shadowBlur = 0;
          ctx.fillStyle = "#a1a1aa";
          ctx.font = "bold 16px ui-monospace, monospace";
          ctx.fillText("z..", 254, 42);
          break;
        }
        case 1: { // POSE_SWEAT
          ctx.fillStyle = "#f59e0b";
          roundRect(ctx, lx - ew / 2, cy - eh / 2 + 8, ew, eh - 12, er);
          roundRect(ctx, rx - ew / 2, cy - eh / 2 + 8, ew, eh - 12, er);
          ctx.fillStyle = bg;
          ctx.fillRect(lx - ew / 2, cy - eh / 2, ew, 14);
          ctx.fillRect(rx - ew / 2, cy - eh / 2, ew, 14);
          ctx.strokeStyle = "#f59e0b";
          ctx.lineWidth = 4;
          ctx.beginPath();
          ctx.moveTo(mx - 18, my + 2);
          ctx.quadraticCurveTo(mx - 6, my - 6, mx, my + 2);
          ctx.quadraticCurveTo(mx + 6, my + 10, mx + 18, my + 2);
          ctx.stroke();
          const drop = ((now / 14) % 28);
          ctx.fillStyle = "#38bdf8";
          ctx.beginPath();
          ctx.arc(266, 38 + drop, 7, 0, Math.PI * 2);
          ctx.moveTo(259, 36 + drop);
          ctx.lineTo(273, 36 + drop);
          ctx.lineTo(266, 22 + drop);
          ctx.fill();
          break;
        }
        case 2: { // POSE_VIBING
          const bob = Math.sin(now / 180) * 4;
          ctx.strokeStyle = accentLt;
          ctx.lineWidth = 7;
          ctx.lineCap = "round";
          ctx.beginPath(); ctx.arc(lx, cy + 8 + bob, 22, Math.PI * 1.12, Math.PI * 1.88); ctx.stroke();
          ctx.beginPath(); ctx.arc(rx, cy + 8 + bob, 22, Math.PI * 1.12, Math.PI * 1.88); ctx.stroke();
          drawBlush(ctx, lx, rx, cy + 22 + bob);
          drawCatMouth(ctx, mx, my + bob, accentLt);
          ctx.shadowBlur = 0;
          ctx.fillStyle = "#34d399";
          ctx.font = "bold 24px sans-serif";
          ctx.fillText("♪", 32, 46 - bob);
          ctx.fillText("♫", 262, 54 + bob);
          break;
        }
        case 3: { // POSE_RAGE
          const sx = (fastTick % 2 === 0) ? -4 : 4;
          const sy = (fastTick % 3 === 0) ? -3 : 3;
          ctx.fillStyle = "#ef4444";
          roundRect(ctx, lx - ew / 2 + sx, cy - eh / 2 + 6 + sy, ew, eh - 12, 10);
          roundRect(ctx, rx - ew / 2 + sx, cy - eh / 2 + 6 + sy, ew, eh - 12, 10);
          ctx.fillStyle = bg;
          ctx.beginPath();
          ctx.moveTo(lx - 32 + sx, cy - 34 + sy);
          ctx.lineTo(lx + 34 + sx, cy - 34 + sy);
          ctx.lineTo(lx + 34 + sx, cy - 2 + sy);
          ctx.fill();
          ctx.beginPath();
          ctx.moveTo(rx + 32 + sx, cy - 34 + sy);
          ctx.lineTo(rx - 34 + sx, cy - 34 + sy);
          ctx.lineTo(rx - 34 + sx, cy - 2 + sy);
          ctx.fill();
          ctx.fillStyle = "#fef08a";
          ctx.beginPath(); ctx.arc(lx + 4 + sx, cy + 6 + sy, 7, 0, Math.PI * 2); ctx.fill();
          ctx.beginPath(); ctx.arc(rx - 4 + sx, cy + 6 + sy, 7, 0, Math.PI * 2); ctx.fill();
          ctx.strokeStyle = "#ef4444";
          ctx.lineWidth = 5;
          ctx.beginPath();
          ctx.moveTo(mx - 22 + sx, my + 4 + sy);
          ctx.lineTo(mx - 10 + sx, my - 4 + sy);
          ctx.lineTo(mx + sx, my + 4 + sy);
          ctx.lineTo(mx + 10 + sx, my - 4 + sy);
          ctx.lineTo(mx + 22 + sx, my + 4 + sy);
          ctx.stroke();
          drawAngerPop(ctx, 276 + sx, 30 + sy, fastTick % 2 * 2, "#ef4444");
          break;
        }
        case 6: { // POSE_BLINK
          ctx.fillStyle = accentLt;
          roundRect(ctx, lx - ew / 2, cy - 4, ew, 8, 4);
          roundRect(ctx, rx - ew / 2, cy - 4, ew, 8, 4);
          roundRect(ctx, mx - 16, my, 32, 6, 3);
          break;
        }
        case 7: { // POSE_HAPPY (^ ^)
          ctx.strokeStyle = accentLt;
          ctx.lineWidth = 7;
          ctx.lineCap = "round";
          ctx.beginPath(); ctx.arc(lx, cy + 10, 22, Math.PI * 1.15, Math.PI * 1.85); ctx.stroke();
          ctx.beginPath(); ctx.arc(rx, cy + 10, 22, Math.PI * 1.15, Math.PI * 1.85); ctx.stroke();
          drawBlush(ctx, lx, rx, cy + 24);
          ctx.beginPath(); ctx.arc(mx, my - 6, 16, 0.12 * Math.PI, 0.88 * Math.PI); ctx.stroke();
          break;
        }
        case 8: { // POSE_UWU
          ctx.strokeStyle = accentLt;
          ctx.lineWidth = 6;
          ctx.lineCap = "round";
          ctx.beginPath(); ctx.arc(lx, cy - 4, 20, 0.15 * Math.PI, 0.85 * Math.PI); ctx.stroke();
          ctx.beginPath(); ctx.arc(rx, cy - 4, 20, 0.15 * Math.PI, 0.85 * Math.PI); ctx.stroke();
          drawBlush(ctx, lx, rx, cy + 24);
          drawCatMouth(ctx, mx, my + 2, accentLt);
          break;
        }
        case 9: { // POSE_OWO
          ctx.fillStyle = accentLt;
          ctx.beginPath(); ctx.arc(lx, cy, 29, 0, Math.PI * 2); ctx.fill();
          ctx.beginPath(); ctx.arc(rx, cy, 29, 0, Math.PI * 2); ctx.fill();
          ctx.shadowBlur = 0;
          ctx.fillStyle = "#ffffff";
          ctx.beginPath(); ctx.arc(lx - 10, cy - 10, 9, 0, Math.PI * 2); ctx.fill();
          ctx.beginPath(); ctx.arc(rx - 10, cy - 10, 9, 0, Math.PI * 2); ctx.fill();
          ctx.beginPath(); ctx.arc(lx + 10, cy + 10, 4, 0, Math.PI * 2); ctx.fill();
          ctx.beginPath(); ctx.arc(rx + 10, cy + 10, 4, 0, Math.PI * 2); ctx.fill();
          drawCatMouth(ctx, mx, my + 4, accentLt);
          break;
        }
        case 10: { // POSE_STARRY
          const pulse = 22 + Math.sin(now / 150) * 4;
          drawStar4(ctx, lx, cy, pulse, "#facc15");
          drawStar4(ctx, rx, cy, pulse, "#facc15");
          drawStar4(ctx, 42, 30, 8, "#ffffff");
          drawStar4(ctx, 272, 34, 9, "#ffffff");
          drawBlush(ctx, lx, rx, cy + 28);
          ctx.strokeStyle = accentLt;
          ctx.lineWidth = 5;
          ctx.beginPath(); ctx.arc(mx, my - 4, 14, 0.1 * Math.PI, 0.9 * Math.PI); ctx.stroke();
          break;
        }
        case 11: { // POSE_HEARTS
          const beat = 16 + Math.sin(now / 170) * 2.5;
          drawHeart(ctx, lx, cy, beat, "#f472b6");
          drawHeart(ctx, rx, cy, beat, "#f472b6");
          const fy = (Math.sin(now / 280) + 1) * 6;
          drawHeart(ctx, 38, 36 - fy, 6, "#fb7185");
          drawHeart(ctx, 272, 32 + fy * 0.6, 7, "#fb7185");
          drawBlush(ctx, lx, rx, cy + 28);
          drawCatMouth(ctx, mx, my + 2, "#f472b6");
          break;
        }
        case 12:
        case 13: { // POSE_WINK_L / POSE_WINK_R
          const leftClosed = p === 12;
          ctx.fillStyle = accentLt;
          ctx.strokeStyle = accentLt;
          ctx.lineWidth = 7;
          ctx.lineCap = "round";
          if (leftClosed) {
            ctx.beginPath(); ctx.moveTo(lx - 20, cy - 10); ctx.lineTo(lx + 18, cy); ctx.lineTo(lx - 20, cy + 12); ctx.stroke();
            roundRect(ctx, rx - ew / 2, cy - eh / 2, ew, eh, er);
            ctx.shadowBlur = 0; ctx.fillStyle = "#fff";
            ctx.beginPath(); ctx.arc(rx - 10, cy - 14, 7, 0, Math.PI * 2); ctx.fill();
          } else {
            roundRect(ctx, lx - ew / 2, cy - eh / 2, ew, eh, er);
            ctx.shadowBlur = 0; ctx.fillStyle = "#fff";
            ctx.beginPath(); ctx.arc(lx - 10, cy - 14, 7, 0, Math.PI * 2); ctx.fill();
            ctx.shadowBlur = 14;
            ctx.beginPath(); ctx.moveTo(rx + 20, cy - 10); ctx.lineTo(rx - 18, cy); ctx.lineTo(rx + 20, cy + 12); ctx.stroke();
          }
          drawBlush(ctx, lx, rx, cy + 26);
          ctx.strokeStyle = accentLt; ctx.lineWidth = 5;
          ctx.beginPath(); ctx.arc(mx, my - 4, 14, 0.15 * Math.PI, 0.85 * Math.PI); ctx.stroke();
          break;
        }
        case 14:
        case 15: { // POSE_LOOK_L / POSE_LOOK_R
          const dx = p === 14 ? -14 : 14;
          ctx.fillStyle = accentLt;
          roundRect(ctx, lx - ew / 2 + dx, cy - eh / 2, ew, eh, er);
          roundRect(ctx, rx - ew / 2 + dx, cy - eh / 2, ew, eh, er);
          ctx.shadowBlur = 0; ctx.fillStyle = "#fff";
          ctx.beginPath(); ctx.arc(lx - 10 + dx, cy - 14, 7, 0, Math.PI * 2); ctx.fill();
          ctx.beginPath(); ctx.arc(rx - 10 + dx, cy - 14, 7, 0, Math.PI * 2); ctx.fill();
          ctx.fillStyle = accent;
          roundRect(ctx, mx - 14 + dx * 0.5, my, 28, 6, 3);
          break;
        }
        case 16: { // POSE_DAYDREAM
          ctx.fillStyle = accentLt;
          roundRect(ctx, lx - ew / 2 + 8, cy - eh / 2 - 8, ew, eh - 4, er);
          roundRect(ctx, rx - ew / 2 + 8, cy - eh / 2 - 8, ew, eh - 4, er);
          ctx.shadowBlur = 0; ctx.fillStyle = "#fff";
          ctx.beginPath(); ctx.arc(lx + 16, cy - 22, 8, 0, Math.PI * 2); ctx.fill();
          ctx.beginPath(); ctx.arc(rx + 16, cy - 22, 8, 0, Math.PI * 2); ctx.fill();
          const b = Math.sin(now / 350) * 4;
          ctx.fillStyle = "rgba(255,255,255,0.6)";
          ctx.beginPath(); ctx.arc(262, 46 + b, 4, 0, Math.PI * 2); ctx.fill();
          ctx.beginPath(); ctx.arc(276, 30 - b, 8, 0, Math.PI * 2); ctx.fill();
          ctx.fillStyle = accent;
          ctx.beginPath(); ctx.arc(mx, my + 2, 6, 0, Math.PI * 2); ctx.fill();
          break;
        }
        case 17: { // POSE_THINKING
          ctx.fillStyle = accentLt;
          roundRect(ctx, lx - ew / 2, cy - eh / 2 + 8, ew, eh - 14, er);
          roundRect(ctx, rx - ew / 2, cy - eh / 2, ew, eh, er);
          ctx.shadowBlur = 0; ctx.fillStyle = "#fff";
          ctx.beginPath(); ctx.arc(lx - 8, cy - 6, 6, 0, Math.PI * 2); ctx.fill();
          ctx.beginPath(); ctx.arc(rx - 8, cy - 14, 7, 0, Math.PI * 2); ctx.fill();
          ctx.fillStyle = accent;
          roundRect(ctx, mx - 12, my + 2, 24, 5, 3);
          const qy = Math.sin(now / 260) * 5;
          ctx.fillStyle = "#facc15";
          ctx.font = "bold 28px sans-serif";
          ctx.fillText("?", 266, 44 + qy);
          break;
        }
        case 18: { // POSE_YAWN
          ctx.fillStyle = accentLt;
          roundRect(ctx, lx - 24, cy - 2, 48, 8, 4);
          roundRect(ctx, rx - 24, cy - 2, 48, 8, 4);
          const r = 13 + Math.sin(now / 260) * 4;
          ctx.fillStyle = "#f472b6";
          ctx.beginPath(); ctx.ellipse(mx, my - 2, r * 0.85, r, 0, 0, Math.PI * 2); ctx.fill();
          break;
        }
        case 19: { // POSE_SMUG
          ctx.fillStyle = accentLt;
          roundRect(ctx, lx - ew / 2, cy - 10, ew, 34, 10);
          roundRect(ctx, rx - ew / 2, cy - 10, ew, 34, 10);
          ctx.shadowBlur = 0; ctx.fillStyle = "#fff";
          ctx.beginPath(); ctx.arc(lx + 8, cy + 2, 5, 0, Math.PI * 2); ctx.fill();
          ctx.beginPath(); ctx.arc(rx + 8, cy + 2, 5, 0, Math.PI * 2); ctx.fill();
          ctx.strokeStyle = accentLt; ctx.lineWidth = 5; ctx.lineCap = "round";
          ctx.beginPath(); ctx.moveTo(mx - 18, my + 4); ctx.quadraticCurveTo(mx + 4, my + 4, mx + 20, my - 6); ctx.stroke();
          break;
        }
        case 20: { // POSE_SUS
          const shift = Math.sin(now / 450) > 0 ? 8 : -8;
          ctx.fillStyle = accentLt;
          roundRect(ctx, lx - ew / 2, cy - 8, ew, 22, 6);
          roundRect(ctx, rx - ew / 2, cy - 8, ew, 22, 6);
          ctx.shadowBlur = 0; ctx.fillStyle = bg;
          ctx.beginPath(); ctx.arc(lx + shift, cy + 3, 7, 0, Math.PI * 2); ctx.fill();
          ctx.beginPath(); ctx.arc(rx + shift, cy + 3, 7, 0, Math.PI * 2); ctx.fill();
          ctx.fillStyle = accent;
          roundRect(ctx, mx - 18, my + 2, 36, 5, 2);
          break;
        }
        case 21: { // POSE_DIZZY
          const rot = now / 220;
          ctx.strokeStyle = accentLt;
          ctx.lineWidth = 4;
          for (const ex of [lx, rx]) {
            ctx.beginPath();
            for (let a = 0; a < Math.PI * 4; a += 0.25) {
              const rr = a * 2.1;
              const px = ex + Math.cos(a + rot) * rr;
              const py = cy + Math.sin(a + rot) * rr;
              if (a === 0) ctx.moveTo(px, py);
              else ctx.lineTo(px, py);
            }
            ctx.stroke();
          }
          ctx.strokeStyle = "#facc15";
          ctx.beginPath();
          ctx.moveTo(mx - 18, my + 2);
          ctx.quadraticCurveTo(mx - 6, my - 6, mx, my + 2);
          ctx.quadraticCurveTo(mx + 6, my + 10, mx + 18, my + 2);
          ctx.stroke();
          break;
        }
        case 22: { // POSE_SHOCKED
          ctx.fillStyle = accentLt;
          ctx.beginPath(); ctx.arc(lx, cy, 30, 0, Math.PI * 2); ctx.fill();
          ctx.beginPath(); ctx.arc(rx, cy, 30, 0, Math.PI * 2); ctx.fill();
          ctx.shadowBlur = 0; ctx.fillStyle = bg;
          ctx.beginPath(); ctx.arc(lx, cy, 8, 0, Math.PI * 2); ctx.fill();
          ctx.beginPath(); ctx.arc(rx, cy, 8, 0, Math.PI * 2); ctx.fill();
          ctx.fillStyle = accentLt;
          ctx.beginPath(); ctx.ellipse(mx, my + 2, 10, 13, 0, 0, Math.PI * 2); ctx.fill();
          ctx.fillStyle = "#facc15";
          ctx.font = "bold 30px sans-serif";
          ctx.fillText("!", 270, 46 + (tick % 2 === 0 ? -3 : 3));
          break;
        }
        case 23: { // POSE_BLEP
          ctx.fillStyle = accentLt;
          roundRect(ctx, lx - ew / 2, cy - eh / 2, ew, eh, er);
          roundRect(ctx, rx - ew / 2, cy - eh / 2, ew, eh, er);
          ctx.shadowBlur = 0; ctx.fillStyle = "#fff";
          ctx.beginPath(); ctx.arc(lx - 10, cy - 14, 7, 0, Math.PI * 2); ctx.fill();
          ctx.beginPath(); ctx.arc(rx - 10, cy - 14, 7, 0, Math.PI * 2); ctx.fill();
          ctx.fillStyle = "#f472b6";
          roundRect(ctx, mx - 10, my - 2, 20, 18, 9);
          ctx.fillStyle = accentLt;
          roundRect(ctx, mx - 18, my - 4, 36, 5, 2);
          break;
        }
        case 24: { // POSE_SHADES
          ctx.fillStyle = accentLt;
          roundRect(ctx, lx - 36, cy - 18, 72, 36, 8);
          roundRect(ctx, rx - 36, cy - 18, 72, 36, 8);
          ctx.fillRect(lx + 34, cy - 12, rx - lx - 68, 10);
          ctx.shadowBlur = 0;
          ctx.fillStyle = "#09090b";
          roundRect(ctx, lx - 30, cy - 12, 60, 24, 5);
          roundRect(ctx, rx - 30, cy - 12, 60, 24, 5);
          const glint = ((now / 18) % 66) - 30;
          ctx.strokeStyle = "rgba(255,255,255,0.85)";
          ctx.lineWidth = 4;
          for (const ex of [lx, rx]) {
            ctx.beginPath();
            ctx.moveTo(ex + glint, cy - 12);
            ctx.lineTo(ex + glint - 10, cy + 12);
            ctx.stroke();
          }
          ctx.fillStyle = accentLt;
          roundRect(ctx, mx - 16, my, 34, 6, 3);
          break;
        }
        case 25: { // POSE_CAT
          const wig = Math.sin(now / 220) * 3;
          ctx.fillStyle = accent;
          ctx.beginPath(); ctx.moveTo(lx - 32, 30); ctx.lineTo(lx + 4, 20); ctx.lineTo(lx - 18, 2 + wig); ctx.fill();
          ctx.beginPath(); ctx.moveTo(rx + 32, 30); ctx.lineTo(rx - 4, 20); ctx.lineTo(rx + 18, 2 + wig); ctx.fill();
          ctx.fillStyle = "#f472b6";
          ctx.beginPath(); ctx.moveTo(lx - 24, 26); ctx.lineTo(lx - 4, 21); ctx.lineTo(lx - 16, 10 + wig); ctx.fill();
          ctx.beginPath(); ctx.moveTo(rx + 24, 26); ctx.lineTo(rx + 4, 21); ctx.lineTo(rx + 16, 10 + wig); ctx.fill();
          ctx.fillStyle = accentLt;
          roundRect(ctx, lx - ew / 2, cy - eh / 2 + 8, ew, eh - 8, er);
          roundRect(ctx, rx - ew / 2, cy - eh / 2 + 8, ew, eh - 8, er);
          ctx.shadowBlur = 0; ctx.fillStyle = "#fff";
          ctx.beginPath(); ctx.arc(lx - 10, cy - 6, 8, 0, Math.PI * 2); ctx.fill();
          ctx.beginPath(); ctx.arc(rx - 10, cy - 6, 8, 0, Math.PI * 2); ctx.fill();
          drawBlush(ctx, lx, rx, cy + 30);
          drawCatMouth(ctx, mx, my + 2, accentLt);
          break;
        }
        case 26: { // POSE_POUTY
          ctx.fillStyle = accentLt;
          roundRect(ctx, lx - ew / 2, cy - eh / 2 + 8, ew, eh - 12, er);
          roundRect(ctx, rx - ew / 2, cy - eh / 2 + 8, ew, eh - 12, er);
          ctx.shadowBlur = 0; ctx.fillStyle = bg;
          ctx.beginPath(); ctx.moveTo(lx - 34, cy - 32); ctx.lineTo(lx + 34, cy - 32); ctx.lineTo(lx + 34, cy - 6); ctx.fill();
          ctx.beginPath(); ctx.moveTo(rx - 34, cy - 32); ctx.lineTo(rx + 34, cy - 32); ctx.lineTo(rx - 34, cy - 6); ctx.fill();
          ctx.strokeStyle = "#f472b6"; ctx.lineWidth = 4;
          ctx.beginPath(); ctx.arc(mx, my + 12, 12, Math.PI * 1.15, Math.PI * 1.85); ctx.stroke();
          drawAngerPop(ctx, 274, 32, tick % 2 * 2, "#ef4444");
          break;
        }
        case 27: { // POSE_GLITCH
          const jx = (fastTick % 2 === 0) ? -6 : 6;
          ctx.fillStyle = "#e879f9";
          roundRect(ctx, lx - ew / 2 + jx, cy - eh / 2, ew, eh, er);
          roundRect(ctx, rx - ew / 2 - jx, cy - eh / 2, ew, eh, er);
          ctx.fillStyle = accentLt;
          roundRect(ctx, lx - ew / 2, cy - eh / 2, ew, eh, er);
          roundRect(ctx, rx - ew / 2, cy - eh / 2, ew, eh, er);
          ctx.shadowBlur = 0; ctx.fillStyle = bg;
          ctx.fillRect(46, cy - 14 + (fastTick % 3) * 12, 220, 7);
          ctx.fillRect(56, cy + 14 - (fastTick % 2) * 8, 200, 5);
          ctx.fillStyle = accentLt;
          roundRect(ctx, mx - 18 + jx, my, 36, 6, 3);
          break;
        }
        case 5:
        default: { // POSE_NEUTRAL
          ctx.fillStyle = accentLt;
          roundRect(ctx, lx - ew / 2, cy - eh / 2, ew, eh, er);
          roundRect(ctx, rx - ew / 2, cy - eh / 2, ew, eh, er);
          ctx.shadowBlur = 0;
          ctx.fillStyle = "rgba(255,255,255,0.85)";
          ctx.beginPath(); ctx.arc(lx - 12, cy - 14, 7, 0, Math.PI * 2); ctx.fill();
          ctx.beginPath(); ctx.arc(rx - 12, cy - 14, 7, 0, Math.PI * 2); ctx.fill();
          ctx.fillStyle = accent;
          roundRect(ctx, mx - 16, my, 32, 6, 3);
          break;
        }
      }

      raf = requestAnimationFrame(render);
    };
    raf = requestAnimationFrame(render);
    return () => cancelAnimationFrame(raf);
  }, []);

  const moodLabel = connected ? (POSE_NAMES[pose] ?? "Chilling") : (pose === 4 ? "5 more mins..." : "Sleeping zZz");

  return (
    <div className="flex flex-col items-center gap-2">
      <button
        type="button"
        onClick={onBoop}
        title="Click to boop Marco!"
        className="rounded-2xl border border-zinc-800 hover:border-sky-500/50 bg-zinc-950 p-3 shadow-inner transition-colors cursor-pointer group"
      >
        <canvas
          ref={canvasRef}
          width={312}
          height={150}
          className="w-[312px] h-[150px] block rounded-xl"
        />
      </button>
      <span className="text-[11px] font-mono text-zinc-500">
        Live Mirror · {moodLabel}
      </span>
    </div>
  );
}
