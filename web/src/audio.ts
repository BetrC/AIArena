const PENTATONIC_RATIOS = [1, 1.125, 1.25, 1.5, 1.667, 2.0, 2.25, 2.5];
const MAX_HEAR_DISTANCE = 920;

export class ArenaAudio {
  private ctx: AudioContext | null = null;
  private masterGain: GainNode | null = null;
  private muted = false;
  private volume = 0.55;
  private pickupStreak = 0;
  private lastPickupMs = 0;
  private lastFireMs = 0;
  private lastHitMs = 0;

  unlock(): void {
    if (!this.ctx) {
      const AudioCtx = window.AudioContext || (window as unknown as { webkitAudioContext: typeof AudioContext }).webkitAudioContext;
      this.ctx = new AudioCtx();
      this.masterGain = this.ctx.createGain();
      this.masterGain.gain.value = this.muted ? 0 : this.volume;
      this.masterGain.connect(this.ctx.destination);
    }
    if (this.ctx.state === 'suspended') {
      void this.ctx.resume();
    }
  }

  setMuted(muted: boolean): void {
    this.muted = muted;
    if (this.masterGain && this.ctx) {
      this.masterGain.gain.setTargetAtTime(muted ? 0 : this.volume, this.ctx.currentTime, 0.03);
    }
  }

  setVolume(volume: number): void {
    this.volume = Math.max(0, Math.min(1, volume));
    if (this.masterGain && this.ctx && !this.muted) {
      this.masterGain.gain.setTargetAtTime(this.volume, this.ctx.currentTime, 0.03);
    }
  }

  private spatialAttenuation(x: number, y: number, camX: number, camY: number): number {
    if (!this.ctx || !this.masterGain || this.muted || this.ctx.state !== 'running') {
      return 0;
    }
    const dist = Math.hypot(x - camX, y - camY);
    if (dist >= MAX_HEAR_DISTANCE) {
      return 0;
    }
    const linear = 1 - dist / MAX_HEAR_DISTANCE;
    return linear * linear;
  }

  playPickup(x: number, y: number, camX: number, camY: number, value: number): void {
    const atten = this.spatialAttenuation(x, y, camX, camY);
    if (atten <= 0.02 || !this.ctx || !this.masterGain) return;

    const nowMs = performance.now();
    if (nowMs - this.lastPickupMs < 460) {
      this.pickupStreak = Math.min(this.pickupStreak + 1, PENTATONIC_RATIOS.length - 1);
    } else {
      this.pickupStreak = 0;
    }
    this.lastPickupMs = nowMs;

    const now = this.ctx.currentTime;
    const baseFreq = (value >= 18 ? 460 : 540) * PENTATONIC_RATIOS[this.pickupStreak];
    const osc = this.ctx.createOscillator();
    const gain = this.ctx.createGain();
    osc.type = 'sine';
    osc.frequency.setValueAtTime(baseFreq, now);
    osc.frequency.exponentialRampToValueAtTime(baseFreq * 1.35, now + 0.09);

    gain.gain.setValueAtTime(0.001, now);
    gain.gain.linearRampToValueAtTime(0.14 * atten, now + 0.01);
    gain.gain.exponentialRampToValueAtTime(0.001, now + 0.12);

    osc.connect(gain);
    gain.connect(this.masterGain);
    osc.start(now);
    osc.stop(now + 0.13);
  }

