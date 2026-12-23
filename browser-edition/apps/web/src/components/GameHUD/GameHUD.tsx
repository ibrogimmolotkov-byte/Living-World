import { BROWSER_EDITION } from "../../services/browserEdition";
import { useState } from "react";
import type { ClockSpeed, NpcState } from "@living-world/shared-types";
import { ClockControls } from "../ClockControls/ClockControls";
import { formatWorldDate } from "../../features/clock/formatClock";
import { AnimePortrait } from "../../features/player/AnimePortrait";
import { translateActivity, translateRole } from "../../features/player/localization";
import { EntityInspector } from "../../features/player/EntityInspector";
import { SaveToast } from "../../features/save/SaveToast";
import { useUiStore } from "../../stores/uiStore";
import { useWorldStore } from "../../stores/worldStore";
import { usePlayerStore } from "../../stores/playerStore";

interface GameHUDProps {
  onSelectSpeed: (speed: ClockSpeed) => void;
  onCenterPlayer: () => void;
  onSaveNow: () => void;
  onOpenOverview?: () => void;
}

const statusLabels = BROWSER_EDITION?{connected:"Локально",reconnecting:"Запуск мира",offline:"Мир не запущен"}:{ connected: "В сети", reconnecting: "Подключение", offline: "Нет связи" };

function Icon({ kind }: { kind: "crest" | "player" | "people" | "save" | "menu" | "sun" | "moon" | "map" }) {
  const paths = {
    crest: "M12 2 21 6v7c0 5-4 8-9 10-5-2-9-5-9-10V6z M8 7v9m4-11v14m4-12v9",
    player: "M12 3v3m0 12v3M3 12h3m12 0h3 M12 7a5 5 0 1 0 0 10 5 5 0 0 0 0-10z",
    people: "M9 11a4 4 0 1 0 0-8 4 4 0 0 0 0 8zm-6 9v-2a6 6 0 0 1 12 0v2 M16 3a4 4 0 0 1 0 8m2 3a5 5 0 0 1 3 4v2",
    save: "M5 3h13l3 3v15H3V3z M7 3v7h10V3 M7 21v-7h10v7",
    menu: "M4 6h16M4 12h16M4 18h16",
    sun: "M12 8a4 4 0 1 0 0 8 4 4 0 0 0 0-8z M12 2v3m0 14v3M2 12h3m14 0h3M4.9 4.9 7 7m10 10 2.1 2.1m0-14.2L17 7M7 17l-2.1 2.1",
    moon: "M21 14A9 9 0 0 1 10 3a9 9 0 1 0 11 11z",
    map: "M3 5l6-2 6 2 6-2v16l-6 2-6-2-6 2zM9 3v16m6-14v16",
  };
  return <svg className="hud-icon" aria-hidden="true" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round"><path d={paths[kind]} /></svg>;
}

