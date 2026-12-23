import type { WorldClock } from "@living-world/shared-types";

const MONTHS_RU = [
  "янв",
  "фев",
  "мар",
  "апр",
  "май",
  "июн",
  "июл",
  "авг",
  "сен",
  "окт",
  "ноя",
  "дек",
];

export function formatWorldDate(clock: WorldClock | null): string {
  if (!clock) return "—";
  const [year, month, day] = clock.currentDate.split("-").map(Number);
  if (!year || !month || !day) return clock.currentDate;
  const monthLabel = MONTHS_RU[(month - 1) % 12] ?? String(month);
  return `${day} ${monthLabel} ${year}`;
}

export function formatActivityRu(activity: string): string {
  switch (activity) {
    case "Walking":
    case "walking":
      return "В пути";
    case "Working":
      return "Работает";
    case "Resting":
      return "Отдыхает";
    default:
      return "На месте";
  }
}