  playFire(x: number, y: number, camX: number, camY: number, heavy = false, weapon = 0): void {
    const nowMs = performance.now();
    if (!heavy && (weapon === 0 || weapon === 11) && nowMs - this.lastFireMs < (weapon === 11 ? 35 : 45)) return;
    const atten = this.spatialAttenuation(x, y, camX, camY);
    if (atten <= 0.02 || !this.ctx || !this.masterGain) return;
    if (!heavy && (weapon === 0 || weapon === 11)) this.lastFireMs = nowMs;

    const now = this.ctx.currentTime;
    const osc = this.ctx.createOscillator();
    const gain = this.ctx.createGain();

    if (weapon === 2) {
      osc.type = 'sawtooth';
      osc.frequency.setValueAtTime(1400, now);
      osc.frequency.exponentialRampToValueAtTime(180, now + 0.18);
      gain.gain.setValueAtTime(0.001, now);
      gain.gain.linearRampToValueAtTime(0.24 * atten, now + 0.006);
      gain.gain.exponentialRampToValueAtTime(0.001, now + 0.2);
    } else if (weapon === 1) {
      osc.type = 'sawtooth';
      osc.frequency.setValueAtTime(190, now);
      osc.frequency.exponentialRampToValueAtTime(52, now + 0.14);
      gain.gain.setValueAtTime(0.001, now);
      gain.gain.linearRampToValueAtTime(0.22 * atten, now + 0.005);
      gain.gain.exponentialRampToValueAtTime(0.001, now + 0.15);
    } else if (weapon === 3) {
      osc.type = 'sine';
      osc.frequency.setValueAtTime(520, now);
      osc.frequency.exponentialRampToValueAtTime(920, now + 0.12);
      gain.gain.setValueAtTime(0.001, now);
      gain.gain.linearRampToValueAtTime(0.14 * atten, now + 0.01);
      gain.gain.exponentialRampToValueAtTime(0.001, now + 0.14);
    } else if (weapon === 4 || weapon === 6) {
      osc.type = 'triangle';
      osc.frequency.setValueAtTime(weapon === 6 ? 270 : 220, now);
      osc.frequency.exponentialRampToValueAtTime(70, now + 0.16);
      gain.gain.setValueAtTime(0.001, now);
      gain.gain.linearRampToValueAtTime(0.2 * atten, now + 0.008);
      gain.gain.exponentialRampToValueAtTime(0.001, now + 0.18);
    } else if (weapon === 5) {
      osc.type = 'sine';
      osc.frequency.setValueAtTime(760, now);
      osc.frequency.exponentialRampToValueAtTime(340, now + 0.15);
      gain.gain.setValueAtTime(0.001, now);
      gain.gain.linearRampToValueAtTime(0.16 * atten, now + 0.01);
      gain.gain.exponentialRampToValueAtTime(0.001, now + 0.16);
    } else if (weapon === 8) {
      osc.type = 'sawtooth';
      osc.frequency.setValueAtTime(620, now);
      osc.frequency.exponentialRampToValueAtTime(110, now + 0.16);
      gain.gain.setValueAtTime(0.001, now);
      gain.gain.linearRampToValueAtTime(0.22 * atten, now + 0.006);
      gain.gain.exponentialRampToValueAtTime(0.001, now + 0.17);
    } else if (weapon === 10) {
      osc.type = 'sine';
      osc.frequency.setValueAtTime(860, now);
      osc.frequency.exponentialRampToValueAtTime(1280, now + 0.09);
      gain.gain.setValueAtTime(0.001, now);
      gain.gain.linearRampToValueAtTime(0.15 * atten, now + 0.005);
      gain.gain.exponentialRampToValueAtTime(0.001, now + 0.1);
    } else if (weapon === 11) {
      osc.type = 'square';
      osc.frequency.setValueAtTime(520, now);
      osc.frequency.exponentialRampToValueAtTime(180, now + 0.05);
      gain.gain.setValueAtTime(0.001, now);
      gain.gain.linearRampToValueAtTime(0.09 * atten, now + 0.003);
      gain.gain.exponentialRampToValueAtTime(0.001, now + 0.055);
    } else if (weapon === 12) {
      osc.type = 'triangle';
      osc.frequency.setValueAtTime(420, now);
      osc.frequency.exponentialRampToValueAtTime(210, now + 0.1);
      gain.gain.setValueAtTime(0.001, now);
      gain.gain.linearRampToValueAtTime(0.14 * atten, now + 0.006);
      gain.gain.exponentialRampToValueAtTime(0.001, now + 0.11);
    } else if (weapon === 13) {
      osc.type = 'sine';
      osc.frequency.setValueAtTime(160, now);
      osc.frequency.exponentialRampToValueAtTime(64, now + 0.24);
      gain.gain.setValueAtTime(0.001, now);
      gain.gain.linearRampToValueAtTime(0.22 * atten, now + 0.015);
      gain.gain.exponentialRampToValueAtTime(0.001, now + 0.25);
    } else if (weapon === 14) {
      osc.type = 'sine';
      osc.frequency.setValueAtTime(680, now);
      osc.frequency.exponentialRampToValueAtTime(1020, now + 0.13);
      gain.gain.setValueAtTime(0.001, now);
      gain.gain.linearRampToValueAtTime(0.16 * atten, now + 0.008);
      gain.gain.exponentialRampToValueAtTime(0.001, now + 0.14);
    } else {
      osc.type = heavy ? 'sawtooth' : 'triangle';
      osc.frequency.setValueAtTime(heavy ? 240 : 340, now);
      osc.frequency.exponentialRampToValueAtTime(heavy ? 48 : 115, now + (heavy ? 0.24 : 0.085));
      gain.gain.setValueAtTime(0.001, now);
      gain.gain.linearRampToValueAtTime((heavy ? 0.28 : 0.11) * atten, now + 0.008);
      gain.gain.exponentialRampToValueAtTime(0.001, now + (heavy ? 0.26 : 0.09));
    }

    osc.connect(gain);
    gain.connect(this.masterGain);
    osc.start(now);
    osc.stop(now + 0.28);
  }

