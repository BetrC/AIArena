import { useEffect, useRef } from 'react';
import { drawShipBody } from '../renderer';
import { BotShape } from '../types';

interface Props {
  name: string;
  color: string;
  shape: BotShape;
}

export function BotPreview({ name, color, shape }: Props) {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const ctx = canvas.getContext('2d');
    if (!ctx) return;

    let rafId = 0;
    const draw = (now: number) => {
      const w = canvas.width;
      const h = canvas.height;
      const cx = w * 0.5;
      const cy = h * 0.44;
      const angle = now * 0.0014;
      const pulse = 1 + Math.sin(now * 0.005) * 0.04;
      const r = 24 * pulse;

      ctx.clearRect(0, 0, w, h);

      ctx.strokeStyle = 'rgba(56, 189, 248, 0.1)';
      ctx.lineWidth = 1;
      for (let x = 20; x < w; x += 28) {
        ctx.beginPath();
        ctx.moveTo(x, 0);
        ctx.lineTo(x, h);
        ctx.stroke();
      }
      for (let y = 16; y < h; y += 28) {
        ctx.beginPath();
        ctx.moveTo(0, y);
        ctx.lineTo(w, y);
        ctx.stroke();
      }

      const aura = ctx.createRadialGradient(cx, cy, 4, cx, cy, 56);
      aura.addColorStop(0, `${color}55`);
      aura.addColorStop(1, `${color}00`);
      ctx.fillStyle = aura;
      ctx.beginPath();
      ctx.arc(cx, cy, 56, 0, Math.PI * 2);
      ctx.fill();

      drawShipBody(ctx, cx, cy, r, angle, color, shape, false, true, now);

      ctx.save();
      ctx.textAlign = 'center';
      ctx.font = '600 13px "Inter", "PingFang SC", sans-serif';
      ctx.fillStyle = '#f8fafc';
      ctx.fillText(name.trim() || '未命名 AI', cx, h - 13);
      ctx.restore();

      rafId = requestAnimationFrame(draw);
    };

    rafId = requestAnimationFrame(draw);
    return () => cancelAnimationFrame(rafId);
  }, [name, color, shape]);

  return (
    <canvas
      ref={canvasRef}
      width={340}
      height={128}
      className="w-full h-[128px] rounded-xl bg-[#070d1f] border border-sky-400/25"
    />
  );
}
