import { ArenaAudio } from './audio';
import {
  ArenaEvent,
  BotShape,
  BotSnapshot,
  CameraState,
  WEAPON_LEVEL_COLORS,
  WEAPON_META,
  WorldSnapshot,
} from './types';

interface Particle {
  x: number;
  y: number;
  vx: number;
  vy: number;
  size: number;
  color: string;
  life: number;
  maxLife: number;
  drag: number;
  kind: 'dot' | 'shard' | 'spark';
  rot: number;
  vrot: number;
}

interface Shockwave {
  x: number;
  y: number;
  radius: number;
  maxRadius: number;
  color: string;
  life: number;
  maxLife: number;
  lineWidth: number;
}

interface Afterimage {
  x: number;
  y: number;
  r: number;
  aim: number;
  color: string;
  shape: BotShape;
  life: number;
  maxLife: number;
}

interface FloatingText {
  x: number;
  y: number;
  text: string;
  color: string;
  life: number;
  maxLife: number;
}

interface PickupBeam {
  sx: number;
  sy: number;
  tx: number;
  ty: number;
  color: string;
  life: number;
  maxLife: number;
}

interface SpawnPillar {
  x: number;
  y: number;
  color: string;
  life: number;
  maxLife: number;
}

interface MuzzleFlash {
  x: number;
  y: number;
  angle: number;
  color: string;
  life: number;
  maxLife: number;
}

interface LightningBolt {
  points: [number, number][];
  color: string;
  life: number;
  maxLife: number;
}

interface SiphonBeamFx {
  sx: number;
  sy: number;
  tx: number;
  ty: number;
  life: number;
  maxLife: number;
}

interface ImpactFlash {
  x: number;
  y: number;
  color: string;
  size: number;
  angle: number;
  life: number;
  maxLife: number;
}

interface BotFxState {
  renderX: number;
  renderY: number;
  renderAim: number;
  renderR: number;
  renderOrbitAngle: number;
  hitFlash: number;
  hitPunch: number;
  hitJitterX: number;
  hitJitterY: number;
  lastEnergy: number;
  energyPosAcc: number;
  energyNegAcc: number;
  energyPopupCd: number;
  eatPulse: number;
  recoil: number;
  dashTrailAcc: number;
  thrusterAcc: number;
}

interface BgStar {
  x: number;
  y: number;
  r: number;
  parallax: number;
  phase: number;
  color: string;
}

interface BgNebula {
  x: number;
  y: number;
  radius: number;
  color: string;
  parallax: number;
}

export interface MinimapPulse {
  x: number;
  y: number;
  color: string;
  createdAt: number;
}

export class ArenaRenderer {
  private canvas: HTMLCanvasElement;
  private ctx: CanvasRenderingContext2D;
  private audio: ArenaAudio;
  private snapshot: WorldSnapshot | null = null;
  private renderPillars: { x: number; y: number; r: number }[] = [];
  private lastSnapshotTime = performance.now();
  private botFx = new Map<string, BotFxState>();
  private particles: Particle[] = [];
  private shockwaves: Shockwave[] = [];
  private impactFlashes: ImpactFlash[] = [];
  private showEnergyPopups = true;
  private afterimages: Afterimage[] = [];
  private floatingTexts: FloatingText[] = [];
  private pickupBeams: PickupBeam[] = [];
  private spawnPillars: SpawnPillar[] = [];
  private muzzleFlashes: MuzzleFlash[] = [];
  private lightningBolts: LightningBolt[] = [];
  private siphonBeams: SiphonBeamFx[] = [];
  private minimapPulses: MinimapPulse[] = [];
  private stars: BgStar[] = [];
  private nebulae: BgNebula[] = [];

  private camX = 3200;
  private camY = 3200;
  private camZoom = 0.72;
  private targetZoom = 0.72;
  private shakeIntensity = 0;
  private followBotId: string | null = null;
  private myBotIds = new Set<string>();
  private rafId = 0;
  private lastFrameTime = performance.now();

  private isDragging = false;
  private dragStartX = 0;
  private dragStartY = 0;
  private touchMode: 'none' | 'pan' | 'pinch' = 'none';
  private touchMoved = false;
  private lastTouchX = 0;
  private lastTouchY = 0;
  private pinchStartDist = 0;
  private pinchStartZoom = 0.72;
  private pinchMidX = 0;
  private pinchMidY = 0;
  private dragMoved = false;

  private onCameraUpdate?: (cam: CameraState, pulses: MinimapPulse[]) => void;
  private onFollowBroken?: () => void;
  private onBotClicked?: (botId: string) => void;

  constructor(
    canvas: HTMLCanvasElement,
    audio: ArenaAudio,
    callbacks: {
      onCameraUpdate?: (cam: CameraState, pulses: MinimapPulse[]) => void;
      onFollowBroken?: () => void;
      onBotClicked?: (botId: string) => void;
    },
  ) {
    this.canvas = canvas;
    const context = canvas.getContext('2d');
    if (!context) {
      throw new Error('Canvas 2D context unavailable');
    }
    this.ctx = context;
    this.audio = audio;
    this.onCameraUpdate = callbacks.onCameraUpdate;
    this.onFollowBroken = callbacks.onFollowBroken;
    this.onBotClicked = callbacks.onBotClicked;

    this.initBackdrop();
    this.bindInput();
    this.resize();
    window.addEventListener('resize', this.resize);
    this.rafId = requestAnimationFrame(this.loop);
  }

  private initBackdrop(): void {
    const starColors = ['#e0f2fe', '#c4b5fd', '#bae6fd', '#fde68a', '#fbcfe8'];
    for (let i = 0; i < 160; i++) {
      this.stars.push({
        x: Math.random() * 2600,
        y: Math.random() * 2600,
        r: 0.7 + Math.random() * 1.9,
        parallax: i % 3 === 0 ? 0.42 : 0.2,
        phase: Math.random() * Math.PI * 2,
        color: starColors[i % starColors.length],
      });
    }
    this.nebulae = [
      { x: 520, y: 480, radius: 680, color: 'rgba(56, 189, 248, 0.11)', parallax: 0.35 },
      { x: 1850, y: 620, radius: 740, color: 'rgba(168, 85, 247, 0.12)', parallax: 0.3 },
      { x: 1200, y: 1200, radius: 640, color: 'rgba(250, 204, 21, 0.08)', parallax: 0.5 },
      { x: 640, y: 1820, radius: 720, color: 'rgba(244, 63, 94, 0.09)', parallax: 0.32 },
      { x: 1920, y: 1860, radius: 680, color: 'rgba(16, 185, 129, 0.09)', parallax: 0.36 },
    ];
  }

  destroy(): void {
    cancelAnimationFrame(this.rafId);
    window.removeEventListener('resize', this.resize);
    window.removeEventListener('mouseup', this.handleMouseUp);
    this.canvas.removeEventListener('touchstart', this.handleTouchStart);
    this.canvas.removeEventListener('touchmove', this.handleTouchMove);
    this.canvas.removeEventListener('touchend', this.handleTouchEnd);
    this.canvas.removeEventListener('touchcancel', this.handleTouchEnd);
    window.removeEventListener('mousemove', this.handleMouseMove);
  }

  setMyBotIds(ids: string[]): void {
    this.myBotIds = new Set(ids);
  }

  setFollowBot(botId: string | null): void {
    this.followBotId = botId;
    if (botId) {
      this.targetZoom = Math.max(this.targetZoom, 0.94);
    }
  }

  focusWorldPoint(x: number, y: number): void {
    this.followBotId = null;
    this.onFollowBroken?.();
    this.camX = x;
    this.camY = y;
  }

  setShowEnergyPopups(enabled: boolean): void {
    this.showEnergyPopups = enabled;
  }

  pushSnapshot(next: WorldSnapshot): void {
    this.snapshot = next;
    this.lastSnapshotTime = performance.now();

    const aliveIds = new Set<string>();
    for (const bot of next.bots) {
      aliveIds.add(bot.id);
      const existing = this.botFx.get(bot.id);
      if (!existing) {
        this.botFx.set(bot.id, {
          renderX: bot.x,
          renderY: bot.y,
          renderAim: bot.aim,
          renderR: bot.r,
          renderOrbitAngle: bot.orbit_angle,
          hitFlash: 0,
          hitPunch: 0,
          hitJitterX: 0,
          hitJitterY: 0,
          lastEnergy: bot.energy,
          energyPosAcc: 0,
          energyNegAcc: 0,
          energyPopupCd: 0,
          eatPulse: 0,
          recoil: 0,
          dashTrailAcc: 0,
          thrusterAcc: 0,
        });
      } else {
        const delta = bot.energy - existing.lastEnergy;
        existing.lastEnergy = bot.energy;
        if (this.showEnergyPopups && Math.abs(delta) < 2000) {
          if (delta <= -8) {
            existing.energyNegAcc += delta;
          } else if (delta >= 10) {
            existing.energyPosAcc += delta;
          }
          if (existing.energyPopupCd <= 0) {
            const distCam = Math.hypot(bot.x - this.camX, bot.y - this.camY);
            if (distCam < 1400 && this.floatingTexts.length < 90) {
              if (existing.energyNegAcc <= -9) {
                const amt = Math.round(existing.energyNegAcc);
                const big = amt <= -60;
                this.floatingTexts.push({
                  x: bot.x + (Math.random() - 0.5) * 18,
                  y: bot.y - bot.r - 10,
                  text: `${amt}`,
                  color: big ? '#fb7185' : '#fda4af',
                  life: big ? 0.9 : 0.72,
                  maxLife: big ? 0.9 : 0.72,
                });
                existing.energyNegAcc = 0;
                existing.energyPopupCd = 0.14;
              } else if (existing.energyPosAcc >= 12) {
                const amt = Math.round(existing.energyPosAcc);
                const big = amt >= 80;
                this.floatingTexts.push({
                  x: bot.x + (Math.random() - 0.5) * 18,
                  y: bot.y - bot.r - 14,
                  text: `+${amt}`,
                  color: big ? '#fde047' : '#34d399',
                  life: big ? 0.95 : 0.75,
                  maxLife: big ? 0.95 : 0.75,
                });
                existing.energyPosAcc = 0;
                existing.energyPopupCd = 0.16;
              }
            } else {
              existing.energyNegAcc = 0;
              existing.energyPosAcc = 0;
            }
          }
        } else {
          existing.energyNegAcc = 0;
          existing.energyPosAcc = 0;
        }
      }
    }
    for (const key of this.botFx.keys()) {
      if (!aliveIds.has(key)) {
        this.botFx.delete(key);
      }
    }

    for (const ev of next.events) {
      this.consumeEvent(ev);
    }
  }

