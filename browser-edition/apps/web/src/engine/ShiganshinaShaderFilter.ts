import { Filter, GlProgram, UniformGroup } from "pixi.js";
import type { WorldClock } from "@living-world/shared-types";

const VERTEX_SHADER = `
in vec2 aPosition;
out vec2 vTextureCoord;
out vec2 vScreenUv;

uniform highp vec4 uInputSize;
uniform highp vec4 uOutputFrame;
uniform highp vec4 uOutputTexture;

vec4 filterVertexPosition(void) {
    vec2 position = aPosition * uOutputFrame.zw + uOutputFrame.xy;
    position.x = position.x * (2.0 / uOutputTexture.x) - 1.0;
    position.y = position.y * (2.0 * uOutputTexture.z / uOutputTexture.y) - uOutputTexture.z;
    return vec4(position, 0.0, 1.0);
}

vec2 filterTextureCoord(void) {
    return aPosition * (uOutputFrame.zw * uInputSize.zw);
}

void main(void) {
    gl_Position = filterVertexPosition();
    vTextureCoord = filterTextureCoord();
    vScreenUv = aPosition;
}
`;

/**
 * Upgraded Real-Time WebGL 2 GLSL Atmospheric Post-Processing Shader
 * for LIVING WORLD — Shiganshina District (Attack on Titan aesthetic).
 *
 * GPU Features:
 *  1. Volumetric Crepuscular Sunbeams / God Rays (8-step radial light-scattering + organic multi-octave rays)
 *  2. Dynamic Time-of-Day Sun/Moon Positioning & Horizon Atmospheric Scattering (Morning / Day / Sunset / Night)
 *  3. Drifting Cumulus Cloud Shadows softly gliding across rooftops and plazas during Daylight
 *  4. 9-Tap Dual-Ring Optical Warm Bloom (glowing windows, streetlamps, forge embers, sunlit roofs)
 *  5. Animated Canal & Fountain Water Specular Shimmer + Sky Reflection
 *  6. Filmic ACES-Inspired Tone Mapping, Attack on Titan Split-Toning, Micro-Contrast, Vignette & Cel-Film Grain
 */