  playLightning(x: number, y: number, camX: number, camY: number): void {
    const atten = this.spatialAttenuation(x, y, camX, camY);
    if (atten <= 0.02 || !this.ctx || !this.masterGain) return;
    const now = this.ctx.currentTime;
    const osc = this.ctx.createOscillator();
    const gain = this.ctx.createGain();
    osc.type = 'sawtooth';
    osc.frequency.setValueAtTime(1950, now);
    osc.frequency.exponentialRampToValueAtTime(340, now + 0.16);
    gain.gain.setValueAtTime(0.001, now);
    gain.gain.linearRampToValueAtTime(0.2 * atten, now + 0.005);
    gain.gain.exponentialRampToValueAtTime(0.001, now + 0.17);
    osc.connect(gain);
    gain.connect(this.masterGain);
    osc.start(now);
    osc.stop(now + 0.18);
  }

  playEmp(x: number, y: number, camX: number, camY: number): void {
    const atten = this.spatialAttenuation(x, y, camX, camY);
    if (atten <= 0.02 || !this.ctx || !this.masterGain) return;
    const now = this.ctx.currentTime;
    const osc = this.ctx.createOscillator();
    const gain = this.ctx.createGain();
    osc.type = 'sine';
    osc.frequency.setValueAtTime(640, now);
    osc.frequency.exponentialRampToValueAtTime(82, now + 0.28);
    gain.gain.setValueAtTime(0.001, now);
    gain.gain.linearRampToValueAtTime(0.26 * atten, now + 0.01);
    gain.gain.exponentialRampToValueAtTime(0.001, now + 0.3);
    osc.connect(gain);
    gain.connect(this.masterGain);
    osc.start(now);
    osc.stop(now + 0.31);
  }

  playSiphon(x: number, y: number, camX: number, camY: number): void {
    const atten = this.spatialAttenuation(x, y, camX, camY);
    if (atten <= 0.02 || !this.ctx || !this.masterGain) return;
    const now = this.ctx.currentTime;
    const osc = this.ctx.createOscillator();
    const gain = this.ctx.createGain();
    osc.type = 'sine';
    osc.frequency.setValueAtTime(480, now);
    osc.frequency.exponentialRampToValueAtTime(980, now + 0.16);
    gain.gain.setValueAtTime(0.001, now);
    gain.gain.linearRampToValueAtTime(0.15 * atten, now + 0.01);
    gain.gain.exponentialRampToValueAtTime(0.001, now + 0.17);
    osc.connect(gain);
    gain.connect(this.masterGain);
    osc.start(now);
    osc.stop(now + 0.18);
  }