  private consumeEvent(ev: ArenaEvent): void {
    switch (ev.kind) {
      case 'fire': {
        const fx = this.botFx.get(ev.bot_id);
        if (fx) fx.recoil = ev.heavy ? 12 : 6.5;
        this.muzzleFlashes.push({
          x: ev.x,
          y: ev.y,
          angle: ev.angle,
          color: ev.heavy ? '#ffffff' : ev.color,
          life: ev.heavy ? 0.16 : 0.09,
          maxLife: ev.heavy ? 0.16 : 0.09,
        });
        this.spawnParticles(
          ev.x,
          ev.y,
          ev.color,
          ev.heavy ? 18 : 6,
          ev.heavy ? 110 : 80,
          ev.heavy ? 320 : 190,
          ev.heavy ? 0.36 : 0.2,
          ev.heavy ? 4.2 : 2.5,
          'spark',
          ev.angle,
          ev.heavy ? 1.1 : 0.75,
        );
        if (ev.heavy) {
          this.shockwaves.push({
            x: ev.x,
            y: ev.y,
            radius: 8,
            maxRadius: 72,
            color: ev.color,
            life: 0.25,
            maxLife: 0.25,
            lineWidth: 4,
          });
        }
        this.audio.playFire(ev.x, ev.y, this.camX, this.camY, ev.heavy, ev.weapon);
        break;
      }
      case 'weapon_pickup': {
        const meta = WEAPON_META[ev.weapon] ?? WEAPON_META[0];
        this.shockwaves.push({
          x: ev.x,
          y: ev.y,
          radius: 10,
          maxRadius: 92,
          color: meta.color,
          life: 0.36,
          maxLife: 0.36,
          lineWidth: 3.5,
        });
        this.spawnParticles(ev.x, ev.y, meta.color, 16, 80, 230, 0.42, 3.2, 'spark');
        this.floatingTexts.push({
          x: ev.x,
          y: ev.y - 22,
          text: `⚡ ${meta.name}`,
          color: meta.color,
          life: 1.25,
          maxLife: 1.25,
        });
        this.audio.playWeaponPickup(ev.x, ev.y, this.camX, this.camY);
        break;
      }
      case 'explosion': {
        const dist = Math.hypot(ev.x - this.camX, ev.y - this.camY);
        if (dist < 900) {
          this.shakeIntensity = Math.min(18, this.shakeIntensity + (1 - dist / 900) * 14);
        }
        this.shockwaves.push(
          {
            x: ev.x,
            y: ev.y,
            radius: 14,
            maxRadius: ev.radius,
            color: ev.color,
            life: 0.42,
            maxLife: 0.42,
            lineWidth: 6,
          },
          {
            x: ev.x,
            y: ev.y,
            radius: 8,
            maxRadius: ev.radius * 0.65,
            color: '#ffffff',
            life: 0.25,
            maxLife: 0.25,
            lineWidth: 2.5,
          },
        );
        this.spawnParticles(ev.x, ev.y, ev.color, 26, 110, 340, 0.55, 4.5, 'spark');
        this.spawnParticles(ev.x, ev.y, '#ecfccb', 12, 80, 220, 0.35, 3.2, 'dot');
        this.audio.playExplosion(ev.x, ev.y, this.camX, this.camY);
        break;
      }
      case 'lightning': {
        this.lightningBolts.push({
          points: ev.points,
          color: ev.color,
          life: 0.24,
          maxLife: 0.24,
        });
        for (let i = 1; i < ev.points.length; i++) {
          const [px, py] = ev.points[i];
          this.spawnParticles(px, py, ev.color, 9, 80, 240, 0.24, 2.8, 'spark');
        }
        if (ev.points.length > 0) {
          this.audio.playLightning(ev.points[0][0], ev.points[0][1], this.camX, this.camY);
        }
        break;
      }
      case 'emp_wave': {
        this.shockwaves.push(
          {
            x: ev.x,
            y: ev.y,
            radius: 14,
            maxRadius: ev.radius,
            color: ev.color,
            life: 0.36,
            maxLife: 0.36,
            lineWidth: 5.5,
          },
          {
            x: ev.x,
            y: ev.y,
            radius: 6,
            maxRadius: ev.radius * 0.72,
            color: '#c7d2fe',
            life: 0.24,
            maxLife: 0.24,
            lineWidth: 2.6,
          },
        );
        this.spawnParticles(ev.x, ev.y, ev.color, 20, 120, 320, 0.34, 3.0, 'spark');
        this.audio.playEmp(ev.x, ev.y, this.camX, this.camY);
        break;
      }
      case 'siphon_beam': {
        this.siphonBeams.push({
          sx: ev.sx,
          sy: ev.sy,
          tx: ev.tx,
          ty: ev.ty,
          life: 0.28,
          maxLife: 0.28,
        });
        if (ev.amount >= 5) {
          this.floatingTexts.push({
            x: ev.tx,
            y: ev.ty - 24,
            text: `+${Math.round(ev.amount)}`,
            color: '#f472b6',
            life: 0.85,
            maxLife: 0.85,
          });
        }
        this.audio.playSiphon(ev.tx, ev.ty, this.camX, this.camY);
        break;
      }
      case 'bounce': {
        this.shockwaves.push({
          x: ev.x,
          y: ev.y,
          radius: 5,
          maxRadius: 48,
          color: '#38bdf8',
          life: 0.24,
          maxLife: 0.24,
          lineWidth: 2.8,
        });
        this.spawnParticles(ev.x, ev.y, '#7dd3fc', 10, 90, 240, 0.24, 2.8, 'spark');
        this.audio.playBounce(ev.x, ev.y, this.camX, this.camY);
        break;
      }
      case 'airdrop_landed': {
        this.spawnPillars.push({
          x: ev.x,
          y: ev.y,
          color: '#fde047',
          life: 1.25,
          maxLife: 1.25,
        });
        this.shockwaves.push({
          x: ev.x,
          y: ev.y,
          radius: 18,
          maxRadius: 260,
          color: '#fde047',
          life: 0.65,
          maxLife: 0.65,
          lineWidth: 6,
        });
        this.spawnParticles(ev.x, ev.y, '#fde047', 30, 120, 360, 0.7, 4.2, 'spark');
        if (Math.hypot(ev.x - this.camX, ev.y - this.camY) < 950) {
          this.shakeIntensity = Math.min(18, this.shakeIntensity + 12);
        }
        this.audio.playAirdrop();
        break;
      }
      case 'airdrop_broken': {
        if (Math.hypot(ev.x - this.camX, ev.y - this.camY) < 950) {
          this.shakeIntensity = Math.min(20, this.shakeIntensity + 15);
        }
        this.shockwaves.push(
          {
            x: ev.x,
            y: ev.y,
            radius: 16,
            maxRadius: 280,
            color: '#fde047',
            life: 0.6,
            maxLife: 0.6,
            lineWidth: 6,
          },
          {
            x: ev.x,
            y: ev.y,
            radius: 10,
            maxRadius: 170,
            color: '#ffffff',
            life: 0.36,
            maxLife: 0.36,
            lineWidth: 3,
          },
        );
        this.spawnParticles(ev.x, ev.y, '#fde047', 26, 130, 440, 0.85, 8.2, 'shard');
        this.spawnParticles(ev.x, ev.y, '#ffffff', 20, 100, 340, 0.5, 3.4, 'spark');
        this.floatingTexts.push({
          x: ev.x,
          y: ev.y - 24,
          text: `AIRDROP +${Math.round(ev.bounty)}`,
          color: '#fde047',
          life: 1.4,
          maxLife: 1.4,
        });
        this.minimapPulses.push({
          x: ev.x,
          y: ev.y,
          color: '#fde047',
          createdAt: performance.now(),
        });
        this.audio.playKill(ev.x, ev.y, this.camX, this.camY);
        break;
      }
      case 'dash': {
        this.shockwaves.push({
          x: ev.x,
          y: ev.y,
          radius: 12,
          maxRadius: 96,
          color: ev.color,
          life: 0.3,
          maxLife: 0.3,
          lineWidth: 3.8,
        });
        this.spawnParticles(ev.x, ev.y, ev.color, 14, 110, 260, 0.32, 3.4, 'spark', ev.angle + Math.PI, 1.0);
        this.audio.playDash(ev.x, ev.y, this.camX, this.camY);
        break;
      }
      case 'hit': {
        const fx = this.botFx.get(ev.target_id);
        let impactAngle = Math.random() * Math.PI * 2;
        if (fx) {
          fx.hitFlash = 0.16;
          fx.hitPunch = 1.0;
          const dx = ev.x - fx.renderX;
          const dy = ev.y - fx.renderY;
          if (dx * dx + dy * dy > 1) {
            impactAngle = Math.atan2(dy, dx);
          }
          fx.hitJitterX = -Math.cos(impactAngle) * 5.2;
          fx.hitJitterY = -Math.sin(impactAngle) * 5.2;
        }
        if (this.impactFlashes.length >= 64) {
          this.impactFlashes.shift();
        }
        this.impactFlashes.push({
          x: ev.x,
          y: ev.y,
          color: ev.color,
          size: 28 + Math.random() * 8,
          angle: impactAngle + (Math.random() - 0.5) * 0.4,
          life: 0.16,
          maxLife: 0.16,
        });
        this.shockwaves.push(
          {
            x: ev.x,
            y: ev.y,
            radius: 6,
            maxRadius: 56,
            color: ev.color,
            life: 0.22,
            maxLife: 0.22,
            lineWidth: 3.4,
          },
          {
            x: ev.x,
            y: ev.y,
            radius: 3,
            maxRadius: 28,
            color: '#ffffff',
            life: 0.12,
            maxLife: 0.12,
            lineWidth: 2.6,
          },
        );
        this.spawnParticles(ev.x, ev.y, ev.color, 14, 150, 380, 0.32, 3.6, 'spark', impactAngle, 1.8);
        this.spawnParticles(ev.x, ev.y, ev.color, 5, 110, 290, 0.36, 4.6, 'shard', impactAngle, 2.1);
        this.spawnParticles(ev.x, ev.y, '#ffffff', 6, 110, 260, 0.18, 2.5, 'dot');
        const hitDist = Math.hypot(ev.x - this.camX, ev.y - this.camY);
        if (hitDist < 550) {
          this.shakeIntensity = Math.min(5.0, this.shakeIntensity + (1 - hitDist / 550) * 2.2);
        }
        this.audio.playHit(ev.x, ev.y, this.camX, this.camY);
        break;
      }
      case 'clash': {
        if (this.impactFlashes.length >= 64) {
          this.impactFlashes.shift();
        }
        this.impactFlashes.push({
          x: ev.x,
          y: ev.y,
          color: '#e0f2fe',
          size: 22,
          angle: Math.random() * Math.PI,
          life: 0.13,
          maxLife: 0.13,
        });
        this.spawnParticles(ev.x, ev.y, '#ffffff', 14, 120, 290, 0.25, 2.8, 'spark');
        this.shockwaves.push({
          x: ev.x,
          y: ev.y,
          radius: 4,
          maxRadius: 44,
          color: '#e0f2fe',
          life: 0.18,
          maxLife: 0.18,
          lineWidth: 2.6,
        });
        this.audio.playClash(ev.x, ev.y, this.camX, this.camY);
        break;
      }
      case 'kill': {
        const dist = Math.hypot(ev.x - this.camX, ev.y - this.camY);
        if (dist < 900) {
          this.shakeIntensity = Math.min(20, this.shakeIntensity + (1 - dist / 900) * 16);
        }
        this.shockwaves.push(
          {
            x: ev.x,
            y: ev.y,
            radius: 16,
            maxRadius: 240,
            color: ev.victim_color,
            life: 0.52,
            maxLife: 0.52,
            lineWidth: 5.5,
          },
          {
            x: ev.x,
            y: ev.y,
            radius: 8,
            maxRadius: 145,
            color: '#ffffff',
            life: 0.32,
            maxLife: 0.32,
            lineWidth: 2.8,
          },
        );
        this.spawnParticles(ev.x, ev.y, ev.victim_color, 18, 120, 420, 0.78, 7.5, 'shard');
        this.spawnParticles(ev.x, ev.y, ev.victim_color, 26, 110, 390, 0.58, 3.6, 'spark');
        this.spawnParticles(ev.x, ev.y, '#ffffff', 14, 90, 300, 0.36, 2.8, 'dot');
        const shutdownStreak = ev.victim_streak ?? 0;
        if (shutdownStreak >= 3) {
          this.shockwaves.push({
            x: ev.x,
            y: ev.y,
            radius: 20,
            maxRadius: 320,
            color: '#fde047',
            life: 0.65,
            maxLife: 0.65,
            lineWidth: 6,
          });
          this.floatingTexts.push({
            x: ev.x,
            y: ev.y - 24,
            text: `终结 ${shutdownStreak}连杀 +${Math.round(ev.bounty)}`,
            color: '#fde047',
            life: 1.5,
            maxLife: 1.5,
          });
        } else {
          this.floatingTexts.push({
            x: ev.x,
            y: ev.y - 20,
            text: `+${Math.round(ev.bounty)}`,
            color: '#fde047',
            life: 1.15,
            maxLife: 1.15,
          });
        }
        this.minimapPulses.push({
          x: ev.x,
          y: ev.y,
          color: ev.victim_color,
          createdAt: performance.now(),
        });
        this.audio.playKill(ev.x, ev.y, this.camX, this.camY);
        break;
      }
      case 'pickup': {
        const fx = this.botFx.get(ev.bot_id);
        if (fx) fx.eatPulse = Math.min(1.0, fx.eatPulse + (ev.value >= 16 ? 0.58 : 0.3));
        this.pickupBeams.push({
          sx: ev.x,
          sy: ev.y,
          tx: ev.bot_x,
          ty: ev.bot_y,
          color: ev.value >= 16 ? '#fde047' : '#38bdf8',
          life: 0.18,
          maxLife: 0.18,
        });
        this.audio.playPickup(ev.x, ev.y, this.camX, this.camY, ev.value);
        break;
      }
      case 'spawn': {
        this.spawnPillars.push({
          x: ev.x,
          y: ev.y,
          color: ev.color,
          life: 0.9,
          maxLife: 0.9,
        });
        this.shockwaves.push({
          x: ev.x,
          y: ev.y,
          radius: 10,
          maxRadius: 125,
          color: ev.color,
          life: 0.48,
          maxLife: 0.48,
          lineWidth: 3.2,
        });
        if (this.myBotIds.has(ev.bot_id)) {
          this.audio.playSpawn(true);
        } else if (Math.hypot(ev.x - this.camX, ev.y - this.camY) < 700) {
          this.audio.playSpawn(false);
        }
        break;
      }
    }
  }

  private spawnParticles(
    x: number,
    y: number,
    color: string,
    count: number,
    minSpeed: number,
    maxSpeed: number,
    maxLife: number,
    size: number,
    kind: Particle['kind'],
    coneAngle?: number,
    coneSpread?: number,
  ): void {
    for (let i = 0; i < count; i++) {
      if (this.particles.length > 620) break;
      const angle =
        coneAngle !== undefined && coneSpread !== undefined
          ? coneAngle + (Math.random() - 0.5) * coneSpread
          : Math.random() * Math.PI * 2;
      const speed = minSpeed + Math.random() * (maxSpeed - minSpeed);
      this.particles.push({
        x,
        y,
        vx: Math.cos(angle) * speed,
        vy: Math.sin(angle) * speed,
        size: size * (0.65 + Math.random() * 0.65),
        color,
        life: maxLife * (0.65 + Math.random() * 0.45),
        maxLife,
        drag: kind === 'shard' ? 0.94 : 0.91,
        kind,
        rot: Math.random() * Math.PI * 2,
        vrot: (Math.random() - 0.5) * 14,
      });
    }
  }

  private resize = (): void => {
    const dpr = Math.min(window.devicePixelRatio || 1, 2);
    this.canvas.width = Math.floor(window.innerWidth * dpr);
    this.canvas.height = Math.floor(window.innerHeight * dpr);
    this.canvas.style.width = `${window.innerWidth}px`;
    this.canvas.style.height = `${window.innerHeight}px`;
    this.ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
  };

  private bindInput(): void {
    this.canvas.addEventListener('mousedown', (e) => {
      this.audio.unlock();
      this.isDragging = true;
      this.dragMoved = false;
      this.dragStartX = e.clientX;
      this.dragStartY = e.clientY;
    });
    window.addEventListener('mousemove', this.handleMouseMove);
    window.addEventListener('mouseup', this.handleMouseUp);
    this.canvas.addEventListener(
      'wheel',
      (e) => {
        e.preventDefault();
        this.audio.unlock();
        const factor = e.deltaY > 0 ? 0.9 : 1.11;
        this.targetZoom = Math.max(0.14, Math.min(1.75, this.targetZoom * factor));
      },
      { passive: false },
    );
    this.canvas.addEventListener('touchstart', this.handleTouchStart, { passive: false });
    this.canvas.addEventListener('touchmove', this.handleTouchMove, { passive: false });
    this.canvas.addEventListener('touchend', this.handleTouchEnd, { passive: false });
    this.canvas.addEventListener('touchcancel', this.handleTouchEnd, { passive: false });
  }

  private handleTouchStart = (e: TouchEvent): void => {
    e.preventDefault();
    this.audio.unlock();
    if (e.touches.length === 1) {
      const t = e.touches[0];
      this.touchMode = 'pan';
      this.touchMoved = false;
      this.lastTouchX = t.clientX;
      this.lastTouchY = t.clientY;
    } else if (e.touches.length >= 2) {
      const t0 = e.touches[0];
      const t1 = e.touches[1];
      this.touchMode = 'pinch';
      this.touchMoved = true;
      this.pinchStartDist = Math.max(10, Math.hypot(t1.clientX - t0.clientX, t1.clientY - t0.clientY));
      this.pinchStartZoom = this.targetZoom;
      this.pinchMidX = (t0.clientX + t1.clientX) * 0.5;
      this.pinchMidY = (t0.clientY + t1.clientY) * 0.5;
    }
  };

