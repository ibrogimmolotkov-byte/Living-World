import type { ClockSpeed } from "@living-world/shared-types";
import { useWorldStore } from "../../stores/worldStore";

const SPEED_OPTIONS: { value: ClockSpeed; label: string; aria: string }[] = [
  { value: 0, label: "❚❚", aria: "Пауза" },
  { value: 1, label: "×1", aria: "Скорость 1x" },
  { value: 2, label: "×2", aria: "Скорость 2x" },
  { value: 5, label: "×5", aria: "Скорость 5x" },
  { value: 10, label: "×10", aria: "Скорость 10x" },
];

interface ClockControlsProps {
  onSelectSpeed: (speed: ClockSpeed) => void;
}

export function ClockControls({ onSelectSpeed }: ClockControlsProps) {
  const clock = useWorldStore((s) => s.clock);
  const currentSpeed: ClockSpeed = clock?.paused ? 0 : (clock?.speed ?? 1);

  return (
    <div
      className="clock-controls"
      role="group"
      aria-label="Скорость времени"
      data-testid="clock-controls"
    >
      {SPEED_OPTIONS.map((opt) => {
        const isActive = currentSpeed === opt.value;
        return (
          <button
            key={opt.value}
            type="button"
            className={`speed-btn ${opt.value === 0 ? "paused" : ""} ${
              isActive ? "active" : ""
            }`}
            aria-label={opt.aria}
            aria-pressed={isActive}
            onClick={() => onSelectSpeed(opt.value)}
          >
            {opt.label}
          </button>
        );
      })}
    </div>
  );
}