export function GameHUD({ onSelectSpeed, onCenterPlayer, onSaveNow, onOpenOverview }: GameHUDProps) {
  const clock = useWorldStore((s) => s.clock);
  const npcs = useWorldStore((s) => s.npcs);
  const connectionStatus = useWorldStore((s) => s.connectionStatus);
  const player = usePlayerStore((s) => s.player);
  const path = usePlayerStore((s) => s.activePath);
  const selected = useUiStore((s) => s.selected);
  const setSelected = useUiStore((s) => s.setSelected);
  const setMenuOpen = useUiStore((s) => s.setMenuOpen);
  const [nearbyOpen, setNearbyOpen] = useState(false);
  const nearby = player ? npcs.map((npc) => ({
    npc, distance: Math.hypot(npc.positionX - player.position.x, npc.positionY - player.position.y),
  })).filter((item) => item.distance <= 8).sort((a, b) => a.distance - b.distance) : [];
  const hour = Number(clock?.currentTime?.split(":")[0] ?? 12);
  const day = hour >= 6 && hour < 18;
  const walking = player?.movementState === "walking";
  const openNpc = (npc: NpcState) => {
    setSelected({ kind: "npc", npc });
    setNearbyOpen(false);
  };
  return (
    <>
      <header className="hud-top">
        <div className="hud-top-row">
          <div className="hud-location-stack">
          <div className="hud-pill hud-location-panel">
            <div className="hud-crest"><Icon kind="crest" /></div>
            <div className="hud-location">
              <span className="hud-overline">LIVING WORLD</span>
              <span className="hud-location-title">Шиганшина</span>
              <span className="hud-location-sub"><span className={`connection-dot ${connectionStatus}`} />{statusLabels[connectionStatus]} · Жителей: {npcs.length}</span>
            </div>
          </div>
          {onOpenOverview&&<button type="button" className="hud-overview-btn" aria-label="Обзор города" onClick={onOpenOverview}><Icon kind="map"/>Карта города</button>}
          </div>
          <div className="hud-timepanel">
            <div className="hud-pill hud-timecard" data-testid="world-clock-display">
              <Icon kind={day ? "sun" : "moon"} />
              <div className="hud-clock-display">
                <span className="hud-clock-time">{clock?.currentTime ?? "--:--"}</span>
                <span className="hud-clock-date">{formatWorldDate(clock)}</span>
              </div>
            </div>
            <ClockControls onSelectSpeed={onSelectSpeed} />
          </div>
        </div>
      </header>
      <SaveToast />
      <footer className="hud-bottom">
        {selected && <EntityInspector key={selected.kind === "npc" ? selected.npc.id : selected.kind === "object" ? selected.object.id : "player"} />}
        {!selected && nearbyOpen && (
          <section className="nearby-card" aria-label="Жители поблизости">
            <div className="nearby-heading"><strong>Жители поблизости</strong><span>До 8 клеток</span></div>
            {nearby.length ? <div className="nearby-list">{nearby.map(({npc, distance}) => (
              <button key={npc.id} className="nearby-row" type="button" onClick={() => openNpc(npc)}>
                <AnimePortrait name={npc.name} role={npc.role} size={36} />
                <span><strong>{npc.name}</strong><small>{translateRole(npc.role)} · {translateActivity(npc.currentActivity)}</small></span>
                <b>{distance.toFixed(1)}</b>
              </button>
            ))}</div> : <p>Поблизости пока никого. Переместитесь вдоль улицы.</p>}
          </section>
        )}
        {!selected && !nearbyOpen && player && <div className="hud-playercard">
          <AnimePortrait name={player.name} role="player" isPlayer size={46}/>
          <div className="hud-playertext"><span className="hud-overline">Ваш персонаж</span><strong>{player.name || "Игрок"}</strong><span>{walking ? "В пути" : "На месте"} · {Math.round(player.position.x)}, {Math.round(player.position.y)}{walking && path.length ? ` · Маршрут: ${path.length}` : ""}</span></div>
          <div className="hud-map-hint">Коснитесь улицы,<br/>чтобы идти</div>
        </div>}
        <nav className="action-dock" aria-label="Игровые действия">
          <button type="button" className="dock-btn" onClick={() => { onCenterPlayer(); setNearbyOpen(false); setSelected({kind: "player"}); }}><Icon kind="player"/><span>Игрок</span></button>
          <button type="button" className={`dock-btn ${nearbyOpen && !selected ? "active" : ""}`} aria-expanded={nearbyOpen && !selected} onClick={() => {setSelected(null); setNearbyOpen(!nearbyOpen || !!selected);}}><Icon kind="people"/><span>Рядом <b>{nearby.length}</b></span></button>
          <button type="button" className="dock-btn primary" onClick={onSaveNow}><Icon kind="save"/><span>Сохранить</span></button>
          <button type="button" className="dock-btn" onClick={() => setMenuOpen(true)}><Icon kind="menu"/><span>Меню</span></button>
        </nav>
      </footer>
    </>
  );
}