  playWeaponPickup(x: number, y: number, camX: number, camY: number): void {
    const atten = this.spatialAttenuation(x, y, camX, camY);
    if (atten <= 0.02 || !this.ctx || !this.masterGain) return;
    const now = this.ctx.currentTime;
    [520, 780].forEach((freq, i) => {
      if (!this.ctx || !this.masterGain) return;
      const t0 = now + i * 0.055;
      const osc = this.ctx.createOscillator();
      const gain = this.ctx.createGain();
      osc.type = 'triangle';
      osc.frequency.setValueAtTime(freq, t0);
      gain.gain.setValueAtTime(0.001, t0);
      gain.gain.linearRampToValueAtTime(0.18 * atten, t0 + 0.01);
      gain.gain.exponentialRampToValueAtTime(0.001, t0 + 0.14);
      osc.connect(gain);
      gain.connect(this.masterGain);
      osc.start(t0);
      osc.stop(t0 + 0.15);
    });
  }

  playExplosion(x: number, y: number, camX: number, camY: number): void {
    this.playKill(x, y, camX, camY);
  }

  playBounce(x: number, y: number, camX: number, camY: number): void {
    const atten = this.spatialAttenuation(x, y, camX, camY);
    if (atten <= 0.02 || !this.ctx || !this.masterGain) return;

    const now = this.ctx.currentTime;
    const osc = this.ctx.createOscillator();
    const gain = this.ctx.createGain();
    osc.type = 'sine';
    osc.frequency.setValueAtTime(980, now);
    osc.frequency.exponentialRampToValueAtTime(1640, now + 0.09);

    gain.gain.setValueAtTime(0.001, now);
    gain.gain.linearRampToValueAtTime(0.14 * atten, now + 0.006);
    gain.gain.exponentialRampToValueAtTime(0.001, now + 0.11);

    osc.connect(gain);
    gain.connect(this.masterGain);
    osc.start(now);
    osc.stop(now + 0.12);
  }

  playAirdrop(): void {
    if (!this.ctx || !this.masterGain || this.muted || this.ctx.state !== 'running') return;
    const now = this.ctx.currentTime;
    const freqs = [220, 330, 440, 660];
    freqs.forEach((f, idx) => {
      if (!this.ctx || !this.masterGain) return;
      const t0 = now + idx * 0.05;
      const osc = this.ctx.createOscillator();
      const gain = this.ctx.createGain();
      osc.type = 'triangle';
      osc.frequency.setValueAtTime(f, t0);
      gain.gain.setValueAtTime(0.001, t0);
      gain.gain.linearRampToValueAtTime(0.14, t0 + 0.02);
      gain.gain.exponentialRampToValueAtTime(0.001, t0 + 0.35);
      osc.connect(gain);
      gain.connect(this.masterGain);
      osc.start(t0);
      osc.stop(t0 + 0.36);
    });
  }

  playDash(x: number, y: number, camX: number, camY: number): void {
    const atten = this.spatialAttenuation(x, y, camX, camY);
    if (atten <= 0.02 || !this.ctx || !this.masterGain) return;

    const now = this.ctx.currentTime;
    const bufferSize = Math.floor(this.ctx.sampleRate * 0.14);
    const buffer = this.ctx.createBuffer(1, bufferSize, this.ctx.sampleRate);
    const data = buffer.getChannelData(0);
    for (let i = 0; i < bufferSize; i++) {
      data[i] = (Math.random() * 2 - 1) * (1 - i / bufferSize);
    }

    const noise = this.ctx.createBufferSource();
    noise.buffer = buffer;

    const filter = this.ctx.createBiquadFilter();
    filter.type = 'bandpass';
    filter.frequency.setValueAtTime(1600, now);
    filter.frequency.exponentialRampToValueAtTime(380, now + 0.13);
    filter.Q.value = 1.6;

    const gain = this.ctx.createGain();
    gain.gain.setValueAtTime(0.22 * atten, now);
    gain.gain.exponentialRampToValueAtTime(0.001, now + 0.14);

    noise.connect(filter);
    filter.connect(gain);
    gain.connect(this.masterGain);
    noise.start(now);
  }