  private handleTouchMove = (e: TouchEvent): void => {
    e.preventDefault();
    const size = this.snapshot?.arena_size ?? 6400;
    if (e.touches.length === 1 && this.touchMode === 'pan') {
      const t = e.touches[0];
      const dx = t.clientX - this.lastTouchX;
      const dy = t.clientY - this.lastTouchY;
      if (Math.hypot(dx, dy) > 5) {
        this.touchMoved = true;
        if (this.followBotId) {
          this.followBotId = null;
          this.onFollowBroken?.();
        }
      }
      this.camX = Math.max(0, Math.min(size, this.camX - dx / this.camZoom));
      this.camY = Math.max(0, Math.min(size, this.camY - dy / this.camZoom));
      this.lastTouchX = t.clientX;
      this.lastTouchY = t.clientY;
    } else if (e.touches.length >= 2) {
      const t0 = e.touches[0];
      const t1 = e.touches[1];
      const dist = Math.max(10, Math.hypot(t1.clientX - t0.clientX, t1.clientY - t0.clientY));
      const midX = (t0.clientX + t1.clientX) * 0.5;
      const midY = (t0.clientY + t1.clientY) * 0.5;
      if (this.touchMode !== 'pinch') {
        this.touchMode = 'pinch';
        this.touchMoved = true;
        this.pinchStartDist = dist;
        this.pinchStartZoom = this.targetZoom;
        this.pinchMidX = midX;
        this.pinchMidY = midY;
        return;
      }
      const nextZoom = Math.max(0.14, Math.min(1.75, this.pinchStartZoom * (dist / this.pinchStartDist)));
      const dx = midX - this.pinchMidX;
      const dy = midY - this.pinchMidY;
      if (Math.hypot(dx, dy) > 4 && this.followBotId) {
        this.followBotId = null;
        this.onFollowBroken?.();
      }
      this.targetZoom = nextZoom;
      this.camZoom = nextZoom;
      this.camX = Math.max(0, Math.min(size, this.camX - dx / this.camZoom));
      this.camY = Math.max(0, Math.min(size, this.camY - dy / this.camZoom));
      this.pinchMidX = midX;
      this.pinchMidY = midY;
    }
  };

  private handleTouchEnd = (e: TouchEvent): void => {
    e.preventDefault();
    if (e.touches.length === 1) {
      // Smoothly transition from 2-finger pinch back to 1-finger pan without jumping
      const t = e.touches[0];
      this.touchMode = 'pan';
      this.touchMoved = true;
      this.lastTouchX = t.clientX;
      this.lastTouchY = t.clientY;
      return;
    }
    if (e.touches.length === 0) {
      if (this.touchMode === 'pan' && !this.touchMoved && this.snapshot && e.changedTouches.length > 0) {
        const t = e.changedTouches[0];
        const worldX = this.camX + (t.clientX - window.innerWidth * 0.5) / this.camZoom;
        const worldY = this.camY + (t.clientY - window.innerHeight * 0.5) / this.camZoom;
        for (const bot of this.snapshot.bots) {
          const fx = this.botFx.get(bot.id);
          const bx = fx ? fx.renderX : bot.x;
          const by = fx ? fx.renderY : bot.y;
          if (Math.hypot(worldX - bx, worldY - by) <= bot.r + 28) {
            this.setFollowBot(bot.id);
            this.onBotClicked?.(bot.id);
            break;
          }
        }
      }
      this.touchMode = 'none';
    }
  };

  private handleMouseMove = (e: MouseEvent): void => {
    if (!this.isDragging) return;
    const dx = e.clientX - this.dragStartX;
    const dy = e.clientY - this.dragStartY;
    if (Math.hypot(dx, dy) > 4) {
      this.dragMoved = true;
      if (this.followBotId) {
        this.followBotId = null;
        this.onFollowBroken?.();
      }
    }
    this.camX -= dx / this.camZoom;
    this.camY -= dy / this.camZoom;
    const size = this.snapshot?.arena_size ?? 2400;
    this.camX = Math.max(0, Math.min(size, this.camX));
    this.camY = Math.max(0, Math.min(size, this.camY));
    this.dragStartX = e.clientX;
    this.dragStartY = e.clientY;
  };

  private handleMouseUp = (e: MouseEvent): void => {
    if (!this.isDragging) return;
    this.isDragging = false;
    if (!this.dragMoved && this.snapshot) {
      const worldX = this.camX + (e.clientX - window.innerWidth * 0.5) / this.camZoom;
      const worldY = this.camY + (e.clientY - window.innerHeight * 0.5) / this.camZoom;
      for (const bot of this.snapshot.bots) {
        const fx = this.botFx.get(bot.id);
        const bx = fx ? fx.renderX : bot.x;
        const by = fx ? fx.renderY : bot.y;
        if (Math.hypot(worldX - bx, worldY - by) <= bot.r + 18) {
          this.setFollowBot(bot.id);
          this.onBotClicked?.(bot.id);
          break;
        }
      }
    }
  };

  private loop = (now: number): void => {
    const dt = Math.min(0.05, (now - this.lastFrameTime) / 1000);
    this.lastFrameTime = now;

    this.updateEffects(dt, now);
    this.render(now);

    this.rafId = requestAnimationFrame(this.loop);
  };

  private updateEffects(dt: number, now: number): void {
    this.camZoom += (this.targetZoom - this.camZoom) * Math.min(1, dt * 10);
    this.shakeIntensity = Math.max(0, this.shakeIntensity - dt * 36);

    const snap = this.snapshot;
    if (snap) {
      if (this.renderPillars.length !== snap.pillars.length) {
        this.renderPillars = snap.pillars.map((p) => ({ x: p.x, y: p.y, r: p.r }));
      } else {
        const plAlpha = 1 - Math.exp(-dt * 12);
        for (let i = 0; i < snap.pillars.length; i++) {
          this.renderPillars[i].x += (snap.pillars[i].x - this.renderPillars[i].x) * plAlpha;
          this.renderPillars[i].y += (snap.pillars[i].y - this.renderPillars[i].y) * plAlpha;
          this.renderPillars[i].r = snap.pillars[i].r;
        }
      }
      const extrap = Math.min(0.155, (now - this.lastSnapshotTime) / 1000);
      const posAlpha = 1 - Math.exp(-dt * 14);
      const rAlpha = 1 - Math.exp(-dt * 14);
      const aimAlpha = 1 - Math.exp(-dt * 20);
      for (const bot of snap.bots) {
        const fx = this.botFx.get(bot.id);
        if (!fx) continue;
        const predX = bot.x + bot.vx * extrap;
        const predY = bot.y + bot.vy * extrap;
        const jumpSq = (predX - fx.renderX) ** 2 + (predY - fx.renderY) ** 2;
        if (jumpSq > 400 * 400) {
          fx.renderX = predX;
          fx.renderY = predY;
        } else {
          fx.renderX += (predX - fx.renderX) * posAlpha;
          fx.renderY += (predY - fx.renderY) * posAlpha;
        }
        fx.renderR += (bot.r - fx.renderR) * rAlpha;
        fx.renderAim = lerpAngle(fx.renderAim, bot.aim, aimAlpha);
        fx.renderOrbitAngle = (fx.renderOrbitAngle + 2.6 * dt) % (Math.PI * 2);
        fx.hitFlash = Math.max(0, fx.hitFlash - dt);
        fx.hitPunch = Math.max(0, fx.hitPunch - dt * 7.5);
        fx.energyPopupCd = Math.max(0, fx.energyPopupCd - dt);
        const jitterDecay = Math.exp(-20 * dt);
        fx.hitJitterX *= jitterDecay;
        fx.hitJitterY *= jitterDecay;
        fx.eatPulse = Math.max(0, fx.eatPulse - dt * 3.4);
        fx.recoil = Math.max(0, fx.recoil - dt * 32);

        const speed = Math.hypot(bot.vx, bot.vy);
        if (speed > 40) {
          fx.thrusterAcc += dt;
          const emitStep = bot.dashing ? 0.015 : 0.05;
          if (fx.thrusterAcc >= emitStep) {
            fx.thrusterAcc = 0;
            const moveAng = Math.atan2(bot.vy, bot.vx);
            const tailX = fx.renderX - Math.cos(moveAng) * (fx.renderR * 0.92);
            const tailY = fx.renderY - Math.sin(moveAng) * (fx.renderR * 0.92);
            this.spawnParticles(
              tailX,
              tailY,
              bot.dashing ? '#ffffff' : bot.color,
              bot.dashing ? 2 : 1,
              bot.dashing ? 90 : 30,
              bot.dashing ? 180 : 65,
              bot.dashing ? 0.24 : 0.2,
              bot.dashing ? 3.5 : 2.3,
              'dot',
              moveAng + Math.PI,
              0.45,
            );
          }
        }

        if (bot.dashing) {
          fx.dashTrailAcc += dt;
          if (fx.dashTrailAcc >= 0.022) {
            fx.dashTrailAcc = 0;
            this.afterimages.push({
              x: fx.renderX,
              y: fx.renderY,
              r: fx.renderR,
              aim: fx.renderAim,
              color: bot.color,
              shape: bot.shape,
              life: 0.26,
              maxLife: 0.26,
            });
          }
        }

        if (bot.decaying && Math.random() < dt * 10) {
          const ang = Math.random() * Math.PI * 2;
          this.particles.push({
            x: fx.renderX + Math.cos(ang) * fx.renderR,
            y: fx.renderY + Math.sin(ang) * fx.renderR,
            vx: Math.cos(ang) * 32,
            vy: Math.sin(ang) * 32 - 20,
            size: 2.2,
            color: bot.color,
            life: 0.45,
            maxLife: 0.45,
            drag: 0.96,
            kind: 'dot',
            rot: 0,
            vrot: 0,
          });
        }

        if (bot.energy < 42 && Math.random() < dt * 7) {
          this.spawnParticles(fx.renderX, fx.renderY, '#fb7185', 1, 45, 110, 0.22, 2.2, 'spark');
        }

        const streak = bot.streak ?? 0;
        if (streak >= 6 && Math.random() < dt * (streak >= 10 ? 16 : 9)) {
          const ang = Math.random() * Math.PI * 2;
          const flameColor = streak >= 10 ? '#fde047' : '#fb923c';
          this.particles.push({
            x: fx.renderX + Math.cos(ang) * (fx.renderR * 0.9),
            y: fx.renderY + Math.sin(ang) * (fx.renderR * 0.9),
            vx: Math.cos(ang) * 40,
            vy: Math.sin(ang) * 40 - 38,
            size: streak >= 10 ? 3.4 : 2.5,
            color: flameColor,
            life: 0.34,
            maxLife: 0.34,
            drag: 0.94,
            kind: 'spark',
            rot: 0,
            vrot: 0,
          });
        }
      }

      if (this.followBotId) {
        const target = this.botFx.get(this.followBotId);
        if (target) {
          const camLerp = Math.min(1, dt * 9);
          this.camX += (target.renderX - this.camX) * camLerp;
          this.camY += (target.renderY - this.camY) * camLerp;
        }
      }
    }

    for (let i = this.particles.length - 1; i >= 0; i--) {
      const p = this.particles[i];
      p.life -= dt;
      if (p.life <= 0) {
        this.particles.splice(i, 1);
        continue;
      }
      p.x += p.vx * dt;
      p.y += p.vy * dt;
      p.vx *= p.drag;
      p.vy *= p.drag;
      p.rot += p.vrot * dt;
    }

    for (let i = this.shockwaves.length - 1; i >= 0; i--) {
      const s = this.shockwaves[i];
      s.life -= dt;
      if (s.life <= 0) {
        this.shockwaves.splice(i, 1);
        continue;
      }
      const progress = 1 - s.life / s.maxLife;
      s.radius = s.maxRadius * (1 - Math.pow(1 - progress, 3));
    }
    for (let i = this.impactFlashes.length - 1; i >= 0; i--) {
      const f = this.impactFlashes[i];
      f.life -= dt;
      if (f.life <= 0) {
        this.impactFlashes.splice(i, 1);
      }
    }

    for (let i = this.afterimages.length - 1; i >= 0; i--) {
      this.afterimages[i].life -= dt;
      if (this.afterimages[i].life <= 0) this.afterimages.splice(i, 1);
    }

    for (let i = this.floatingTexts.length - 1; i >= 0; i--) {
      const ft = this.floatingTexts[i];
      ft.life -= dt;
      ft.y -= dt * 44;
      if (ft.life <= 0) this.floatingTexts.splice(i, 1);
    }

    for (let i = this.pickupBeams.length - 1; i >= 0; i--) {
      this.pickupBeams[i].life -= dt;
      if (this.pickupBeams[i].life <= 0) this.pickupBeams.splice(i, 1);
    }

    for (let i = this.spawnPillars.length - 1; i >= 0; i--) {
      this.spawnPillars[i].life -= dt;
      if (this.spawnPillars[i].life <= 0) this.spawnPillars.splice(i, 1);
    }

    for (let i = this.muzzleFlashes.length - 1; i >= 0; i--) {
      this.muzzleFlashes[i].life -= dt;
      if (this.muzzleFlashes[i].life <= 0) this.muzzleFlashes.splice(i, 1);
    }

    for (let i = this.lightningBolts.length - 1; i >= 0; i--) {
      this.lightningBolts[i].life -= dt;
      if (this.lightningBolts[i].life <= 0) this.lightningBolts.splice(i, 1);
    }

    for (let i = this.siphonBeams.length - 1; i >= 0; i--) {
      this.siphonBeams[i].life -= dt;
      if (this.siphonBeams[i].life <= 0) this.siphonBeams.splice(i, 1);
    }

    this.minimapPulses = this.minimapPulses.filter((p) => now - p.createdAt < 3500);
    this.onCameraUpdate?.({ x: this.camX, y: this.camY, zoom: this.camZoom }, this.minimapPulses);
  }

