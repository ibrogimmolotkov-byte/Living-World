import { Container, Graphics } from "pixi.js";
import type { WorldClock } from "@living-world/shared-types";

interface Particle {
  kind: "smoke" | "ember" | "splash" | "mote";
  x: number;
  y: number;
  vx: number;
  vy: number;
  life: number;
  maxLife: number;
  radius: number;
  color: number;
}

export interface SmokeEmitter {
  x: number;
  y: number;
  intensity: number;
}

/**
 * Lightweight WebGL particle & dynamic day/sunset/night lighting system.
 * Drives rising chimney smoke, blacksmith forge embers, plaza fountain water
 * droplets, sunlit drifting wind motes, window glows, and streetlamp halos.
 */
function parseClockHours(clock: WorldClock): number {
  const [hStr, mStr] = clock.currentTime.split(":");
  const h = Number.parseInt(hStr ?? "8", 10);
  const m = Number.parseInt(mStr ?? "0", 10);
  return (Number.isFinite(h) ? h : 8) + (Number.isFinite(m) ? m : 0) / 60;
}

export class AtmosphereLayer {
  public readonly worldParticlesContainer = new Container();
  private readonly particleGfx = new Graphics();
  private readonly particles: Particle[] = [];
  private readonly smokeEmitters: SmokeEmitter[] = [];
  private readonly forgeEmitters: { x: number; y: number }[] = [];
  private fountainCenter: { x: number; y: number } | null = null;
  private spawnAccum = 0;
  private elapsed = 0;

  constructor() {
    this.worldParticlesContainer.eventMode = "none";
    this.worldParticlesContainer.addChild(this.particleGfx);
  }

  resetEmitters(): void {
    this.smokeEmitters.length = 0;
    this.forgeEmitters.length = 0;
    this.fountainCenter = null;
    this.particles.length = 0;
    this.particleGfx.clear();
  }

  addSmokeEmitter(emitter: SmokeEmitter): void {
    this.smokeEmitters.push(emitter);
  }

  addForgeEmitter(pos: { x: number; y: number }): void {
    this.forgeEmitters.push(pos);
  }

  setFountainCenter(pos: { x: number; y: number }): void {
    this.fountainCenter = pos;
  }

  /** Computes [0..1] night illumination factor for glowing house windows and streetlamps. */
  computeNightFactor(clock: WorldClock | null): number {
    if (!clock) return 0;
    const h = parseClockHours(clock);
    if (h >= 19.5 || h < 5.5) return 1.0;
    if (h >= 16.5 && h < 19.5) return ((h - 16.5) / 3.0) * 0.95;
    if (h >= 5.5 && h < 7.5) return (1 - (h - 5.5) / 2.0) * 0.85;
    return 0.0;
  }

  /** Computes screen-space tint color, alpha, and sunbeam settings for Attack on Titan time-of-day mood. */
  computeLightingTint(clock: WorldClock | null): {
    color: number;
    alpha: number;
    sunbeamColor: number;
    sunbeamAlpha: number;
    skyColor: number;
  } {
    if (!clock) {
      return { color: 0xfff5e0, alpha: 0.015, sunbeamColor: 0xffe4b5, sunbeamAlpha: 0, skyColor: 0x5f7450 };
    }
    const h = parseClockHours(clock);
    if (h >= 5.5 && h < 10.0) {
      // Crisp golden-apricot Shiganshina morning with angled east sunbeams
      const strength = h < 7.5 ? 0.10 : 0.035;
      return {
        color: 0xf7d4a1,
        alpha: strength,
        sunbeamColor: 0xffdf9e,
        sunbeamAlpha: 0.025,
        skyColor: 0x6f7f5a,
      };
    }
    if (h >= 16.0 && h < 19.5) {
      // Iconic Attack on Titan amber-crimson sunset
      const peak = 1 - Math.abs(h - 17.75) / 1.75;
      return {
        color: 0xd4896b,
        alpha: 0.08 + Math.max(0, peak) * 0.10,
        sunbeamColor: 0xff9b42,
        sunbeamAlpha: 0.12,
        skyColor: 0x5c4635,
      };
    }
    if (h >= 19.5 || h < 5.5) {
      // Deep Prussian-indigo moonlit Shiganshina night
      return {
        color: 0x19304b,
        alpha: 0.44,
        sunbeamColor: 0x8fb0e0,
        sunbeamAlpha: 0.04,
        skyColor: 0x162030,
      };
    }
    // Clear bright midday daylight
    return {
      color: 0xfff8e8,
      alpha: 0.01,
      sunbeamColor: 0xfff2cc,
      sunbeamAlpha: 0.03,
      skyColor: 0x63754d,
    };
  }

