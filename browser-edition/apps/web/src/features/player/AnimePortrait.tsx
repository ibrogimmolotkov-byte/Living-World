import { buildCharacterProfile } from "../../engine/CharacterRig";

function hex(color: number): string {
  return `#${color.toString(16).padStart(6, "0")}`;
}

interface AnimePortraitProps {
  name: string;
  role: string;
  isPlayer?: boolean;
  size?: number;
}

/**
 * Programmatic SVG anime character portrait synced 1:1 with the PixiJS CharacterRig profile.
 */
export function AnimePortrait({
  name,
  role,
  isPlayer = false,
  size = 46,
}: AnimePortraitProps) {
  const p = buildCharacterProfile(name, role, isPlayer);
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 64 64"
      className="anime-portrait-svg"
      aria-hidden="true"
    >
      <defs>
        <linearGradient id={`bg-${name.length}-${p.tunic}`} x1="0" y1="0" x2="0" y2="1">
          <stop offset="0%" stopColor="#263145" />
          <stop offset="100%" stopColor="#141a26" />
        </linearGradient>
      </defs>
      <rect
        x="1"
        y="1"
        width="62"
        height="62"
        rx="14"
        fill={`url(#bg-${name.length}-${p.tunic})`}
        stroke="#d6b67a"
        strokeWidth="2"
      />
      {/* Cloak / Back hair */}
      {p.cloak !== undefined && (
        <path d="M12 62 Q32 42 52 62 Z" fill={hex(p.cloak)} stroke="#241c18" strokeWidth="1.8" />
      )}
      {(p.hairStyle === "ponytail" || p.hairStyle === "braids" || p.hairStyle === "wavy") && (
        <ellipse cx="32" cy="34" rx="18" ry="17" fill={hex(p.hair)} stroke="#241c18" strokeWidth="1.6" />
      )}
      {/* Shoulders & tunic */}
      <path d="M15 63 Q32 46 49 63 Z" fill={hex(p.tunic)} stroke="#241c18" strokeWidth="1.8" />
      <path d="M25 52 L32 58 L39 52 Z" fill={hex(p.tunicAccent)} />
      {/* Neck & anime head */}
      <rect x="28" y="42" width="8" height="9" rx="3" fill={hex(p.skinShade)} />
      <circle cx="32" cy="30" r="15.5" fill={hex(p.skin)} stroke="#241c18" strokeWidth="1.8" />
      {/* Subtle cheek blush */}
      <ellipse cx="22.5" cy="34.5" rx="3.2" ry="1.6" fill="#e8998d" opacity="0.4" />
      <ellipse cx="41.5" cy="34.5" rx="3.2" ry="1.6" fill="#e8998d" opacity="0.4" />
      {/* Expressive anime eyes */}
      {[25.5, 38.5].map((cx) => (
        <g key={cx}>
          <ellipse cx={cx} cy="31" rx="3.6" ry="4.2" fill="#ffffff" />
          <ellipse cx={cx} cy="31.3" rx="2.6" ry="3.3" fill={hex(p.eyeColor)} />
          <circle cx={cx} cy="31.5" r="1.5" fill="#161210" />
          <circle cx={cx - 1.1} cy="29.7" r="1.1" fill="#ffffff" />
          <path
            d={`M${cx - 3.8} 27.6 Q${cx} 25.8 ${cx + 3.8} 27.6`}
            fill="none"
            stroke="#241c18"
            strokeWidth="2.1"
            strokeLinecap="round"
          />
        </g>
      ))}
      {/* Smile */}
      <path
        d="M29 38.8 Q32 40.5 35 38.8"
        fill="none"
        stroke="#8f5d4d"
        strokeWidth="1.4"
        strokeLinecap="round"
      />
      {/* Hair crown & bangs */}
      {p.hairStyle === "cap" ? (
        <>
          <ellipse cx="32" cy="17" rx="17" ry="8.5" fill="#f5efe1" stroke="#241c18" strokeWidth="1.8" />
          <rect x="17" y="19" width="30" height="5" rx="2" fill="#e3d8c1" stroke="#241c18" strokeWidth="1.5" />
        </>
      ) : (
        <>
          {p.hairStyle === "bun" && (
            <circle cx="32" cy="11" r="7" fill={hex(p.hair)} stroke="#241c18" strokeWidth="1.6" />
          )}
          <path
            d="M15 29 C15 14 49 14 49 29 L45 25 L40 28 L33 21 L27 28 L21 24 Z"
            fill={hex(p.hair)}
            stroke="#241c18"
            strokeWidth="1.6"
            strokeLinejoin="round"
          />
          <path
            d="M23 19 Q32 16 41 19"
            fill="none"
            stroke={hex(p.hairHighlight)}
            strokeWidth="2.4"
            strokeLinecap="round"
            opacity="0.75"
          />
        </>
      )}
    </svg>
  );
}