  private render(now: number): void {
    const ctx = this.ctx;
    const width = window.innerWidth;
    const height = window.innerHeight;

    // Deep space vertical gradient base
    const bgGrad = ctx.createLinearGradient(0, 0, width, height);
    bgGrad.addColorStop(0, '#040714');
    bgGrad.addColorStop(0.5, '#070b1e');
    bgGrad.addColorStop(1, '#09061a');
    ctx.fillStyle = bgGrad;
    ctx.fillRect(0, 0, width, height);

    this.drawParallaxBackdrop(ctx, width, height, now);

    const snap = this.snapshot;
    if (!snap) return;

    const shakeX = (Math.random() - 0.5) * this.shakeIntensity;
    const shakeY = (Math.random() - 0.5) * this.shakeIntensity;

    ctx.save();
    ctx.translate(width * 0.5 + shakeX, height * 0.5 + shakeY);
    ctx.scale(this.camZoom, this.camZoom);
    ctx.translate(-this.camX, -this.camY);

    this.drawArenaFloor(ctx, snap.arena_size);
    this.drawTacticalGrid(ctx, snap.arena_size, width, height);
    this.drawCenterReactor(ctx, snap, now);
    this.drawStealthNebulae(ctx, snap, now);
    this.drawArenaBorder(ctx, snap.arena_size, now);
    this.drawOrbs(ctx, snap, now);
    this.drawReflectivePillars(ctx, snap, now);
    this.drawWeaponPickups(ctx, snap, now);
    this.drawVortices(ctx, snap, now);
    this.drawAirdrop(ctx, snap, now);
    this.drawPickupBeams(ctx);
    this.drawAfterimages(ctx);
    this.drawBullets(ctx, snap, now);
    this.drawMuzzleFlashes(ctx);
    this.drawSpawnPillars(ctx);
    this.drawBots(ctx, snap, now);
    this.drawLightningBolts(ctx);
    this.drawSiphonBeams(ctx);
    this.drawShockwaves(ctx);
    this.drawParticles(ctx);
    this.drawImpactFlashes(ctx);
    this.drawFloatingTexts(ctx);

    ctx.restore();

    this.drawVignette(ctx, width, height);
  }

  private drawParallaxBackdrop(
    ctx: CanvasRenderingContext2D,
    width: number,
    height: number,
    now: number,
  ): void {
    ctx.save();
    for (const neb of this.nebulae) {
      const sx = width * 0.5 + (neb.x - this.camX) * neb.parallax;
      const sy = height * 0.5 + (neb.y - this.camY) * neb.parallax;
      const grad = ctx.createRadialGradient(sx, sy, 0, sx, sy, neb.radius);
      grad.addColorStop(0, neb.color);
      grad.addColorStop(1, 'rgba(0, 0, 0, 0)');
      ctx.fillStyle = grad;
      ctx.beginPath();
      ctx.arc(sx, sy, neb.radius, 0, Math.PI * 2);
      ctx.fill();
    }

    for (const star of this.stars) {
      const sx = ((width * 0.5 + (star.x - this.camX) * star.parallax) % width + width) % width;
      const sy = ((height * 0.5 + (star.y - this.camY) * star.parallax) % height + height) % height;
      const twinkle = 0.35 + 0.65 * (0.5 + 0.5 * Math.sin(now * 0.002 + star.phase));
      ctx.globalAlpha = twinkle * 0.7;
      ctx.fillStyle = star.color;
      ctx.beginPath();
      ctx.arc(sx, sy, star.r, 0, Math.PI * 2);
      ctx.fill();
    }
    ctx.restore();
  }

  private drawArenaFloor(ctx: CanvasRenderingContext2D, arenaSize: number): void {
    ctx.save();
    ctx.fillStyle = 'rgba(6, 12, 30, 0.52)';
    ctx.fillRect(0, 0, arenaSize, arenaSize);

    // Subtle sector diagonals
    ctx.strokeStyle = 'rgba(56, 189, 248, 0.045)';
    ctx.lineWidth = 2;
    ctx.beginPath();
    ctx.moveTo(0, 0);
    ctx.lineTo(arenaSize, arenaSize);
    ctx.moveTo(arenaSize, 0);
    ctx.lineTo(0, arenaSize);
    ctx.stroke();
    ctx.restore();
  }

  private drawTacticalGrid(
    ctx: CanvasRenderingContext2D,
    arenaSize: number,
    viewW: number,
    viewH: number,
  ): void {
    const step = 120;
    const halfW = (viewW * 0.5) / this.camZoom + step;
    const halfH = (viewH * 0.5) / this.camZoom + step;
    const startX = Math.max(0, Math.floor((this.camX - halfW) / step) * step);
    const endX = Math.min(arenaSize, Math.ceil((this.camX + halfW) / step) * step);
    const startY = Math.max(0, Math.floor((this.camY - halfH) / step) * step);
    const endY = Math.min(arenaSize, Math.ceil((this.camY + halfH) / step) * step);

    // Sub-grid lines
    ctx.strokeStyle = 'rgba(56, 189, 248, 0.045)';
    ctx.lineWidth = 1;
    ctx.beginPath();
    for (let x = startX; x <= endX; x += step / 2) {
      ctx.moveTo(x, startY);
      ctx.lineTo(x, endY);
    }
    for (let y = startY; y <= endY; y += step / 2) {
      ctx.moveTo(startX, y);
      ctx.lineTo(endX, y);
    }
    ctx.stroke();

    // Primary grid lines
    ctx.strokeStyle = 'rgba(56, 189, 248, 0.11)';
    ctx.lineWidth = 1.2;
    ctx.beginPath();
    for (let x = startX; x <= endX; x += step) {
      ctx.moveTo(x, startY);
      ctx.lineTo(x, endY);
    }
    for (let y = startY; y <= endY; y += step) {
      ctx.moveTo(startX, y);
      ctx.lineTo(endX, y);
    }
    ctx.stroke();

    // Tech crosshairs at intersections
    ctx.strokeStyle = 'rgba(125, 211, 252, 0.25)';
    ctx.lineWidth = 1;
    ctx.beginPath();
    for (let x = startX; x <= endX; x += step) {
      for (let y = startY; y <= endY; y += step) {
        ctx.moveTo(x - 4, y);
        ctx.lineTo(x + 4, y);
        ctx.moveTo(x, y - 4);
        ctx.lineTo(x, y + 4);
      }
    }
    ctx.stroke();

    // Shockwave reactive grid nodes
    for (const wave of this.shockwaves) {
      const gx0 = Math.max(startX, Math.floor((wave.x - wave.maxRadius) / step) * step);
      const gx1 = Math.min(endX, Math.ceil((wave.x + wave.maxRadius) / step) * step);
      const gy0 = Math.max(startY, Math.floor((wave.y - wave.maxRadius) / step) * step);
      const gy1 = Math.min(endY, Math.ceil((wave.y + wave.maxRadius) / step) * step);
      const alpha = (wave.life / wave.maxLife) * 0.85;
      ctx.fillStyle = hexToRgba(wave.color, alpha);
      for (let x = gx0; x <= gx1; x += step) {
        for (let y = gy0; y <= gy1; y += step) {
          const d = Math.hypot(x - wave.x, y - wave.y);
          if (Math.abs(d - wave.radius) < 64) {
            ctx.beginPath();
            ctx.arc(x, y, 4.2, 0, Math.PI * 2);
            ctx.fill();
          }
        }
      }
    }
  }

  private drawCenterReactor(
    ctx: CanvasRenderingContext2D,
    snap: WorldSnapshot,
    now: number,
  ): void {
    const radius = snap.center_radius;
    const cx = snap.center_x ?? snap.arena_size * 0.5;
    const cy = snap.center_y ?? snap.arena_size * 0.5;
    if (snap.next_center_x && snap.next_center_y) {
      const ncx = snap.next_center_x;
      const ncy = snap.next_center_y;
      const blink = 0.45 + 0.45 * Math.sin(now * 0.01);
      ctx.save();
      ctx.setLineDash([16, 12]);
      ctx.strokeStyle = `rgba(250, 204, 21, ${0.35 + blink * 0.45})`;
      ctx.lineWidth = 3;
      ctx.beginPath();
      ctx.arc(ncx, ncy, radius, 0, Math.PI * 2);
      ctx.stroke();
      ctx.setLineDash([]);
      ctx.fillStyle = 'rgba(254, 240, 138, 0.9)';
      ctx.font = 'bold 20px "Inter", sans-serif';
      ctx.textAlign = 'center';
      ctx.fillText(`下一高能区 · ${(snap.center_shift_sec ?? 0).toFixed(1)}s`, ncx, ncy);
      ctx.restore();
    }
    const pulse = 0.5 + 0.5 * Math.sin(now * 0.0026);

    // Rich radial reactor glow
    const grad = ctx.createRadialGradient(cx, cy, 0, cx, cy, radius * 1.12);
    grad.addColorStop(0, `rgba(250, 204, 21, ${0.14 + pulse * 0.06})`);
    grad.addColorStop(0.45, `rgba(245, 158, 11, ${0.06 + pulse * 0.03})`);
    grad.addColorStop(0.82, 'rgba(56, 189, 248, 0.04)');
    grad.addColorStop(1, 'rgba(56, 189, 248, 0)');
    ctx.fillStyle = grad;
    ctx.beginPath();
    ctx.arc(cx, cy, radius * 1.12, 0, Math.PI * 2);
    ctx.fill();

    // Sweeping radar beam inside center zone
    ctx.save();
    ctx.translate(cx, cy);
    ctx.rotate(now * 0.00055);
    const sweepGrad = ctx.createRadialGradient(0, 0, 20, 0, 0, radius);
    sweepGrad.addColorStop(0, 'rgba(253, 224, 71, 0.12)');
    sweepGrad.addColorStop(1, 'rgba(253, 224, 71, 0)');
    ctx.fillStyle = sweepGrad;
    ctx.beginPath();
    ctx.moveTo(0, 0);
    ctx.arc(0, 0, radius, 0, 0.55);
    ctx.closePath();
    ctx.fill();
    ctx.restore();

    // Outer dashed ring (clockwise)
    ctx.save();
    ctx.translate(cx, cy);
    ctx.rotate(now * 0.00018);
    ctx.setLineDash([22, 14]);
    ctx.strokeStyle = `rgba(250, 204, 21, ${0.32 + pulse * 0.18})`;
    ctx.lineWidth = 2.5;
    ctx.beginPath();
    ctx.arc(0, 0, radius, 0, Math.PI * 2);
    ctx.stroke();

    // Decorative outer tick marks
    ctx.setLineDash([]);
    ctx.strokeStyle = 'rgba(253, 224, 71, 0.35)';
    ctx.lineWidth = 2;
    for (let i = 0; i < 24; i++) {
      const a = (i / 24) * Math.PI * 2;
      ctx.beginPath();
      ctx.moveTo(Math.cos(a) * (radius - 10), Math.sin(a) * (radius - 10));
      ctx.lineTo(Math.cos(a) * (radius + 6), Math.sin(a) * (radius + 6));
      ctx.stroke();
    }
    ctx.restore();

    // Inner counter-rotating hexagon + circle
    ctx.save();
    ctx.translate(cx, cy);
    ctx.rotate(-now * 0.00032);
    ctx.strokeStyle = `rgba(56, 189, 248, ${0.22 + pulse * 0.14})`;
    ctx.lineWidth = 1.6;
    traceShape(ctx, 0, 0, radius * 0.55, 0, 'hex');
    ctx.stroke();

    ctx.strokeStyle = `rgba(250, 204, 21, ${0.24 + pulse * 0.16})`;
    ctx.beginPath();
    ctx.arc(0, 0, 62 + pulse * 10, 0, Math.PI * 2);
    ctx.stroke();
    ctx.restore();

    // Subtle zone watermark
    ctx.save();
    ctx.textAlign = 'center';
    ctx.font = '700 13px ui-monospace, monospace';
    ctx.fillStyle = 'rgba(253, 224, 71, 0.25)';
    ctx.fillText('HIGH ENERGY CORE · 2X ORBS', cx, cy + radius - 22);
    ctx.restore();
  }

  private drawStealthNebulae(ctx: CanvasRenderingContext2D, snap: WorldSnapshot, now: number): void {
    const t = now * 0.0012;
    for (let i = 0; i < snap.nebulae.length; i++) {
      const neb = snap.nebulae[i];
      const pulse = 0.5 + 0.5 * Math.sin(t * 2 + i * 1.4);

      const grad = ctx.createRadialGradient(neb.x, neb.y, neb.r * 0.1, neb.x, neb.y, neb.r);
      grad.addColorStop(0, `rgba(168, 85, 247, ${0.26 + pulse * 0.06})`);
      grad.addColorStop(0.6, `rgba(126, 34, 206, ${0.16 + pulse * 0.04})`);
      grad.addColorStop(1, 'rgba(88, 28, 135, 0)');
      ctx.fillStyle = grad;
      ctx.beginPath();
      ctx.arc(neb.x, neb.y, neb.r, 0, Math.PI * 2);
      ctx.fill();

      ctx.save();
      ctx.translate(neb.x, neb.y);
      ctx.rotate(t * (i % 2 === 0 ? 0.35 : -0.35));
      ctx.setLineDash([12, 10]);
      ctx.strokeStyle = `rgba(192, 132, 252, ${0.28 + pulse * 0.14})`;
      ctx.lineWidth = 1.8;
      ctx.beginPath();
      ctx.arc(0, 0, neb.r, 0, Math.PI * 2);
      ctx.stroke();

      ctx.setLineDash([]);
      ctx.strokeStyle = 'rgba(216, 180, 254, 0.2)';
      ctx.lineWidth = 2.2;
      ctx.beginPath();
      ctx.arc(0, 0, neb.r * 0.58, 0, Math.PI * 0.8);
      ctx.stroke();
      ctx.beginPath();
      ctx.arc(0, 0, neb.r * 0.58, Math.PI, Math.PI * 1.8);
      ctx.stroke();
      ctx.restore();

      ctx.save();
      ctx.textAlign = 'center';
      ctx.font = '700 10px ui-monospace, monospace';
      ctx.fillStyle = 'rgba(216, 180, 254, 0.36)';
      ctx.fillText('STEALTH NEBULA', neb.x, neb.y + neb.r - 14);
      ctx.restore();
    }
  }

  private drawReflectivePillars(ctx: CanvasRenderingContext2D, snap: WorldSnapshot, now: number): void {
    const t = now * 0.0016;
    for (let i = 0; i < snap.pillars.length; i++) {
      const p = snap.pillars[i];

      const halo = ctx.createRadialGradient(p.x, p.y, p.r * 0.6, p.x, p.y, p.r * 1.9);
      halo.addColorStop(0, 'rgba(56, 189, 248, 0.26)');
      halo.addColorStop(1, 'rgba(56, 189, 248, 0)');
      ctx.fillStyle = halo;
      ctx.beginPath();
      ctx.arc(p.x, p.y, p.r * 1.9, 0, Math.PI * 2);
      ctx.fill();

      ctx.save();
      const bodyGrad = ctx.createRadialGradient(p.x, p.y, 4, p.x, p.y, p.r);
      bodyGrad.addColorStop(0, 'rgba(186, 230, 253, 0.55)');
      bodyGrad.addColorStop(0.5, 'rgba(14, 116, 144, 0.65)');
      bodyGrad.addColorStop(1, 'rgba(15, 23, 42, 0.96)');
      ctx.fillStyle = bodyGrad;
      ctx.strokeStyle = '#38bdf8';
      ctx.lineWidth = 3;
      ctx.shadowColor = '#38bdf8';
      ctx.shadowBlur = 16;
      traceShape(ctx, p.x, p.y, p.r, Math.PI / 8, 'octa');
      ctx.fill();
      ctx.stroke();

      ctx.shadowBlur = 0;
      ctx.strokeStyle = 'rgba(224, 242, 254, 0.45)';
      ctx.lineWidth = 1.4;
      traceShape(ctx, p.x, p.y, p.r * 0.62, t + i, 'diamond');
      ctx.stroke();

      ctx.fillStyle = '#e0f2fe';
      ctx.beginPath();
      ctx.arc(p.x, p.y, 6.5, 0, Math.PI * 2);
      ctx.fill();
      ctx.restore();
    }
  }

