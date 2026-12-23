import { BROWSER_EDITION } from "../../services/browserEdition";
import { useState } from "react";
import type { NpcState } from "@living-world/shared-types";
import { AnimePortrait } from "../../features/player/AnimePortrait";
import { translateActivity, translateRole } from "../../features/player/localization";
import { useUiStore } from "../../stores/uiStore";
import { useWorldStore } from "../../stores/worldStore";

interface WorldMenuProps {
  onSaveNow: () => void;
  onCreateNewWorld: () => void;
  onLogout: () => void;
  onFocusNpc?: (npc: NpcState) => void;
}

export function WorldMenu({
  onSaveNow,
  onCreateNewWorld,
  onLogout,
  onFocusNpc,
}: WorldMenuProps) {
  const [tab, setTab] = useState<"world" | "npcs">("world");
  const menuOpen = useUiStore((s) => s.menuOpen);
  const setMenuOpen = useUiStore((s) => s.setMenuOpen);
  const setSelected = useUiStore((s) => s.setSelected);
  const metadata = useWorldStore((s) => s.metadata);
  const revision = useWorldStore((s) => s.revision);
  const lastSavedAt = useWorldStore((s) => s.lastSavedAt);
  const npcs = useWorldStore((s) => s.npcs);

  if (!menuOpen) return null;

  return (
    <div
      className="modal-backdrop"
      role="dialog"
      aria-modal="true"
      aria-label="Меню мира"
      onClick={() => setMenuOpen(false)}
    >
      <div className="modal-card" onClick={(e) => e.stopPropagation()}>
        <h2>ЖИВОЙ МИР</h2>
        <p className="modal-subtitle">
          Район Шиганшина · Период до падения Стены Мария
        </p>

        <div className="menu-tabs" role="tablist">
          <button
            type="button"
            role="tab"
            aria-selected={tab === "world"}
            className={`menu-tab-btn ${tab === "world" ? "active" : ""}`}
            onClick={() => setTab("world")}
          >
            Мир
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={tab === "npcs"}
            className={`menu-tab-btn ${tab === "npcs" ? "active" : ""}`}
            onClick={() => setTab("npcs")}
          >
            Жители · Dev ({npcs.length})
          </button>
        </div>

        {tab === "world" ? (
          <>
            <div className="menu-section">
              <div className="menu-row">
                <span>Мир</span>
                <strong>{metadata?.name ?? "Сигансина"}</strong>
              </div>
              <div className="menu-row">
                <span>Карта</span>
                <strong>
                  {metadata ? `${metadata.mapWidth} × ${metadata.mapHeight}` : "—"}
                </strong>
              </div>
              <div className="menu-row">
                <span>Жители в симуляции</span>
                <strong>{npcs.length}</strong>
              </div>
              <div className="menu-row">
                <span>Ревизия сохранения</span>
                <strong>#{revision}</strong>
              </div>
              {BROWSER_EDITION&&<div className="menu-row"><span>Хранилище</span><strong>Этот браузер</strong></div>}
              <div className="menu-row">
                <span>Последнее сохранение</span>
                <strong>
                  {lastSavedAt
                    ? new Date(lastSavedAt).toLocaleTimeString("ru-RU")
                    : "—"}
                </strong>
              </div>
            </div>

            <div className="menu-section">
              <button
                type="button"
                className="menu-btn"
                onClick={() => {
                  onSaveNow();
                  setMenuOpen(false);
                }}
              >
                Сохранить мир сейчас
              </button>
              <button
                type="button"
                className="menu-btn secondary"
                onClick={onCreateNewWorld}
              >
                Начать новый мир
              </button>
              <button
                type="button"
                className="menu-btn secondary"
                onClick={onLogout}
              >
                {BROWSER_EDITION?"Сохранить и выйти в меню":"Выйти из сессии"}
              </button>
              <button
                type="button"
                className="menu-btn secondary"
                onClick={() => setMenuOpen(false)}
              >
                Вернуться в игру
              </button>
            </div>
          </>
        ) : (
          <>
            <p className="modal-subtitle">Режим разработчика: просмотр всех жителей и перемещение камеры к ним.</p>
            <div className="npc-roster-list">
              {npcs.map((npc) => (
                <button
                  key={npc.id}
                  type="button"
                  className="npc-roster-item"
                  onClick={() => {
                    setSelected({ kind: "npc", npc });
                    onFocusNpc?.(npc);
                    setMenuOpen(false);
                  }}
                >
                  <AnimePortrait
                    name={npc.name}
                    role={npc.role ?? "Citizen"}
                    size={38}
                  />
                  <div className="npc-roster-text">
                    <strong>{npc.name}</strong>
                    <span>
                      {translateRole(npc.role)} ·{" "}
                      {translateActivity(npc.currentActivity)}
                    </span>
                  </div>
                </button>
              ))}
            </div>
            <button
              type="button"
              className="menu-btn secondary"
              onClick={() => setMenuOpen(false)}
            >
              Закрыть
            </button>
          </>
        )}
      </div>
    </div>
  );
}