const FRAGMENT_SHADER = `
precision highp float;

in vec2 vTextureCoord;
in vec2 vScreenUv;
out vec4 finalColor;

uniform sampler2D uTexture;
uniform highp vec4 uInputSize;
uniform float uTime;
uniform float uMorning;
uniform float uDay;
uniform float uSunset;
uniform float uNight;
uniform float uBloomStrength;
uniform vec2 uSunPos;

float hash12(vec2 p) {
    vec3 p3 = fract(vec3(p.xyx) * 0.1031);
    p3 += dot(p3, p3.yzx + 33.33);
    return fract((p3.x + p3.y) * p3.z);
}

float noise2D(vec2 p) {
    vec2 i = floor(p);
    vec2 f = fract(p);
    vec2 u = f * f * (3.0 - 2.0 * f);
    float a = hash12(i);
    float b = hash12(i + vec2(1.0, 0.0));
    float c = hash12(i + vec2(0.0, 1.0));
    float d = hash12(i + vec2(1.0, 1.0));
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

float fbm2D(vec2 p) {
    float v = 0.0;
    float amp = 0.5;
    for (int i = 0; i < 3; i++) {
        v += amp * noise2D(p);
        p = p * 2.03 + vec2(17.1, 31.7);
        amp *= 0.5;
    }
    return v;
}

// 9-tap dual-ring optical warm bloom (inner crisp halo + outer soft diffusion)
vec3 extractOpticalBloom(vec2 uv, vec2 px) {
    vec3 acc = vec3(0.0);

    vec2 inner[4];
    inner[0] = vec2(px.x * 1.9, px.y * 0.9);
    inner[1] = vec2(-px.x * 1.9, px.y * 0.9);
    inner[2] = vec2(px.x * 0.9, -px.y * 1.9);
    inner[3] = vec2(-px.x * 0.9, -px.y * 1.9);

    for (int i = 0; i < 4; i++) {
        vec3 s = texture(uTexture, uv + inner[i]).rgb;
        float lum = dot(s, vec3(0.299, 0.587, 0.114));
        float warm = clamp((s.r - s.b) * 0.72 + 0.32, 0.0, 1.0);
        float w = smoothstep(0.56, 0.94, lum) * (0.42 + 0.58 * warm);
        acc += s * w * 0.14;
    }

    vec2 outer[5];
    outer[0] = vec2(px.x * 4.4, px.y * 1.8);
    outer[1] = vec2(-px.x * 4.4, px.y * 1.8);
    outer[2] = vec2(px.x * 2.1, -px.y * 4.4);
    outer[3] = vec2(-px.x * 2.1, -px.y * 4.4);
    outer[4] = vec2(0.0, px.y * 5.0);

    for (int i = 0; i < 5; i++) {
        vec3 s = texture(uTexture, uv + outer[i]).rgb;
        float lum = dot(s, vec3(0.299, 0.587, 0.114));
        float warm = clamp((s.r - s.b) * 0.78 + 0.28, 0.0, 1.0);
        float w = smoothstep(0.60, 0.96, lum) * (0.35 + 0.65 * warm);
        acc += s * w * 0.10;
    }

    return acc;
}

// Procedural volumetric crepuscular sunbeams + 8-step radial light-scattering march
float computeVolumetricRays(vec2 screenUv, vec2 texUv, vec2 sunPos, float time) {
    vec2 delta = screenUv - sunPos;
    float dist = length(delta);
    float angle = atan(delta.y, delta.x);

    // Painterly Attack on Titan / Makoto Shinkai multi-shaft volumetric sunbeams
    float s1 = sin(angle * 11.0 + time * 0.22 + sin(angle * 3.5) * 0.9) * 0.5 + 0.5;
    float s2 = sin(angle * 19.0 - time * 0.14 + 2.1) * 0.5 + 0.5;
    float s3 = noise2D(vec2(angle * 4.5 + time * 0.07, dist * 1.4 - time * 0.06));
    float beamPattern = pow(clamp(s1 * 0.55 + s2 * 0.27 + s3 * 0.18, 0.0, 1.0), 2.15);

    // 8-step radial light-scattering march in texture space toward the sun direction
    vec2 texScale = texUv / max(screenUv, vec2(0.001));
    vec2 sunTex = sunPos * texScale;
    vec2 stepVec = (sunTex - texUv) * (0.24 / 8.0);
    vec2 sampleUv = texUv;
    float scatter = 0.0;
    float decay = 1.0;
    for (int i = 0; i < 8; i++) {
        sampleUv += stepVec;
        vec2 clampedUv = clamp(sampleUv, vec2(0.001), vec2(0.999));
        vec3 s = texture(uTexture, clampedUv).rgb;
        float lum = dot(s, vec3(0.299, 0.587, 0.114));
        scatter += smoothstep(0.28, 0.85, lum) * decay;
        decay *= 0.88;
    }
    scatter /= 4.5;

    // Long dramatic diagonal shafts with smooth radial falloff
    float radialFalloff = exp(-dist * 1.05) * smoothstep(1.55, 0.02, dist);
    return radialFalloff * (0.20 + 0.95 * beamPattern) * (0.58 + 0.72 * scatter);
}

// Gentle ACES-inspired filmic curve for rich anime tonal depth
vec3 filmicTone(vec3 x) {
    vec3 a = x * (2.51 * x + 0.03);
    vec3 b = x * (2.43 * x + 0.59) + 0.14;
    return clamp(a / b, 0.0, 1.0);
}

void main(void) {
    vec4 tex = texture(uTexture, vTextureCoord);
    vec3 col = tex.rgb;
    if (tex.a > 0.001) {
        col /= tex.a;
    }

    vec2 px = uInputSize.zw;
    // Exact [0..1] viewport UV from vertex aPosition for true screen-space volumetric sunbeams
    vec2 uv = clamp(vScreenUv, vec2(0.0), vec2(1.0));

    // Native Retina MSAA preserved without harsh edge-ringing sharpen

    // 2. Animated Canal & Fountain Water Specular Shimmer + Sky Reflection
    float waterMask = smoothstep(0.055, 0.19, col.b - max(col.r, col.g) * 0.86) * smoothstep(0.18, 0.55, col.b);
    if (waterMask > 0.01) {
        float w1 = sin(uv.x * 165.0 + uv.y * 85.0 + uTime * 2.4) * 0.5 + 0.5;
        float w2 = noise2D(uv * vec2(70.0, 110.0) + vec2(uTime * 0.55, -uTime * 0.35));
        float glint = pow(w1 * w2, 3.2) * waterMask;

        vec3 skyRefl =
            uMorning * vec3(1.00, 0.86, 0.68) +
            uDay * vec3(0.76, 0.90, 1.00) +
            uSunset * vec3(1.00, 0.55, 0.30) +
            uNight * vec3(0.45, 0.65, 0.98);

        col = mix(col, mix(col, skyRefl, 0.24), waterMask * (0.45 + uSunset * 0.45));
        col += skyRefl * glint * (0.48 + uSunset * 0.42 + uMorning * 0.25);
    }

    // 3. Drifting Cumulus Cloud Shadows during Daytime & Morning
    float cloudWeight = clamp(uDay * 0.85 + uMorning * 0.35, 0.0, 1.0);
    if (cloudWeight > 0.01) {
        vec2 cloudUv = uv * vec2(2.6, 2.2) + vec2(uTime * 0.022, uTime * 0.012);
        float cNoise = fbm2D(cloudUv);
        float cloudShadow = smoothstep(0.56, 0.84, cNoise);
        col *= mix(1.0, 0.87, cloudShadow * cloudWeight);
    }

    // 4. Dual-Ring Optical Warm Bloom (lanterns, sunlit roofs, glowing windows)
    vec3 bloom = extractOpticalBloom(vTextureCoord, px);
    float bloomAmt = uBloomStrength * (0.34 + uMorning * 0.22 + uSunset * 0.46 + uNight * 0.92);
    col += bloom * bloomAmt;

    // 5. Attack on Titan Filmic Split-Toning (cool dusty slate shadows + warm sunlit ochre highlights)
    float luma = dot(col, vec3(0.299, 0.587, 0.114));
    vec3 baseShadowTint = vec3(0.92, 0.95, 1.05);
    vec3 baseHighlightTint = vec3(1.06, 1.01, 0.93);
    col *= mix(baseShadowTint, baseHighlightTint, smoothstep(0.16, 0.82, luma));

    // 6. Dynamic Time-of-Day Color Grading + Horizon Atmospheric Glow
    // MORNING: cool valley dew mist + crisp golden-apricot sunrise from upper-left
    if (uMorning > 0.01) {
        float sunGlow = exp(-length(uv - uSunPos) * 1.4);
        vec3 morningShadow = vec3(0.86, 0.93, 1.04);
        vec3 morningHigh = vec3(1.10, 1.02, 0.89);
        vec3 morningCol = col * mix(morningShadow, morningHigh, smoothstep(0.18, 0.82, luma));
        morningCol += vec3(0.11, 0.068, 0.024) * sunGlow;
        // Soft morning valley haze near bottom
        float dewMist = smoothstep(0.45, 1.0, uv.y) * 0.075;
        morningCol = mix(morningCol, vec3(0.82, 0.88, 0.92), dewMist);
        col = mix(col, morningCol, uMorning * 0.78);
    }

    // DAY: bright theatrical anime daylight with crisp warm sunlit highlights
    if (uDay > 0.01) {
        float topAir = smoothstep(0.55, 0.0, uv.y) * 0.055;
        vec3 dayCol = col * vec3(1.03, 1.02, 0.99) + vec3(0.03, 0.035, 0.04) * topAir;
        col = mix(col, dayCol, uDay * 0.65);
    }

    // SUNSET: Iconic Attack on Titan fiery amber-crimson dusk pouring over Wall Maria
    if (uSunset > 0.01) {
        float sunDist = length(uv - uSunPos);
        float sunHalo = exp(-sunDist * 1.35);
        float horizonBand = smoothstep(0.72, 0.0, uv.y) * (0.45 + 0.55 * smoothstep(0.0, 1.0, uv.x));

        // Violet-indigo twilight shadows + fiery golden-amber sunlit walls/roofs
        vec3 duskShadow = vec3(0.74, 0.64, 0.88);
        vec3 duskMid = vec3(1.12, 0.82, 0.64);
        vec3 duskHigh = vec3(1.24, 0.92, 0.62);
        vec3 grade = mix(duskShadow, duskMid, smoothstep(0.08, 0.52, luma));
        grade = mix(grade, duskHigh, smoothstep(0.52, 0.92, luma));

        vec3 sunsetCol = col * grade;
        // Burning amber-vermilion atmospheric scatter behind Wall Maria
        sunsetCol += vec3(0.24, 0.095, 0.025) * sunHalo;
        sunsetCol += vec3(0.09, 0.032, 0.045) * horizonBand;
        col = mix(col, sunsetCol, uSunset * 0.88);
    }

    // NIGHT: Deep moonlit indigo-slate with luminous warm golden window/lantern pools
    if (uNight > 0.01) {
        float warmth = clamp((col.r - col.b) * 1.55, 0.0, 1.0) * smoothstep(0.38, 0.80, luma);
        vec3 moonCol = col * vec3(0.40, 0.50, 0.76);
        // Subtle cool moonlight mist over lower canal
        float canalMist = smoothstep(0.55, 1.0, uv.y) * 0.09;
        moonCol = mix(moonCol, vec3(0.24, 0.34, 0.52), canalMist);
        vec3 lampPreserve = col * vec3(1.25, 1.06, 0.78) + bloom * 0.72;
        col = mix(col, mix(moonCol, lampPreserve, warmth), uNight * 0.92);
    }

    // 7. TRUE GPU VOLUMETRIC GOD RAYS (Crepuscular Sunbeams & Moonbeams)
    float rays = computeVolumetricRays(uv, vTextureCoord, uSunPos, uTime);
    vec3 rayColor =
        uMorning * vec3(1.00, 0.86, 0.56) * 0.68 +
        uDay * vec3(1.00, 0.96, 0.82) * 0.36 +
        uSunset * vec3(1.00, 0.54, 0.18) * 1.05 +
        uNight * vec3(0.50, 0.72, 1.00) * 0.44;

    // Screen-blend volumetric light shafts so they glow organically without washing out lineart
    vec3 rayAdd = clamp(rayColor * rays, 0.0, 0.72);
    col = 1.0 - (1.0 - clamp(col, 0.0, 1.0)) * (1.0 - rayAdd);

    // 7b. Delicate Anime Directional Sun Rim-Light + Distant Aerial Depth Haze
    vec2 sunDir = normalize(uSunPos - uv + vec2(0.0001));
    vec3 rimSample = texture(uTexture, clamp(vTextureCoord - sunDir * px * 1.6, vec2(0.001), vec2(0.999))).rgb;
    float edgeDiff = clamp(dot(col - rimSample, vec3(0.299, 0.587, 0.114)), 0.0, 0.5);
    vec3 rimTint = uSunset * vec3(1.00, 0.72, 0.34) * 0.42 + uMorning * vec3(1.00, 0.90, 0.66) * 0.26 + uNight * vec3(0.55, 0.76, 1.00) * 0.18;
    col += rimTint * smoothstep(0.06, 0.26, edgeDiff);

    // Subtle upper-horizon aerial depth perspective (separates monumental Wall Maria from foreground)
    float aerialHaze = smoothstep(0.38, 0.0, uv.y) * (0.06 + uSunset * 0.08 + uMorning * 0.06);
    vec3 hazeCol =
        uMorning * vec3(0.98, 0.90, 0.76) +
        uDay * vec3(0.84, 0.91, 0.97) +
        uSunset * vec3(0.98, 0.68, 0.44) +
        uNight * vec3(0.22, 0.30, 0.48);
    col = mix(col, hazeCol, aerialHaze);

    // 8. Soft Filmic Tone Mapping (blended to preserve vibrant anime palette)
    col = mix(col, filmicTone(col * 1.12), 0.32);

    // 9. Gentle Cinematic Vignette
    vec2 centered = uv - 0.5;
    float vig = 1.0 - smoothstep(0.36, 0.94, length(centered)) * (0.20 + uSunset * 0.08 + uNight * 0.16);
    col *= vig;

    // Clean silky output (zero noisy pixel grain on Retina/OLED screens)
    col = clamp(col, 0.0, 1.0);

    finalColor = vec4(col * tex.a, tex.a);
}
`;