  playHit(x: number, y: number, camX: number, camY: number): void {
    const nowMs = performance.now();
    if (nowMs - this.lastHitMs < 40) return;
    const atten = this.spatialAttenuation(x, y, camX, camY);
    if (atten <= 0.02 || !this.ctx || !this.masterGain) return;
    this.lastHitMs = nowMs;

    const now = this.ctx.currentTime;
    const osc = this.ctx.createOscillator();
    const gain = this.ctx.createGain();
    osc.type = 'square';
    osc.frequency.setValueAtTime(220, now);
    osc.frequency.exponentialRampToValueAtTime(85, now + 0.06);

    gain.gain.setValueAtTime(0.09 * atten, now);
    gain.gain.exponentialRampToValueAtTime(0.001, now + 0.065);

    osc.connect(gain);
    gain.connect(this.masterGain);
    osc.start(now);
    osc.stop(now + 0.07);
  }

  playClash(x: number, y: number, camX: number, camY: number): void {
    const atten = this.spatialAttenuation(x, y, camX, camY);
    if (atten <= 0.03 || !this.ctx || !this.masterGain) return;

    const now = this.ctx.currentTime;
    const osc = this.ctx.createOscillator();
    const gain = this.ctx.createGain();
    osc.type = 'sine';
    osc.frequency.setValueAtTime(1480, now);
    osc.frequency.exponentialRampToValueAtTime(880, now + 0.07);

    gain.gain.setValueAtTime(0.09 * atten, now);
    gain.gain.exponentialRampToValueAtTime(0.001, now + 0.08);

    osc.connect(gain);
    gain.connect(this.masterGain);
    osc.start(now);
    osc.stop(now + 0.085);
  }

  playKill(x: number, y: number, camX: number, camY: number): void {
    const atten = this.spatialAttenuation(x, y, camX, camY);
    if (atten <= 0.01 || !this.ctx || !this.masterGain) return;

    const now = this.ctx.currentTime;
    const boom = this.ctx.createOscillator();
    const boomGain = this.ctx.createGain();
    boom.type = 'sawtooth';
    boom.frequency.setValueAtTime(140, now);
    boom.frequency.exponentialRampToValueAtTime(34, now + 0.34);

    const lowpass = this.ctx.createBiquadFilter();
    lowpass.type = 'lowpass';
    lowpass.frequency.setValueAtTime(480, now);
    lowpass.frequency.exponentialRampToValueAtTime(90, now + 0.34);

    boomGain.gain.setValueAtTime(0.32 * atten, now);
    boomGain.gain.exponentialRampToValueAtTime(0.001, now + 0.36);

    boom.connect(lowpass);
    lowpass.connect(boomGain);
    boomGain.connect(this.masterGain);
    boom.start(now);
    boom.stop(now + 0.38);

    const shardFreqs = [880, 1175, 1568];
    shardFreqs.forEach((freq, idx) => {
      if (!this.ctx || !this.masterGain) return;
      const t0 = now + idx * 0.03;
      const shard = this.ctx.createOscillator();
      const sGain = this.ctx.createGain();
      shard.type = 'triangle';
      shard.frequency.setValueAtTime(freq, t0);
      shard.frequency.exponentialRampToValueAtTime(freq * 0.65, t0 + 0.14);
      sGain.gain.setValueAtTime(0.09 * atten, t0);
      sGain.gain.exponentialRampToValueAtTime(0.001, t0 + 0.15);
      shard.connect(sGain);
      sGain.connect(this.masterGain);
      shard.start(t0);
      shard.stop(t0 + 0.16);
    });
  }

  playSpawn(highlight: boolean): void {
    if (!this.ctx || !this.masterGain || this.muted || this.ctx.state !== 'running') return;
    const now = this.ctx.currentTime;
    const notes = highlight ? [392, 523.25, 659.25, 783.99] : [330, 440, 554.37];
    notes.forEach((freq, i) => {
      if (!this.ctx || !this.masterGain) return;
      const t0 = now + i * 0.055;
      const osc = this.ctx.createOscillator();
      const gain = this.ctx.createGain();
      osc.type = 'sine';
      osc.frequency.setValueAtTime(freq, t0);
      gain.gain.setValueAtTime(0.001, t0);
      gain.gain.linearRampToValueAtTime((highlight ? 0.18 : 0.08), t0 + 0.015);
      gain.gain.exponentialRampToValueAtTime(0.001, t0 + 0.24);
      osc.connect(gain);
      gain.connect(this.masterGain);
      osc.start(t0);
      osc.stop(t0 + 0.25);
    });
  }
}
