import { useEffect, useRef } from 'react';
import { WEAPON_META } from '../types';
import { MinimapPulse } from '../renderer';
import { CameraState, WorldSnapshot } from '../types';

interface Props {
  snapshot: WorldSnapshot | null;
  camera: CameraState;
  pulses: MinimapPulse[];
  myBotIds: Set<string>;
  onJump: (worldX: number, worldY: number) => void;
}

const MAP_PX = 168;

export function Minimap({ snapshot, camera, pulses, myBotIds, onJump }: Props) {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas || !snapshot) return;
    const ctx = canvas.getContext('2d');
    if (!ctx) return;

    const scale = MAP_PX / snapshot.arena_size;
    ctx.clearRect(0, 0, MAP_PX, MAP_PX);

    ctx.fillStyle = 'rgba(5, 10, 24, 0.85)';
    ctx.fillRect(0, 0, MAP_PX, MAP_PX);

    // Center high-energy zone
    const cx = (snapshot.center_x ?? snapshot.arena_size * 0.5) * scale;
    const cy = (snapshot.center_y ?? snapshot.arena_size * 0.5) * scale;
    ctx.strokeStyle = 'rgba(250, 204, 21, 0.45)';
    ctx.fillStyle = 'rgba(250, 204, 21, 0.10)';
    ctx.lineWidth = 1;
    ctx.beginPath();
    ctx.arc(cx, cy, snapshot.center_radius * scale, 0, Math.PI * 2);
    ctx.fill();
    ctx.stroke();
    if (snapshot.next_center_x && snapshot.next_center_y) {
      ctx.save();
      ctx.setLineDash([3, 3]);
      ctx.strokeStyle = 'rgba(250, 204, 21, 0.7)';
      ctx.beginPath();
      ctx.arc(snapshot.next_center_x * scale, snapshot.next_center_y * scale, snapshot.center_radius * scale, 0, Math.PI * 2);
      ctx.stroke();
      ctx.restore();
    }

    // Stealth nebulae
    for (const neb of snapshot.nebulae) {
      ctx.fillStyle = 'rgba(168, 85, 247, 0.24)';
      ctx.beginPath();
      ctx.arc(neb.x * scale, neb.y * scale, neb.r * scale, 0, Math.PI * 2);
      ctx.fill();
    }

    // Reflective pillars
    for (const p of snapshot.pillars) {
      ctx.fillStyle = 'rgba(56, 189, 248, 0.65)';
      ctx.beginPath();
      ctx.arc(p.x * scale, p.y * scale, Math.max(2.6, p.r * scale), 0, Math.PI * 2);
      ctx.fill();
    }

    // Ground weapon pickups on radar
    for (const wp of snapshot.weapon_pickups ?? []) {
      const meta = WEAPON_META[wp.weapon] ?? WEAPON_META[0];
      const wx = wp.x * scale;
      const wy = wp.y * scale;
      ctx.save();
      ctx.translate(wx, wy);
      ctx.rotate(Math.PI / 4);
      ctx.fillStyle = meta.color;
      ctx.fillRect(-2.5, -2.5, 5, 5);
      ctx.restore();
    }

    // Active airdrop marker
    if (snapshot.airdrop) {
      const ad = snapshot.airdrop;
      const blink = 0.5 + 0.5 * Math.sin(performance.now() * 0.01);
      ctx.strokeStyle = `rgba(253, 224, 71, ${0.4 + blink * 0.6})`;
      ctx.fillStyle = '#fde047';
      ctx.lineWidth = 1.6;
      ctx.beginPath();
      ctx.arc(ad.x * scale, ad.y * scale, 6 + blink * 4, 0, Math.PI * 2);
      ctx.stroke();
      ctx.beginPath();
      ctx.arc(ad.x * scale, ad.y * scale, 3, 0, Math.PI * 2);
      ctx.fill();
    }

    // Recent kill hotspot rings
    const now = performance.now();
    for (const p of pulses) {
      const age = (now - p.createdAt) / 3500;
      if (age >= 1) continue;
      ctx.strokeStyle = `rgba(244, 63, 94, ${1 - age})`;
      ctx.lineWidth = 1.5;
      ctx.beginPath();
      ctx.arc(p.x * scale, p.y * scale, 4 + age * 14, 0, Math.PI * 2);
      ctx.stroke();
    }

    // Bots
    for (const bot of snapshot.bots) {
      const bx = bot.x * scale;
      const by = bot.y * scale;
      const isMine = myBotIds.has(bot.id);
      ctx.fillStyle = bot.is_leader ? '#fde047' : isMine ? '#38bdf8' : bot.color;
      ctx.beginPath();
      ctx.arc(bx, by, bot.is_leader || isMine ? 3.5 : 2.1, 0, Math.PI * 2);
      ctx.fill();

      if (isMine || bot.is_leader) {
        ctx.strokeStyle = bot.is_leader ? '#fde047' : '#ffffff';
        ctx.lineWidth = 1.2;
        ctx.beginPath();
        ctx.arc(bx, by, 6, 0, Math.PI * 2);
        ctx.stroke();
      }
    }

    // Current viewport box
    const viewW = (window.innerWidth / camera.zoom) * scale;
    const viewH = (window.innerHeight / camera.zoom) * scale;
    ctx.strokeStyle = 'rgba(226, 232, 240, 0.55)';
    ctx.lineWidth = 1;
    ctx.strokeRect(
      camera.x * scale - viewW * 0.5,
      camera.y * scale - viewH * 0.5,
      viewW,
      viewH,
    );
  }, [snapshot, camera, pulses, myBotIds]);

  const handleClick = (e: React.MouseEvent<HTMLCanvasElement>) => {
    if (!snapshot) return;
    const rect = e.currentTarget.getBoundingClientRect();
    const wx = ((e.clientX - rect.left) / rect.width) * snapshot.arena_size;
    const wy = ((e.clientY - rect.top) / rect.height) * snapshot.arena_size;
    onJump(wx, wy);
  };

  return (
    <div className="rounded-2xl p-2 bg-slate-950/70 backdrop-blur-md border border-sky-400/25 shadow-[0_0_25px_rgba(0,240,255,0.12)]">
      <div className="flex items-center justify-between px-1 pb-1 text-[10px] uppercase tracking-wider text-slate-400">
        <span>战场雷达</span>
        <span className="text-amber-300/90">● 皇冠榜一</span>
      </div>
      <canvas
        ref={canvasRef}
        width={MAP_PX}
        height={MAP_PX}
        onClick={handleClick}
        title="点击任意位置切换观战镜头"
        className="rounded-xl cursor-crosshair block border border-slate-800/80"
      />
    </div>
  );
}