  private drawWeaponPickups(ctx: CanvasRenderingContext2D, snap: WorldSnapshot, now: number): void {
    const pickups = snap.weapon_pickups ?? [];
    if (pickups.length === 0) return;
    const t = now * 0.003;

    for (const wp of pickups) {
      const meta = WEAPON_META[wp.weapon] ?? WEAPON_META[0];
      const bob = Math.sin(t * 1.6 + wp.id) * 3;
      const y = wp.y + bob;

      const halo = ctx.createRadialGradient(wp.x, y, 4, wp.x, y, 36);
      halo.addColorStop(0, hexToRgba(meta.color, 0.45));
      halo.addColorStop(1, hexToRgba(meta.color, 0));
      ctx.fillStyle = halo;
      ctx.beginPath();
      ctx.arc(wp.x, y, 36, 0, Math.PI * 2);
      ctx.fill();

      // Rotating diamond weapon crate chip
      ctx.save();
      ctx.fillStyle = 'rgba(7, 13, 30, 0.9)';
      ctx.strokeStyle = meta.color;
      ctx.lineWidth = 2.4;
      ctx.shadowColor = meta.color;
      ctx.shadowBlur = 14;
      traceShape(ctx, wp.x, y, 18, t * 0.6 + wp.id, 'diamond');
      ctx.fill();
      ctx.stroke();

      // TTL remaining ring
      ctx.shadowBlur = 0;
      const ttlRatio = Math.max(0, Math.min(1, wp.ttl / 38));
      ctx.strokeStyle = hexToRgba(meta.color, 0.7);
      ctx.lineWidth = 2;
      ctx.beginPath();
      ctx.arc(wp.x, y, 24, -Math.PI * 0.5, -Math.PI * 0.5 + Math.PI * 2 * ttlRatio);
      ctx.stroke();

      // Weapon label inside + below
      ctx.textAlign = 'center';
      ctx.font = '800 11px "Inter", "PingFang SC", sans-serif';
      ctx.fillStyle = '#ffffff';
      ctx.fillText(meta.short, wp.x, y + 4);
      ctx.restore();
    }
  }

  private drawVortices(ctx: CanvasRenderingContext2D, snap: WorldSnapshot, now: number): void {
    const vortices = snap.vortices ?? [];
    if (vortices.length === 0) return;
    const t = now * 0.004;

    for (const v of vortices) {
      const fade = Math.min(1, v.ttl / 0.5);
      ctx.save();
      ctx.globalAlpha = fade;

      const isFire = v.kind === 1;
      const disc = ctx.createRadialGradient(v.x, v.y, 6, v.x, v.y, v.r);
      if (isFire) {
        disc.addColorStop(0, 'rgba(255, 237, 213, 0.52)');
        disc.addColorStop(0.32, 'rgba(249, 115, 22, 0.45)');
        disc.addColorStop(0.72, 'rgba(244, 63, 94, 0.26)');
        disc.addColorStop(1, 'rgba(244, 63, 94, 0)');
      } else {
        disc.addColorStop(0, 'rgba(15, 5, 35, 0.96)');
        disc.addColorStop(0.28, 'rgba(126, 34, 206, 0.55)');
        disc.addColorStop(0.68, 'rgba(168, 85, 247, 0.22)');
        disc.addColorStop(1, 'rgba(168, 85, 247, 0)');
      }
      ctx.fillStyle = disc;
      ctx.beginPath();
      ctx.arc(v.x, v.y, v.r, 0, Math.PI * 2);
      ctx.fill();

      ctx.translate(v.x, v.y);
      ctx.rotate((isFire ? -t * 1.1 : t * 1.4) + v.id);
      ctx.strokeStyle = isFire ? 'rgba(253, 186, 116, 0.75)' : 'rgba(216, 180, 254, 0.65)';
      ctx.lineWidth = 2.4;
      for (let arm = 0; arm < 3; arm++) {
        const base = (arm / 3) * Math.PI * 2;
        ctx.beginPath();
        ctx.arc(0, 0, v.r * 0.68, base, base + 1.15);
        ctx.stroke();
      }
      ctx.rotate(-t * 2.5);
      ctx.strokeStyle = 'rgba(192, 132, 252, 0.85)';
      ctx.lineWidth = 2;
      for (let arm = 0; arm < 3; arm++) {
        const base = (arm / 3) * Math.PI * 2;
        ctx.beginPath();
        ctx.arc(0, 0, v.r * 0.36, base, base + 1.3);
        ctx.stroke();
      }

      ctx.fillStyle = '#090214';
      ctx.strokeStyle = '#e9d5ff';
      ctx.lineWidth = 2.2;
      ctx.beginPath();
      ctx.arc(0, 0, 14 + Math.sin(t * 2.4) * 2, 0, Math.PI * 2);
      ctx.fill();
      ctx.stroke();
      ctx.restore();
    }
  }

  private drawAirdrop(ctx: CanvasRenderingContext2D, snap: WorldSnapshot, now: number): void {
    const ad = snap.airdrop;
    if (!ad) return;
    const t = now * 0.003;

    if (ad.state === 1) {
      const pulse = 0.5 + 0.5 * Math.sin(now * 0.012);
      ctx.save();
      ctx.translate(ad.x, ad.y);
      ctx.rotate(t * 0.7);
      ctx.strokeStyle = `rgba(250, 204, 21, ${0.45 + pulse * 0.45})`;
      ctx.lineWidth = 3;
      ctx.setLineDash([14, 8]);
      ctx.beginPath();
      ctx.arc(0, 0, 74 - pulse * 10, 0, Math.PI * 2);
      ctx.stroke();

      ctx.rotate(-t * 1.4);
      ctx.setLineDash([]);
      ctx.strokeStyle = 'rgba(253, 224, 71, 0.75)';
      ctx.lineWidth = 2;
      traceShape(ctx, 0, 0, 34, 0, 'diamond');
      ctx.stroke();
      ctx.restore();

      ctx.save();
      ctx.textAlign = 'center';
      ctx.font = '800 13px ui-monospace, monospace';
      ctx.fillStyle = '#fde047';
      ctx.shadowColor = '#f59e0b';
      ctx.shadowBlur = 10;
      ctx.fillText(`STAR AIRDROP · ${ad.timer.toFixed(1)}s`, ad.x, ad.y - 84);
      ctx.restore();
    } else if (ad.state === 2) {
      const pulse = 1 + Math.sin(now * 0.008) * 0.06;
      const r = ad.r * pulse;

      const glow = ctx.createRadialGradient(ad.x, ad.y, 6, ad.x, ad.y, r * 2.8);
      glow.addColorStop(0, 'rgba(253, 224, 71, 0.52)');
      glow.addColorStop(0.5, 'rgba(245, 158, 11, 0.18)');
      glow.addColorStop(1, 'rgba(245, 158, 11, 0)');
      ctx.fillStyle = glow;
      ctx.beginPath();
      ctx.arc(ad.x, ad.y, r * 2.8, 0, Math.PI * 2);
      ctx.fill();

      ctx.save();
      ctx.fillStyle = 'rgba(250, 204, 21, 0.35)';
      ctx.strokeStyle = '#fde047';
      ctx.lineWidth = 3.5;
      ctx.shadowColor = '#facc15';
      ctx.shadowBlur = 22;
      traceShape(ctx, ad.x, ad.y, r, t * 0.45, 'octa');
      ctx.fill();
      ctx.stroke();

      ctx.strokeStyle = '#ffffff';
      ctx.lineWidth = 1.8;
      traceShape(ctx, ad.x, ad.y, r * 0.58, -t * 0.8, 'star');
      ctx.stroke();
      ctx.restore();

      const hpRatio = Math.max(0, Math.min(1, ad.hp / ad.max_hp));
      ctx.save();
      ctx.strokeStyle = 'rgba(15, 23, 42, 0.75)';
      ctx.lineWidth = 5;
      ctx.beginPath();
      ctx.arc(ad.x, ad.y, r + 11, 0, Math.PI * 2);
      ctx.stroke();

      ctx.strokeStyle = '#fde047';
      ctx.lineWidth = 4;
      ctx.beginPath();
      ctx.arc(ad.x, ad.y, r + 11, -Math.PI * 0.5, -Math.PI * 0.5 + Math.PI * 2 * hpRatio);
      ctx.stroke();

      ctx.textAlign = 'center';
      ctx.font = '800 12px ui-monospace, monospace';
      ctx.fillStyle = '#fef08a';
      ctx.fillText(`星核宝箱 ${Math.ceil(ad.hp)}`, ad.x, ad.y - r - 20);
      ctx.restore();
    }
  }

  private drawArenaBorder(ctx: CanvasRenderingContext2D, arenaSize: number, now: number): void {
    ctx.save();
    const pulse = 0.6 + 0.25 * Math.sin(now * 0.004);
    ctx.strokeStyle = `rgba(56, 189, 248, ${pulse})`;
    ctx.lineWidth = 4;
    ctx.shadowColor = '#38bdf8';
    ctx.shadowBlur = 22;
    ctx.strokeRect(0, 0, arenaSize, arenaSize);

    ctx.shadowBlur = 0;
    ctx.strokeStyle = 'rgba(244, 63, 94, 0.35)';
    ctx.lineWidth = 2;
    ctx.setLineDash([16, 12]);
    ctx.strokeRect(-14, -14, arenaSize + 28, arenaSize + 28);
    ctx.restore();
  }

  private drawOrbs(ctx: CanvasRenderingContext2D, snap: WorldSnapshot, now: number): void {
    const t = now * 0.004;
    ctx.save();
    ctx.globalCompositeOperation = 'lighter';
    for (const orb of snap.orbs) {
      const baseR = orb.rich ? Math.min(13.5, 6 + Math.sqrt(orb.v) * 0.9) : 4.5 + orb.v * 0.13;
      const pulse = 1 + Math.sin(t * 1.4 + orb.id * 0.7) * 0.15;
      const r = baseR * pulse;
      const rot = t * (orb.rich ? 0.8 : 0.45) + orb.id;

      // Soft outer halo
      ctx.fillStyle = orb.rich ? 'rgba(250, 204, 21, 0.32)' : 'rgba(56, 189, 248, 0.26)';
      ctx.beginPath();
      ctx.arc(orb.x, orb.y, r * 2.3, 0, Math.PI * 2);
      ctx.fill();

      // Rotating crystal body
      ctx.fillStyle = orb.rich ? '#fde047' : '#38bdf8';
      traceShape(ctx, orb.x, orb.y, r, rot, orb.rich ? 'hex' : 'diamond');
      ctx.fill();

      // Bright inner core
      ctx.fillStyle = '#ffffff';
      ctx.beginPath();
      ctx.arc(orb.x, orb.y, r * 0.42, 0, Math.PI * 2);
      ctx.fill();

      if (orb.rich) {
        ctx.strokeStyle = 'rgba(254, 240, 138, 0.6)';
        ctx.lineWidth = 1.2;
        ctx.beginPath();
        ctx.arc(orb.x, orb.y, r * 1.55, rot, rot + Math.PI * 1.2);
        ctx.stroke();
      }
    }
    ctx.restore();
  }

  private drawPickupBeams(ctx: CanvasRenderingContext2D): void {
    ctx.save();
    ctx.globalCompositeOperation = 'lighter';
    for (const beam of this.pickupBeams) {
      const alpha = beam.life / beam.maxLife;
      const grad = ctx.createLinearGradient(beam.sx, beam.sy, beam.tx, beam.ty);
      grad.addColorStop(0, hexToRgba(beam.color, 0));
      grad.addColorStop(1, hexToRgba(beam.color, alpha * 0.95));
      ctx.strokeStyle = grad;
      ctx.lineWidth = 3 * alpha;
      ctx.beginPath();
      ctx.moveTo(beam.sx, beam.sy);
      ctx.lineTo(beam.tx, beam.ty);
      ctx.stroke();
    }
    ctx.restore();
  }

  private drawAfterimages(ctx: CanvasRenderingContext2D): void {
    ctx.save();
    ctx.globalCompositeOperation = 'lighter';
    for (const ghost of this.afterimages) {
      const alpha = (ghost.life / ghost.maxLife) * 0.42;
      ctx.fillStyle = hexToRgba(ghost.color, alpha);
      ctx.strokeStyle = hexToRgba(ghost.color, alpha * 1.5);
      ctx.lineWidth = 2;
      traceShape(ctx, ghost.x, ghost.y, ghost.r * 0.96, ghost.aim, ghost.shape);
      ctx.fill();
      ctx.stroke();
    }
    ctx.restore();
  }