  /** Renders full-screen atmospheric lighting tint & diagonal sunbeams into overlay Graphics. */
  drawAtmosphereOverlay(
    g: Graphics,
    clock: WorldClock | null,
    width: number,
    height: number
  ): void {
    const tint = this.computeLightingTint(clock);
    g.clear();
    if (tint.alpha > 0.005) {
      g.rect(0, 0, width, height);
      g.fill({ color: tint.color, alpha: tint.alpha });
    }
    // Diagonal beam polygons removed to keep ground terrain 100% clean and natural.
  }

  tick(dt: number, fountainWaterGfx?: Graphics | null): void {
    this.elapsed += dt;
    this.spawnAccum += dt;

    // Spawn chimney smoke, forge embers, and fountain droplets at a smooth capped rate
    if (this.spawnAccum >= 0.22 && this.particles.length < 95) {
      this.spawnAccum = 0;

      // Pick 2 random chimneys per pulse for natural gentle smoke without GPU overload
      for (let i = 0; i < Math.min(2, this.smokeEmitters.length); i++) {
        const em = this.smokeEmitters[Math.floor(Math.random() * this.smokeEmitters.length)];
        this.particles.push({
          kind: "smoke",
          x: em.x + (Math.random() - 0.5) * 4,
          y: em.y,
          vx: 4 + Math.random() * 5,
          vy: -11 - Math.random() * 6,
          life: 0,
          maxLife: 2.2 + Math.random() * 1.4,
          radius: 3.5 + Math.random() * 2.5,
          color: 0xe6e2da,
        });
      }

      // Blacksmith forge embers
      for (const f of this.forgeEmitters) {
        this.particles.push({
          kind: "ember",
          x: f.x + (Math.random() - 0.5) * 8,
          y: f.y,
          vx: (Math.random() - 0.5) * 8,
          vy: -16 - Math.random() * 10,
          life: 0,
          maxLife: 0.8 + Math.random() * 0.5,
          radius: 1.6,
          color: Math.random() > 0.4 ? 0xff9d2e : 0xffe478,
        });
      }

      // Plaza fountain splashing droplets
      if (this.fountainCenter) {
        for (let i = 0; i < 2; i++) {
          const angle = Math.random() * Math.PI * 2;
          this.particles.push({
            kind: "splash",
            x: this.fountainCenter.x,
            y: this.fountainCenter.y,
            vx: Math.cos(angle) * (10 + Math.random() * 8),
            vy: -18 - Math.random() * 8,
            life: 0,
            maxLife: 0.75,
            radius: 1.8,
            color: 0xd9f5ff,
          });
        }
      }
    }

    // Animate concentric ripples & arcs directly on the plaza fountain
    if (fountainWaterGfx) {
      fountainWaterGfx.clear();
      const wave = (this.elapsed * 1.6) % 1;
      fountainWaterGfx.ellipse(0, -6, 12 + wave * 20, 6 + wave * 9);
      fountainWaterGfx.stroke({ color: 0xc2f0ff, width: 1.2, alpha: (1 - wave) * 0.65 });
      // Water arcs from finial spout
      const pulse = Math.sin(this.elapsed * 6) * 1.5;
      for (const dir of [-1, 1]) {
        fountainWaterGfx
          .moveTo(0, -40)
          .quadraticCurveTo(dir * 9, -46 + pulse, dir * 13, -29);
        fountainWaterGfx.stroke({ color: 0xb8eeff, width: 1.6, alpha: 0.8 });
      }
    }

    // Step and draw particles
    const g = this.particleGfx;
    g.clear();
    for (let i = this.particles.length - 1; i >= 0; i--) {
      const p = this.particles[i];
      p.life += dt;
      if (p.life >= p.maxLife) {
        this.particles.splice(i, 1);
        continue;
      }

      const progress = p.life / p.maxLife;
      p.x += p.vx * dt;
      p.y += p.vy * dt;

      if (p.kind === "splash") {
        p.vy += 58 * dt; // Gravity on water droplets
        g.circle(p.x, p.y, p.radius);
        g.fill({ color: p.color, alpha: (1 - progress) * 0.85 });
      } else if (p.kind === "smoke") {
        const r = p.radius * (1 + progress * 1.9);
        g.circle(p.x, p.y, r);
        g.fill({ color: p.color, alpha: (1 - progress) * 0.32 });
      } else {
        g.circle(p.x, p.y, p.radius * (1 - progress * 0.4));
        g.fill({ color: p.color, alpha: (1 - progress) * 0.9 });
      }
    }
  }
}