export class ShiganshinaShaderFilter extends Filter {
  private readonly uniformGroup: UniformGroup;

  constructor() {
    const uniformGroup = new UniformGroup({
      uTime: { value: 0, type: "f32" },
      uMorning: { value: 0.6, type: "f32" },
      uDay: { value: 0.2, type: "f32" },
      uSunset: { value: 0, type: "f32" },
      uNight: { value: 0, type: "f32" },
      uBloomStrength: { value: 0.95, type: "f32" },
      uSunPos: { value: new Float32Array([0.12, -0.06]), type: "vec2<f32>" },
    });

    const glProgram = GlProgram.from({
      vertex: VERTEX_SHADER,
      fragment: FRAGMENT_SHADER,
      name: "shiganshina-volumetric-shader-v2",
    });

    super({
      glProgram,
      resources: {
        shiganshinaUniforms: uniformGroup,
      },
      padding: 0,
      resolution: "inherit",
      antialias: "inherit",
    });

    this.uniformGroup = uniformGroup;
  }

  public update(dtSec: number, clock: WorldClock | null): void {
    const u = this.uniformGroup.uniforms;
    u.uTime = ((u.uTime as number) + dtSec) % 10000;

    if (!clock) {
      u.uMorning = 0.55;
      u.uDay = 0.45;
      u.uSunset = 0;
      u.uNight = 0;
      const sunPos = u.uSunPos as Float32Array;
      sunPos[0] = 0.12;
      sunPos[1] = -0.06;
      return;
    }

    const [hStr, mStr] = clock.currentTime.split(":"); const h = (Number.parseInt(hStr ?? "8", 10) || 0) + (Number.parseInt(mStr ?? "0", 10) || 0) / 60;

    // Smooth overlapping weights for Morning / Day / Sunset / Night
    const morning =
      h >= 5.5 && h <= 10.5
        ? Math.sin(((h - 5.5) / 5.0) * Math.PI)
        : 0;
    const day =
      h >= 9.0 && h <= 16.5
        ? Math.sin(((h - 9.0) / 7.5) * Math.PI)
        : 0;
    const sunset =
      h >= 15.8 && h <= 20.2
        ? Math.sin(((h - 15.8) / 4.4) * Math.PI)
        : 0;

    let night = 0;
    if (h >= 20.0 || h < 5.5) night = 1.0;
    else if (h >= 18.6) night = (h - 18.6) / 1.4;
    else if (h < 6.8) night = 1.0 - (h - 5.5) / 1.3;

    const mW = Math.max(0, Math.min(1, morning));
    const dW = Math.max(0, Math.min(1, day));
    const sW = Math.max(0, Math.min(1, sunset));
    const nW = Math.max(0, Math.min(1, night));

    u.uMorning = mW;
    u.uDay = dW;
    u.uSunset = sW;
    u.uNight = nW;

    // Smoothly arc the sun/moon origin across the top of Shiganshina & Wall Maria
    const sunPos = u.uSunPos as Float32Array;
    if (sW >= mW && sW >= dW && sW >= nW) {
      // Iconic Attack on Titan low sunset pouring right over Wall Maria!
      sunPos[0] = 0.90;
      sunPos[1] = -0.02;
    } else if (nW >= mW && nW >= dW) {
      // High silver moon casting soft beams over the battlements
      sunPos[0] = 0.82;
      sunPos[1] = -0.06;
    } else if (mW >= dW) {
      // Crisp morning sun rising from the upper-left eastern horizon
      sunPos[0] = 0.08;
      sunPos[1] = -0.05;
    } else {
      // High midday sun
      sunPos[0] = 0.34;
      sunPos[1] = -0.18;
    }
  }
}

/** Safely instantiates the WebGL GLSL shader filter (returns null in headless test environments). */
export function createShiganshinaShaderFilter(): ShiganshinaShaderFilter | null {
  try {
    return new ShiganshinaShaderFilter();
  } catch {
    return null;
  }
}