  private drawBullets(ctx: CanvasRenderingContext2D, snap: WorldSnapshot, now: number): void {
    const extrap = Math.min(0.155, (now - this.lastSnapshotTime) / 1000);
    ctx.save();
    ctx.globalCompositeOperation = 'lighter';
    for (const b of snap.bullets) {
      const x = b.x + b.vx * extrap;
      const y = b.y + b.vy * extrap;
      const tailTime = b.heavy ? 0.08 : 0.052;
      const tailX = x - b.vx * tailTime;
      const tailY = y - b.vy * tailTime;
      const ang = Math.atan2(b.vy, b.vx);

      if (b.weapon === 2) {
        // Railgun piercing long beam
        const beamTailX = x - b.vx * 0.085;
        const beamTailY = y - b.vy * 0.085;
        const grad = ctx.createLinearGradient(beamTailX, beamTailY, x, y);
        grad.addColorStop(0, 'rgba(103, 232, 249, 0)');
        grad.addColorStop(0.5, 'rgba(103, 232, 249, 0.9)');
        grad.addColorStop(1, '#ffffff');
        ctx.strokeStyle = grad;
        ctx.lineWidth = 10;
        ctx.lineCap = 'round';
        ctx.beginPath();
        ctx.moveTo(beamTailX, beamTailY);
        ctx.lineTo(x, y);
        ctx.stroke();

        ctx.strokeStyle = '#ffffff';
        ctx.lineWidth = 3.5;
        ctx.beginPath();
        ctx.moveTo(beamTailX * 0.3 + x * 0.7, beamTailY * 0.3 + y * 0.7);
        ctx.lineTo(x, y);
        ctx.stroke();
      } else if (b.weapon === 15) {
        const pulse = 1 + Math.sin(now * 0.03 + b.id) * 0.22;
        const glow = ctx.createRadialGradient(x, y, 3, x, y, 26 * pulse);
        glow.addColorStop(0, '#ffffff');
        glow.addColorStop(0.35, '#fb923c');
        glow.addColorStop(0.7, 'rgba(239, 68, 68, 0.55)');
        glow.addColorStop(1, 'rgba(0,0,0,0)');
        ctx.fillStyle = glow;
        ctx.beginPath();
        ctx.arc(x, y, 26 * pulse, 0, Math.PI * 2);
        ctx.fill();
        ctx.strokeStyle = '#fde047';
        ctx.lineWidth = 2;
        ctx.beginPath();
        ctx.arc(x, y, 14 * pulse, now * 0.012, now * 0.012 + Math.PI * 1.3);
        ctx.stroke();
      } else if (b.weapon === 17) {
        const pulse = 1 + Math.sin(now * 0.035 + b.id) * 0.2;
        const glow = ctx.createRadialGradient(x, y, 2, x, y, 22 * pulse);
        glow.addColorStop(0, '#fff7ed');
        glow.addColorStop(0.35, '#fb7185');
        glow.addColorStop(0.75, 'rgba(249, 115, 22, 0.45)');
        glow.addColorStop(1, 'rgba(0,0,0,0)');
        ctx.fillStyle = glow;
        ctx.beginPath();
        ctx.arc(x, y, 22 * pulse, 0, Math.PI * 2);
        ctx.fill();
        ctx.strokeStyle = 'rgba(253, 186, 116, 0.85)';
        ctx.lineWidth = 4;
        ctx.beginPath();
        ctx.moveTo(tailX, tailY);
        ctx.lineTo(x, y);
        ctx.stroke();
      } else if (b.weapon === 1) {
        const grad = ctx.createLinearGradient(tailX, tailY, x, y);
        grad.addColorStop(0, 'rgba(249, 115, 22, 0)');
        grad.addColorStop(0.6, '#fb923c');
        grad.addColorStop(1, '#fef08a');
        ctx.strokeStyle = grad;
        ctx.lineWidth = 6.5;
        ctx.lineCap = 'round';
        ctx.beginPath();
        ctx.moveTo(tailX, tailY);
        ctx.lineTo(x, y);
        ctx.stroke();
      } else if (b.weapon === 3) {
        ctx.strokeStyle = 'rgba(232, 121, 249, 0.75)';
        ctx.lineWidth = 4.5;
        ctx.lineCap = 'round';
        ctx.beginPath();
        ctx.moveTo(tailX, tailY);
        ctx.lineTo(x, y);
        ctx.stroke();
        ctx.save();
        ctx.translate(x, y);
        ctx.rotate(ang);
        ctx.fillStyle = '#ffffff';
        ctx.beginPath();
        ctx.moveTo(10, 0);
        ctx.lineTo(-4, 5);
        ctx.lineTo(-4, -5);
        ctx.closePath();
        ctx.fill();
        ctx.restore();
      } else if (b.weapon === 7) {
        const glow = ctx.createRadialGradient(x, y, 2, x, y, 16);
        glow.addColorStop(0, '#ffffff');
        glow.addColorStop(0.45, '#60a5fa');
        glow.addColorStop(1, 'rgba(96, 165, 250, 0)');
        ctx.fillStyle = glow;
        ctx.beginPath();
        ctx.arc(x, y, 16, 0, Math.PI * 2);
        ctx.fill();
        ctx.strokeStyle = '#bfdbfe';
        ctx.lineWidth = 1.6;
        ctx.beginPath();
        ctx.arc(x, y, 9 + Math.sin(now * 0.06 + b.id) * 3, 0, Math.PI * 2);
        ctx.stroke();
      } else if (b.weapon === 11) {
        ctx.strokeStyle = '#fef08a';
        ctx.lineWidth = 3;
        ctx.lineCap = 'round';
        ctx.beginPath();
        ctx.moveTo(x - b.vx * 0.075, y - b.vy * 0.075);
        ctx.lineTo(x, y);
        ctx.stroke();
      } else if (b.weapon === 4 || b.weapon === 6) {
        const orbColor = b.weapon === 6 ? '#fb923c' : '#84cc16';
        const pulse = 1 + Math.sin(now * 0.02 + b.id) * 0.16;
        const orbGlow = ctx.createRadialGradient(x, y, 2, x, y, 18 * pulse);
        orbGlow.addColorStop(0, '#ffffff');
        orbGlow.addColorStop(0.45, orbColor);
        orbGlow.addColorStop(1, hexToRgba(orbColor, 0));
        ctx.fillStyle = orbGlow;
        ctx.beginPath();
        ctx.arc(x, y, 18 * pulse, 0, Math.PI * 2);
        ctx.fill();
      } else if (b.weapon === 5) {
        ctx.save();
        ctx.translate(x, y);
        ctx.rotate(now * 0.022 + b.id);
        ctx.strokeStyle = '#2dd4bf';
        ctx.fillStyle = 'rgba(45, 212, 191, 0.55)';
        ctx.lineWidth = 2.4;
        for (let k = 0; k < 3; k++) {
          ctx.rotate((Math.PI * 2) / 3);
          ctx.beginPath();
          ctx.moveTo(0, 0);
          ctx.quadraticCurveTo(b.r * 0.9, -b.r * 0.75, b.r * 1.5, 0);
          ctx.quadraticCurveTo(b.r * 0.65, b.r * 0.3, 0, 0);
          ctx.fill();
          ctx.stroke();
        }
        ctx.fillStyle = '#ffffff';
        ctx.beginPath();
        ctx.arc(0, 0, 3.2, 0, Math.PI * 2);
        ctx.fill();
        ctx.restore();
      } else if (b.weapon === 8) {
        ctx.save();
        ctx.translate(x, y);
        ctx.rotate(ang);
        ctx.fillStyle = '#f43f5e';
        ctx.strokeStyle = '#ffe4e6';
        ctx.lineWidth = 1.8;
        ctx.beginPath();
        ctx.moveTo(b.r * 2.1, 0);
        ctx.lineTo(-b.r * 1.1, b.r * 0.95);
        ctx.lineTo(-b.r * 0.55, 0);
        ctx.lineTo(-b.r * 1.1, -b.r * 0.95);
        ctx.closePath();
        ctx.fill();
        ctx.stroke();
        ctx.restore();
      } else if (b.weapon === 10) {
        const grad = ctx.createLinearGradient(tailX, tailY, x, y);
        grad.addColorStop(0, 'rgba(253, 224, 71, 0)');
        grad.addColorStop(1, 'rgba(253, 224, 71, 0.95)');
        ctx.strokeStyle = grad;
        ctx.lineWidth = b.r * 1.5;
        ctx.lineCap = 'round';
        ctx.beginPath();
        ctx.moveTo(tailX, tailY);
        ctx.lineTo(x, y);
        ctx.stroke();

        ctx.fillStyle = '#fef08a';
        ctx.beginPath();
        ctx.arc(x, y, b.r * 1.15, 0, Math.PI * 2);
        ctx.fill();
        ctx.fillStyle = '#ffffff';
        ctx.beginPath();
        ctx.arc(x, y, b.r * 0.55, 0, Math.PI * 2);
        ctx.fill();
      } else if (b.weapon === 12) {
        const blink = 0.55 + 0.45 * Math.sin(now * 0.018 + b.id);
        ctx.save();
        ctx.strokeStyle = `rgba(239, 68, 68, ${0.32 + blink * 0.35})`;
        ctx.lineWidth = 1.5;
        ctx.setLineDash([6, 5]);
        ctx.beginPath();
        ctx.arc(x, y, 52, 0, Math.PI * 2);
        ctx.stroke();
        ctx.setLineDash([]);

        ctx.fillStyle = `rgba(239, 68, 68, ${0.45 + blink * 0.4})`;
        ctx.strokeStyle = '#fca5a5';
        ctx.lineWidth = 2;
        traceShape(ctx, x, y, b.r, now * 0.002 + b.id, 'octa');
        ctx.fill();
        ctx.stroke();

        ctx.fillStyle = '#ffffff';
        ctx.beginPath();
        ctx.arc(x, y, 3.2 * blink + 1.5, 0, Math.PI * 2);
        ctx.fill();
        ctx.restore();
      } else if (b.weapon === 13) {
        const glow = ctx.createRadialGradient(x, y, 2, x, y, 20);
        glow.addColorStop(0, '#090214');
        glow.addColorStop(0.5, '#a855f7');
        glow.addColorStop(1, 'rgba(168, 85, 247, 0)');
        ctx.fillStyle = glow;
        ctx.beginPath();
        ctx.arc(x, y, 20, 0, Math.PI * 2);
        ctx.fill();
      } else if (b.weapon === 14) {
        ctx.save();
        ctx.translate(x, y);
        ctx.rotate(ang);
        ctx.strokeStyle = '#ec4899';
        ctx.lineWidth = 3;
        ctx.beginPath();
        ctx.moveTo(b.r * 1.9, 0);
        ctx.lineTo(-b.r * 1.4, b.r * 0.7);
        ctx.moveTo(b.r * 1.9, 0);
        ctx.lineTo(-b.r * 1.4, -b.r * 0.7);
        ctx.stroke();
        ctx.fillStyle = '#fbcfe8';
        ctx.beginPath();
        ctx.arc(b.r * 0.5, 0, 3.4, 0, Math.PI * 2);
        ctx.fill();
        ctx.restore();
      } else if (b.heavy) {
        const heavyScale = Math.max(1, b.r / 12);
        const grad = ctx.createLinearGradient(tailX, tailY, x, y);
        grad.addColorStop(0, hexToRgba(b.color, 0));
        grad.addColorStop(0.55, hexToRgba(b.color, 0.85));
        grad.addColorStop(1, '#ffffff');
        ctx.strokeStyle = grad;
        ctx.lineWidth = 20 * heavyScale;
        ctx.lineCap = 'round';
        ctx.beginPath();
        ctx.moveTo(tailX, tailY);
        ctx.lineTo(x, y);
        ctx.stroke();

        const orbGlow = ctx.createRadialGradient(x, y, 2, x, y, 24 * heavyScale);
        orbGlow.addColorStop(0, '#ffffff');
        orbGlow.addColorStop(0.45, b.color);
        orbGlow.addColorStop(1, hexToRgba(b.color, 0));
        ctx.fillStyle = orbGlow;
        ctx.beginPath();
        ctx.arc(x, y, 24 * heavyScale, 0, Math.PI * 2);
        ctx.fill();
      } else {
        const lightScale = Math.max(0.85, b.r / 5.5);
        const grad = ctx.createLinearGradient(tailX, tailY, x, y);
        grad.addColorStop(0, hexToRgba(b.color, 0));
        grad.addColorStop(0.7, hexToRgba(b.bounced ? '#7dd3fc' : b.color, 0.78));
        grad.addColorStop(1, '#ffffff');
        ctx.strokeStyle = grad;
        ctx.lineWidth = 7.5 * lightScale;
        ctx.lineCap = 'round';
        ctx.beginPath();
        ctx.moveTo(tailX, tailY);
        ctx.lineTo(x, y);
        ctx.stroke();

        ctx.save();
        ctx.translate(x, y);
        ctx.rotate(ang);
        ctx.fillStyle = '#ffffff';
        ctx.beginPath();
        ctx.moveTo(8 * lightScale, 0);
        ctx.lineTo(-4 * lightScale, 3.6 * lightScale);
        ctx.lineTo(-4 * lightScale, -3.6 * lightScale);
        ctx.closePath();
        ctx.fill();
        ctx.restore();
      }
    }
    ctx.restore();
  }

  private drawMuzzleFlashes(ctx: CanvasRenderingContext2D): void {
    ctx.save();
    ctx.globalCompositeOperation = 'lighter';
    for (const mf of this.muzzleFlashes) {
      const t = mf.life / mf.maxLife;
      ctx.save();
      ctx.translate(mf.x, mf.y);
      ctx.rotate(mf.angle);
      ctx.fillStyle = hexToRgba(mf.color, t * 0.85);
      ctx.beginPath();
      ctx.ellipse(6, 0, 14 * t, 6 * t, 0, 0, Math.PI * 2);
      ctx.fill();
      ctx.fillStyle = `rgba(255,255,255,${t})`;
      ctx.beginPath();
      ctx.arc(2, 0, 5 * t, 0, Math.PI * 2);
      ctx.fill();
      ctx.restore();
    }
    ctx.restore();
  }

  private drawSpawnPillars(ctx: CanvasRenderingContext2D): void {
    ctx.save();
    ctx.globalCompositeOperation = 'lighter';
    for (const pillar of this.spawnPillars) {
      const t = pillar.life / pillar.maxLife;
      const w = 44 * t;
      const grad = ctx.createLinearGradient(pillar.x, pillar.y - 320, pillar.x, pillar.y + 40);
      grad.addColorStop(0, hexToRgba(pillar.color, 0));
      grad.addColorStop(0.7, hexToRgba(pillar.color, 0.6 * t));
      grad.addColorStop(1, hexToRgba('#ffffff', 0.9 * t));
      ctx.fillStyle = grad;
      ctx.fillRect(pillar.x - w * 0.5, pillar.y - 320, w, 360);
    }
    ctx.restore();
  }

  private drawBots(ctx: CanvasRenderingContext2D, snap: WorldSnapshot, now: number): void {
    for (const bot of snap.bots) {
      const fx = this.botFx.get(bot.id);
      const x = fx ? fx.renderX : bot.x;
      const y = fx ? fx.renderY : bot.y;
      const aim = fx ? fx.renderAim : bot.aim;
      const baseR = fx ? fx.renderR : bot.r;
      const r = baseR * (1 + (fx ? fx.eatPulse * 0.17 : 0));
      const recoil = fx ? fx.recoil : 0;
      const hitPunch = fx ? fx.hitPunch : 0;
      const rx = x - Math.cos(aim) * recoil + (fx ? fx.hitJitterX : 0);
      const ry = y - Math.sin(aim) * recoil + (fx ? fx.hitJitterY : 0);
      const isMine = this.myBotIds.has(bot.id);
      const isFollowed = this.followBotId === bot.id;
      const hitFlashing = Boolean(fx && fx.hitFlash > 0);

      if (bot.charge > 0.02) {
        const muzzleX = rx + Math.cos(aim) * (r + 12);
        const muzzleY = ry + Math.sin(aim) * (r + 12);
        ctx.save();
        ctx.globalCompositeOperation = 'lighter';
        ctx.strokeStyle = hexToRgba(bot.color, 0.18 + bot.charge * 0.55);
        ctx.lineWidth = 1.5 + bot.charge * 2.5;
        ctx.setLineDash([10, 6]);
        ctx.beginPath();
        ctx.moveTo(muzzleX, muzzleY);
        ctx.lineTo(muzzleX + Math.cos(aim) * 440, muzzleY + Math.sin(aim) * 440);
        ctx.stroke();

        ctx.setLineDash([]);
        const orbR = 4 + bot.charge * 11;
        const chargeGrad = ctx.createRadialGradient(muzzleX, muzzleY, 1, muzzleX, muzzleY, orbR * 2);
        chargeGrad.addColorStop(0, '#ffffff');
        chargeGrad.addColorStop(0.5, bot.color);
        chargeGrad.addColorStop(1, hexToRgba(bot.color, 0));
        ctx.fillStyle = chargeGrad;
        ctx.beginPath();
        ctx.arc(muzzleX, muzzleY, orbR * 2, 0, Math.PI * 2);
        ctx.fill();
        ctx.restore();
      }

      ctx.save();
      if (bot.stealthed) {
        ctx.globalAlpha = 0.44;
      }

      // Ambient neon aura
      const aura = ctx.createRadialGradient(rx, ry, r * 0.25, rx, ry, r * 2.4);
      aura.addColorStop(0, hexToRgba(bot.color, bot.is_leader ? 0.42 : 0.26));
      aura.addColorStop(0.6, hexToRgba(bot.color, 0.08));
      aura.addColorStop(1, hexToRgba(bot.color, 0));
      ctx.fillStyle = aura;
      ctx.beginPath();
      ctx.arc(rx, ry, r * 2.4, 0, Math.PI * 2);
      ctx.fill();

      // Kill-streak blazing ring (3+ 锋芒 / 6+ 主宰 / 10+ 超神)
      const streak = bot.streak ?? 0;
      if (streak >= 3) {
        const streakColor = streak >= 10 ? '#fde047' : streak >= 6 ? '#f97316' : '#fb923c';
        const rot = now * (streak >= 10 ? 0.0045 : 0.0028);
        ctx.save();
        ctx.globalCompositeOperation = 'lighter';
        ctx.strokeStyle = hexToRgba(streakColor, streak >= 10 ? 0.9 : 0.65);
        ctx.lineWidth = streak >= 10 ? 3.2 : 2.2;
        ctx.setLineDash(streak >= 10 ? [12, 6] : [8, 8]);
        ctx.beginPath();
        ctx.arc(rx, ry, r + 11, rot, rot + Math.PI * 2);
        ctx.stroke();
        if (streak >= 10) {
          ctx.setLineDash([6, 10]);
          ctx.strokeStyle = 'rgba(251, 113, 133, 0.8)';
          ctx.lineWidth = 2.2;
          ctx.beginPath();
          ctx.arc(rx, ry, r + 16, -rot * 1.3, -rot * 1.3 + Math.PI * 2);
          ctx.stroke();
        }
        ctx.restore();
      }

      // Server-synced orbiting shield satellites (intercept light rounds)
      if (bot.orbit_slots > 0) {
        const orbitR = r + 16;
        ctx.save();
        ctx.strokeStyle = hexToRgba(bot.color, 0.16);
        ctx.lineWidth = 1;
        ctx.beginPath();
        ctx.arc(rx, ry, orbitR, 0, Math.PI * 2);
        ctx.stroke();

        for (let i = 0; i < bot.orbit_slots; i++) {
          const a = (fx ? fx.renderOrbitAngle : bot.orbit_angle) + (i / bot.orbit_slots) * Math.PI * 2;
          const sx = rx + Math.cos(a) * orbitR;
          const sy = ry + Math.sin(a) * orbitR;
          const active = (bot.orbit_mask & (1 << i)) !== 0;

          if (active) {
            ctx.save();
            ctx.globalCompositeOperation = 'lighter';
            const satColor = bot.is_leader ? '#fde047' : bot.color;
            ctx.fillStyle = hexToRgba(satColor, 0.4);
            ctx.beginPath();
            ctx.arc(sx, sy, 10, 0, Math.PI * 2);
            ctx.fill();

            ctx.fillStyle = '#ffffff';
            ctx.strokeStyle = satColor;
            ctx.lineWidth = 2;
            traceShape(ctx, sx, sy, 6.2, a, 'hex');
            ctx.fill();
            ctx.stroke();
            ctx.restore();
          } else {
            ctx.strokeStyle = 'rgba(148, 163, 184, 0.35)';
            ctx.lineWidth = 1.2;
            ctx.setLineDash([2, 3]);
            ctx.beginPath();
            ctx.arc(sx, sy, 5, 0, Math.PI * 2);
            ctx.stroke();
            ctx.setLineDash([]);
          }
        }
        ctx.restore();
      }

      // Dash cooldown arc
      const dashReadyRatio = Math.max(0, Math.min(1, 1 - bot.dash_cd / bot.dash_max));
      ctx.strokeStyle =
        dashReadyRatio >= 0.99 ? hexToRgba(bot.color, 0.78) : 'rgba(148, 163, 184, 0.22)';
      ctx.lineWidth = 2.6;
      ctx.beginPath();
      ctx.arc(rx, ry, r + 7, -Math.PI * 0.5, -Math.PI * 0.5 + Math.PI * 2 * dashReadyRatio);
      ctx.stroke();

      // Detailed ship hull + cannon + inner armor
      drawShipBody(
        ctx,
        rx,
        ry,
        r * (1 + hitPunch * 0.16),
        aim,
        bot.color,
        bot.shape,
        hitFlashing,
        bot.is_leader || isMine,
        now,
        bot.twin_cannon,
        bot.weapon,
        bot.weapon_lv ?? 1,
      );
      ctx.restore();

      if (bot.stealthed) {
        ctx.save();
        ctx.strokeStyle = 'rgba(216, 180, 254, 0.65)';
        ctx.lineWidth = 1.5;
        ctx.setLineDash([4, 6]);
        ctx.beginPath();
        ctx.arc(rx, ry, r + 11, -now * 0.002, -now * 0.002 + Math.PI * 2);
        ctx.stroke();
        ctx.restore();
      }

      // Low energy warning pulse
      if (bot.energy < 42) {
        const warn = 0.35 + 0.45 * Math.sin(now * 0.02);
        ctx.strokeStyle = `rgba(244, 63, 94, ${warn})`;
        ctx.lineWidth = 2;
        ctx.beginPath();
        ctx.arc(rx, ry, r + 3, 0, Math.PI * 2);
        ctx.stroke();
      }

      // Spawn shield bubble
      if (bot.shield > 0) {
        const pulse = 0.55 + 0.35 * Math.sin(now * 0.015);
        ctx.save();
        ctx.strokeStyle = `rgba(125, 211, 252, ${pulse})`;
        ctx.fillStyle = 'rgba(56, 189, 248, 0.12)';
        ctx.lineWidth = 2.2;
        ctx.setLineDash([8, 5]);
        ctx.beginPath();
        ctx.arc(rx, ry, r + 14, 0, Math.PI * 2);
        ctx.fill();
        ctx.stroke();
        ctx.restore();
      }

      // Highlight reticle for followed or own bot
      if (isMine || isFollowed) {
        ctx.save();
        ctx.strokeStyle = isMine ? '#fde047' : 'rgba(255, 255, 255, 0.75)';
        ctx.lineWidth = 1.6;
        ctx.setLineDash([5, 6]);
        ctx.beginPath();
        ctx.arc(rx, ry, r + 19, now * 0.002, now * 0.002 + Math.PI * 2);
        ctx.stroke();
        ctx.restore();
      }

      // Leader floating crown
      if (bot.is_leader) {
        const bob = Math.sin(now * 0.006) * 3.5;
        drawCrown(ctx, rx, ry - r - 22 + bob);
      }

      // Nameplate & energy readout
      ctx.save();
      ctx.textAlign = 'center';
      ctx.font = '600 13px "Inter", "PingFang SC", sans-serif';
      const label = bot.name;
      ctx.fillStyle = 'rgba(2, 6, 23, 0.76)';
      const textW = ctx.measureText(label).width + 16;
      ctx.beginPath();
      ctx.roundRect(rx - textW * 0.5, ry + r + 13, textW, 20, 6);
      ctx.fill();

      ctx.fillStyle = isMine ? '#fde047' : '#f1f5f9';
      ctx.fillText(label, rx, ry + r + 27);

      ctx.font = '700 11px ui-monospace, monospace';
      const weaponMeta = bot.weapon > 0 ? WEAPON_META[bot.weapon] : null;
      const lv = bot.weapon_lv ?? 1;
      if (weaponMeta) {
        ctx.fillStyle = WEAPON_LEVEL_COLORS[lv] ?? weaponMeta.color;
        ctx.fillText(
          `${Math.round(bot.energy)} · ${weaponMeta.short} Lv${lv}`,
          rx,
          ry + r + 43,
        );
      } else {
        ctx.fillStyle = hexToRgba(bot.color, 0.95);
        ctx.fillText(
          lv >= 5 ? `${Math.round(bot.energy)} · Lv5` : `${Math.round(bot.energy)}`,
          rx,
          ry + r + 43,
        );
      }
      ctx.restore();
    }
  }

  private drawLightningBolts(ctx: CanvasRenderingContext2D): void {
    if (this.lightningBolts.length === 0) return;
    ctx.save();
    ctx.globalCompositeOperation = 'lighter';
    for (const bolt of this.lightningBolts) {
      if (bolt.points.length < 2) continue;
      const alpha = Math.max(0, bolt.life / bolt.maxLife);
      ctx.strokeStyle = hexToRgba(bolt.color, alpha * 0.95);
      ctx.lineWidth = 4.5 * alpha;
      ctx.lineJoin = 'round';
      ctx.beginPath();
      for (let i = 0; i < bolt.points.length - 1; i++) {
        const [x0, y0] = bolt.points[i];
        const [x1, y1] = bolt.points[i + 1];
        const segs = 4;
        if (i === 0) ctx.moveTo(x0, y0);
        for (let s = 1; s < segs; s++) {
          const ratio = s / segs;
          const jitter = (Math.sin(i * 19 + s * 37 + bolt.life * 140) * 14);
          const nx = -(y1 - y0);
          const ny = x1 - x0;
          const len = Math.hypot(nx, ny) || 1;
          ctx.lineTo(
            x0 + (x1 - x0) * ratio + (nx / len) * jitter,
            y0 + (y1 - y0) * ratio + (ny / len) * jitter,
          );
        }
        ctx.lineTo(x1, y1);
      }
      ctx.stroke();

      ctx.strokeStyle = `rgba(255, 255, 255, ${alpha})`;
      ctx.lineWidth = 1.6 * alpha;
      ctx.stroke();
    }
    ctx.restore();
  }

  private drawSiphonBeams(ctx: CanvasRenderingContext2D): void {
    if (this.siphonBeams.length === 0) return;
    ctx.save();
    ctx.globalCompositeOperation = 'lighter';
    for (const beam of this.siphonBeams) {
      const alpha = Math.max(0, beam.life / beam.maxLife);
      const grad = ctx.createLinearGradient(beam.sx, beam.sy, beam.tx, beam.ty);
      grad.addColorStop(0, `rgba(236, 72, 153, ${alpha * 0.85})`);
      grad.addColorStop(1, `rgba(52, 211, 153, ${alpha})`);
      ctx.strokeStyle = grad;
      ctx.lineWidth = 4.2 * alpha;
      ctx.beginPath();
      ctx.moveTo(beam.sx, beam.sy);
      ctx.lineTo(beam.tx, beam.ty);
      ctx.stroke();
    }
    ctx.restore();
  }

  private drawShockwaves(ctx: CanvasRenderingContext2D): void {
    ctx.save();
    ctx.globalCompositeOperation = 'lighter';
    for (const s of this.shockwaves) {
      const alpha = s.life / s.maxLife;
      ctx.strokeStyle = hexToRgba(s.color, alpha * 0.88);
      ctx.lineWidth = s.lineWidth * alpha;
      ctx.beginPath();
      ctx.arc(s.x, s.y, s.radius, 0, Math.PI * 2);
      ctx.stroke();
    }
    ctx.restore();
  }

  private drawImpactFlashes(ctx: CanvasRenderingContext2D): void {
    if (this.impactFlashes.length === 0) return;
    ctx.save();
    ctx.globalCompositeOperation = 'lighter';
    for (const f of this.impactFlashes) {
      const t = Math.max(0, f.life / f.maxLife);
      const scale = 0.55 + (1 - t) * 0.85;
      const len = f.size * scale;
      const coreR = Math.max(4, f.size * 0.36 * t);

      const grad = ctx.createRadialGradient(f.x, f.y, 0, f.x, f.y, coreR * 2.2);
      grad.addColorStop(0, `rgba(255, 255, 255, ${t * 0.95})`);
      grad.addColorStop(0.45, hexToRgba(f.color, t * 0.78));
      grad.addColorStop(1, hexToRgba(f.color, 0));
      ctx.fillStyle = grad;
      ctx.beginPath();
      ctx.arc(f.x, f.y, coreR * 2.2, 0, Math.PI * 2);
      ctx.fill();

      ctx.save();
      ctx.translate(f.x, f.y);
      ctx.rotate(f.angle);
      ctx.fillStyle = `rgba(255, 255, 255, ${t * 0.92})`;
      for (let i = 0; i < 4; i++) {
        ctx.rotate(Math.PI * 0.5);
        const rayLen = i % 2 === 0 ? len : len * 0.72;
        const halfW = Math.max(1.4, rayLen * 0.14 * t);
        ctx.beginPath();
        ctx.moveTo(0, -halfW);
        ctx.lineTo(rayLen, 0);
        ctx.lineTo(0, halfW);
        ctx.closePath();
        ctx.fill();
      }
      ctx.restore();
    }
    ctx.restore();
  }

  private drawParticles(ctx: CanvasRenderingContext2D): void {
    ctx.save();
    ctx.globalCompositeOperation = 'lighter';
    for (const p of this.particles) {
      const alpha = Math.max(0, p.life / p.maxLife);
      ctx.fillStyle = hexToRgba(p.color, alpha);
      if (p.kind === 'shard') {
        ctx.save();
        ctx.translate(p.x, p.y);
        ctx.rotate(p.rot);
        ctx.beginPath();
        ctx.moveTo(p.size, 0);
        ctx.lineTo(-p.size * 0.7, p.size * 0.55);
        ctx.lineTo(-p.size * 0.4, -p.size * 0.65);
        ctx.closePath();
        ctx.fill();
        ctx.restore();
      } else if (p.kind === 'spark') {
        const ang = Math.atan2(p.vy, p.vx);
        ctx.strokeStyle = hexToRgba(p.color, alpha);
        ctx.lineWidth = Math.max(1.2, p.size * 0.65);
        ctx.beginPath();
        ctx.moveTo(p.x, p.y);
        ctx.lineTo(p.x - Math.cos(ang) * p.size * 3.2, p.y - Math.sin(ang) * p.size * 3.2);
        ctx.stroke();
      } else {
        ctx.beginPath();
        ctx.arc(p.x, p.y, p.size * alpha, 0, Math.PI * 2);
        ctx.fill();
      }
    }
    ctx.restore();
  }

  private drawFloatingTexts(ctx: CanvasRenderingContext2D): void {
    ctx.save();
    ctx.textAlign = 'center';
    ctx.font = '800 19px ui-monospace, monospace';
    for (const ft of this.floatingTexts) {
      const alpha = Math.max(0, ft.life / ft.maxLife);
      ctx.fillStyle = hexToRgba(ft.color, alpha);
      ctx.shadowColor = ft.color;
      ctx.shadowBlur = 12;
      ctx.fillText(ft.text, ft.x, ft.y);
    }
    ctx.restore();
  }

  private drawVignette(ctx: CanvasRenderingContext2D, width: number, height: number): void {
    const grad = ctx.createRadialGradient(
      width * 0.5,
      height * 0.5,
      Math.min(width, height) * 0.36,
      width * 0.5,
      height * 0.5,
      Math.max(width, height) * 0.78,
    );
    grad.addColorStop(0, 'rgba(0, 0, 0, 0)');
    grad.addColorStop(1, 'rgba(2, 4, 14, 0.55)');
    ctx.fillStyle = grad;
    ctx.fillRect(0, 0, width, height);
  }
}

export function drawShipBody(
  ctx: CanvasRenderingContext2D,
  x: number,
  y: number,
  r: number,
  aim: number,
  color: string,
  shape: BotShape,
  hitFlash: boolean,
  emphasized: boolean,
  now: number,
  twinCannon = false,
  weapon = 0,
  weaponLv = 1,
): void {
  const weaponColor = weapon > 0 ? (WEAPON_META[weapon]?.color ?? color) : color;
  // Dynamic weapon barrel
  ctx.save();
  ctx.translate(x, y);
  ctx.rotate(aim);
  ctx.fillStyle = '#1e293b';
  ctx.strokeStyle = hitFlash ? '#ffffff' : weaponColor;
  ctx.lineWidth = 1.7;
  ctx.shadowColor = weaponColor;
  ctx.shadowBlur = 11;

  if (weapon === 1) {
    // Shotgun flared muzzle
    ctx.beginPath();
    ctx.moveTo(r * 0.35, -5);
    ctx.lineTo(r * 1.08, -10.5);
    ctx.lineTo(r * 1.08, 10.5);
    ctx.lineTo(r * 0.35, 5);
    ctx.closePath();
    ctx.fill();
    ctx.stroke();
  } else if (weapon === 2) {
    // Railgun extra-long sleek barrel
    ctx.beginPath();
    ctx.roundRect(r * 0.35, -3.8, r * 1.25, 7.6, 2);
    ctx.fill();
    ctx.stroke();
    ctx.fillStyle = '#ecfeff';
    ctx.fillRect(r * 0.5, -1.2, r * 1.05, 2.4);
  } else if (weapon === 3) {
    // Homing twin missile pods
    for (const offsetY of [-10, 10]) {
      ctx.beginPath();
      ctx.roundRect(r * 0.25, offsetY - 3.8, r * 0.72, 7.6, 3);
      ctx.fill();
      ctx.stroke();
    }
  } else if (weapon === 4 || weapon === 6 || weapon === 13) {
    ctx.beginPath();
    ctx.roundRect(r * 0.32, -8, r * 0.78, 16, 5);
    ctx.fill();
    ctx.stroke();
    ctx.fillStyle = weaponColor;
    ctx.beginPath();
    ctx.arc(r * 1.0, 0, 4.2, 0, Math.PI * 2);
    ctx.fill();
  } else if (weapon === 5 || weapon === 8 || weapon === 14) {
    ctx.beginPath();
    ctx.moveTo(r * 1.32, 0);
    ctx.lineTo(r * 0.38, -8);
    ctx.lineTo(r * 0.54, 0);
    ctx.lineTo(r * 0.38, 8);
    ctx.closePath();
    ctx.fill();
    ctx.stroke();
  } else if (weapon === 7 || weapon === 9) {
    for (const offsetY of [-7, 7]) {
      ctx.beginPath();
      ctx.moveTo(r * 0.35, offsetY);
      ctx.lineTo(r * 1.05, offsetY * 0.55);
      ctx.stroke();
    }
    ctx.fillStyle = '#e0f2fe';
    ctx.beginPath();
    ctx.arc(r * 0.96, 0, 4, 0, Math.PI * 2);
    ctx.fill();
  } else if (weapon === 11) {
    for (const offsetY of [-6, 0, 6]) {
      ctx.beginPath();
      ctx.roundRect(r * 0.36, offsetY - 2, r * 0.88, 4, 1.5);
      ctx.fill();
      ctx.stroke();
    }
  } else if (weapon === 10 || weapon === 12) {
    ctx.beginPath();
    ctx.roundRect(r * 0.34, -7.2, r * 0.72, 14.4, 4);
    ctx.fill();
    ctx.stroke();
    ctx.fillStyle = weaponColor;
    ctx.fillRect(r * 0.52, -3, r * 0.42, 6);
  } else if (weapon === 0 && weaponLv >= 5) {
    for (const offsetY of [-11, 0, 11]) {
      ctx.beginPath();
      ctx.roundRect(r * 0.32, offsetY - 3.6, r * 0.88, 7.2, 2.2);
      ctx.fill();
      ctx.stroke();
      ctx.fillStyle = '#f8fafc';
      ctx.fillRect(r * 0.48, offsetY - 1.1, r * 0.66, 2.2);
      ctx.fillStyle = '#1e293b';
    }
  } else if (twinCannon) {
    for (const offsetY of [-9.5, 9.5]) {
      ctx.beginPath();
      ctx.roundRect(r * 0.34, offsetY - 4.2, r * 0.84, 8.4, 2.5);
      ctx.fill();
      ctx.stroke();
      ctx.fillStyle = '#f8fafc';
      ctx.fillRect(r * 0.5, offsetY - 1.3, r * 0.64, 2.6);
      ctx.fillStyle = '#1e293b';
    }
  } else {
    ctx.beginPath();
    ctx.roundRect(r * 0.38, -5.8, r * 0.8, 11.6, 3);
    ctx.fill();
    ctx.stroke();

    ctx.fillStyle = '#f8fafc';
    ctx.fillRect(r * 0.52, -1.8, r * 0.62, 3.6);
  }
  ctx.restore();

  // Outer armored neon hull
  ctx.save();
  const hullGrad = ctx.createRadialGradient(x, y, r * 0.1, x, y, r * 1.15);
  if (hitFlash) {
    hullGrad.addColorStop(0, '#ffffff');
    hullGrad.addColorStop(1, '#ffffff');
  } else {
    hullGrad.addColorStop(0, hexToRgba(color, 0.58));
    hullGrad.addColorStop(0.65, hexToRgba(color, 0.24));
    hullGrad.addColorStop(1, 'rgba(9, 14, 30, 0.92)');
  }
  ctx.fillStyle = hullGrad;
  ctx.strokeStyle = hitFlash ? '#ffffff' : color;
  ctx.lineWidth = emphasized ? 3.4 : 2.6;
  ctx.shadowColor = color;
  ctx.shadowBlur = emphasized ? 22 : 14;
  traceShape(ctx, x, y, r, aim, shape);
  ctx.fill();
  ctx.stroke();

  // Inner geometric armor plate
  ctx.shadowBlur = 0;
  ctx.strokeStyle = hitFlash ? '#ffffff' : hexToRgba('#ffffff', 0.42);
  ctx.lineWidth = 1.2;
  traceShape(ctx, x, y, r * 0.62, aim, shape);
  ctx.stroke();

  // Pulsing reactor core
  const corePulse = 1 + Math.sin(now * 0.008) * 0.14;
  ctx.fillStyle = '#ffffff';
  ctx.shadowColor = color;
  ctx.shadowBlur = 12;
  ctx.beginPath();
  ctx.arc(x, y, Math.max(4.5, r * 0.24 * corePulse), 0, Math.PI * 2);
  ctx.fill();
  ctx.restore();
}

export function traceShape(
  ctx: CanvasRenderingContext2D,
  x: number,
  y: number,
  r: number,
  angle: number,
  shape: BotShape,
): void {
  ctx.beginPath();
  if (shape === 'circle') {
    ctx.arc(x, y, r, 0, Math.PI * 2);
    return;
  }

  ctx.save();
  ctx.translate(x, y);
  ctx.rotate(angle);

  switch (shape) {
    case 'hex':
      tracePolygon(ctx, 6, r);
      break;
    case 'octa':
      tracePolygon(ctx, 8, r);
      break;
    case 'pentagon':
      tracePolygon(ctx, 5, r);
      break;
    case 'diamond':
      ctx.moveTo(r * 1.18, 0);
      ctx.lineTo(0, r * 0.88);
      ctx.lineTo(-r * 1.05, 0);
      ctx.lineTo(0, -r * 0.88);
      ctx.closePath();
      break;
    case 'triangle':
      ctx.moveTo(r * 1.22, 0);
      ctx.lineTo(-r * 0.88, r * 0.92);
      ctx.lineTo(-r * 0.55, 0);
      ctx.lineTo(-r * 0.88, -r * 0.92);
      ctx.closePath();
      break;
    case 'star': {
      const spikes = 5;
      for (let i = 0; i < spikes * 2; i++) {
        const rad = i % 2 === 0 ? r * 1.16 : r * 0.56;
        const a = (i / (spikes * 2)) * Math.PI * 2;
        const px = Math.cos(a) * rad;
        const py = Math.sin(a) * rad;
        if (i === 0) ctx.moveTo(px, py);
        else ctx.lineTo(px, py);
      }
      ctx.closePath();
      break;
    }
    case 'blade':
      ctx.moveTo(r * 1.25, 0);
      ctx.lineTo(r * 0.15, r * 0.42);
      ctx.lineTo(-r * 0.65, r * 1.12);
      ctx.lineTo(-r * 0.92, r * 0.58);
      ctx.lineTo(-r * 0.55, 0);
      ctx.lineTo(-r * 0.92, -r * 0.58);
      ctx.lineTo(-r * 0.65, -r * 1.12);
      ctx.lineTo(r * 0.15, -r * 0.42);
      ctx.closePath();
      break;
    case 'cross': {
      const arm = r * 1.1;
      const w = r * 0.38;
      ctx.moveTo(arm, -w);
      ctx.lineTo(arm, w);
      ctx.lineTo(w, w);
      ctx.lineTo(w, arm);
      ctx.lineTo(-w, arm);
      ctx.lineTo(-w, w);
      ctx.lineTo(-arm, w);
      ctx.lineTo(-arm, -w);
      ctx.lineTo(-w, -w);
      ctx.lineTo(-w, -arm);
      ctx.lineTo(w, -arm);
      ctx.lineTo(w, -w);
      ctx.closePath();
      break;
    }
    case 'crescent':
      ctx.moveTo(r * 1.1, 0);
      ctx.quadraticCurveTo(r * 0.5, r * 1.15, -r * 0.95, r * 0.92);
      ctx.quadraticCurveTo(-r * 0.18, 0, -r * 0.95, -r * 0.92);
      ctx.quadraticCurveTo(r * 0.5, -r * 1.15, r * 1.1, 0);
      ctx.closePath();
      break;
  }

  ctx.restore();
}

function tracePolygon(ctx: CanvasRenderingContext2D, sides: number, r: number): void {
  for (let i = 0; i < sides; i++) {
    const a = (i / sides) * Math.PI * 2;
    const px = Math.cos(a) * r;
    const py = Math.sin(a) * r;
    if (i === 0) ctx.moveTo(px, py);
    else ctx.lineTo(px, py);
  }
  ctx.closePath();
}

function drawCrown(ctx: CanvasRenderingContext2D, x: number, y: number): void {
  ctx.save();
  ctx.translate(x, y);
  ctx.fillStyle = '#fde047';
  ctx.strokeStyle = '#f59e0b';
  ctx.lineWidth = 1.5;
  ctx.shadowColor = '#facc15';
  ctx.shadowBlur = 14;
  ctx.beginPath();
  ctx.moveTo(-12, 6);
  ctx.lineTo(-14, -6);
  ctx.lineTo(-5, 0);
  ctx.lineTo(0, -11);
  ctx.lineTo(5, 0);
  ctx.lineTo(14, -6);
  ctx.lineTo(12, 6);
  ctx.closePath();
  ctx.fill();
  ctx.stroke();
  ctx.restore();
}

function lerpAngle(current: number, target: number, t: number): number {
  let diff = ((target - current + Math.PI * 3) % (Math.PI * 2)) - Math.PI;
  if (Number.isNaN(diff)) diff = 0;
  return current + diff * t;
}

function hexToRgba(hex: string, alpha: number): string {
  const clean = hex.replace('#', '');
  if (clean.length !== 6) return `rgba(56, 189, 248, ${alpha})`;
  const r = parseInt(clean.slice(0, 2), 16);
  const g = parseInt(clean.slice(2, 4), 16);
  const b = parseInt(clean.slice(4, 6), 16);
  return `rgba(${r}, ${g}, ${b}, ${alpha})`;
}
