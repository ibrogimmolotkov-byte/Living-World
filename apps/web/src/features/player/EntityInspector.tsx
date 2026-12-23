import { useState } from "react";
import { usePlayerStore } from "../../stores/playerStore";
import { useUiStore } from "../../stores/uiStore";
import { useWorldStore } from "../../stores/worldStore";
import { AnimePortrait } from "./AnimePortrait";
import {
  EMOTION_LABELS_RU,
  NEED_LABELS_RU,
  PSYCH_LABELS_RU,
  TRAIT_LABELS_RU,
  translateActivity,
  translateFamilyBackground,
  translateMemoryLayer,
  translateObjectKind,
  translateRelationshipKind,
  RELATIONSHIP_METRIC_LABELS_RU,
  reputationTierLabelRu,
  translateGroupKind,
  translateInfoSource,
  translateInteractionKind,
  translateRole,
  translateSocialStanding,
  translateVerificationStatus,
} from "./localization";

type NpcTab =
  | "status"
  | "traits"
  | "memory"
  | "bio"
  | "relations"
  | "social"
  | "rumors"
  | "reputation";

export function EntityInspector() {
  const selected = useUiStore((s) => s.selected);
  const setSelected = useUiStore((s) => s.setSelected);
  const player = usePlayerStore((s) => s.player);
  const npcs = useWorldStore((s) => s.npcs);
  const [tab, setTab] = useState<NpcTab>("status");

  if (!selected) return null;

  const liveNpc =
    selected.kind === "npc"
      ? npcs.find((n) => n.id === selected.npc.id) ?? selected.npc
      : null;

  const topEmotions = liveNpc?.emotionalState
    ? Object.entries(liveNpc.emotionalState)
        .filter(([, val]) => val >= 0.25)
        .sort((a, b) => b[1] - a[1])
        .slice(0, 4)
    : [];

  return (
    <div className="inspector-card" role="region" aria-label="Информация об объекте">
      {selected.kind === "player" && player && (
        <div className="inspector-body-row">
          <AnimePortrait name={player.name} role="player" isPlayer size={48} />
          <div className="inspector-info">
            <div className="inspector-header">
              <div>
                <div className="inspector-title">{player.name || "Игрок"}</div>
                <div className="inspector-sub">
                  Ваш персонаж · Координаты ({Math.round(player.position.x)},{" "}
                  {Math.round(player.position.y)})
                </div>
              </div>
              <button
                type="button"
                className="inspector-close"
                aria-label="Закрыть панель"
                onClick={() => setSelected(null)}
              >
                ×
              </button>
            </div>
            <div className="inspector-desc">
              Коснитесь дороги или площади, чтобы отправиться туда.
            </div>
          </div>
        </div>
      )}

      {selected.kind === "npc" && liveNpc && (
        <div className="inspector-info">
          <div className="inspector-body-row">
            <AnimePortrait
              name={liveNpc.name}
              role={liveNpc.role ?? "Citizen"}
              size={48}
            />
            <div className="inspector-info">
              <div className="inspector-header">
                <div>
                  <div className="inspector-title">
                    {liveNpc.name}
                    {liveNpc.age ? `, ${liveNpc.age} лет` : ""}
                  </div>
                  <div className="inspector-sub">
                    {translateRole(liveNpc.role)} ·{" "}
                    <span className="inspector-badge">
                      {translateActivity(liveNpc.currentActivity)}
                    </span>
                  </div>
                </div>
                <button
                  type="button"
                  className="inspector-close"
                  aria-label="Закрыть панель"
                  onClick={() => setSelected(null)}
                >
                  ×
                </button>
              </div>
              <div className="inspector-desc npc-observation">
                {player ? `${Math.hypot(liveNpc.positionX - player.position.x, liveNpc.positionY - player.position.y).toFixed(1)} клеток от вас` : "На карте района"}
                {liveNpc.workSummary?.roleTitle ? ` · ${liveNpc.workSummary.roleTitle}` : ""}
              </div>
            </div>
          </div>

          <details className="npc-debug">
            <summary>Режим разработчика <span>Данные симуляции</span></summary>
            <div className="npc-debug-content">
              {liveNpc.currentGoal && <p className="inspector-desc"><strong>Цель:</strong> {liveNpc.currentGoal}</p>}
              {liveNpc.workSummary && (
                <section className="npc-summary">
                  <strong>Профессия и работа</strong>
                  <span>{liveNpc.workSummary.roleTitle} · {liveNpc.workSummary.workplaceName}</span>
                  <span>{liveNpc.workSummary.shiftLabel} · {liveNpc.workSummary.dutiesCompletedToday}/{liveNpc.workSummary.dutiesTotalToday} обязанностей</span>
                  <span>Усталость: {Math.round(liveNpc.workSummary.workFatigue)}% · {liveNpc.workSummary.primarySkillName}: {Math.round(liveNpc.workSummary.primarySkillLevel)}</span>
                  {liveNpc.workSummary.activeDutyTitle && <span>Сейчас: {liveNpc.workSummary.activeDutyTitle}</span>}
                </section>
              )}
              {liveNpc.dailyPlanSummary && (
                <section className="npc-summary">
                  <strong>Личный план дня</strong>
                  <span>{liveNpc.dailyPlanSummary.focusTheme} · {liveNpc.dailyPlanSummary.completedBlocks}/{liveNpc.dailyPlanSummary.totalBlocks}</span>
                  {liveNpc.dailyPlanSummary.activeBlockTitle && <span>Сейчас: {liveNpc.dailyPlanSummary.activeBlockTitle}</span>}
                  {liveNpc.dailyPlanSummary.nextBlockTitle && <span>Далее: {liveNpc.dailyPlanSummary.nextBlockTitle}</span>}
                  {liveNpc.dailyPlanSummary.lastAdaptationReason && <span>Адаптация: {liveNpc.dailyPlanSummary.lastAdaptationReason}</span>}
                  {liveNpc.dailyPlanSummary.preferredLeisureStyle && <span>Отдых: {{socialTavern:"Общение в таверне",scenicWalk:"Прогулка",quietSolitude:"Уединение"}[liveNpc.dailyPlanSummary.preferredLeisureStyle]}</span>}
                </section>
              )}
          {liveNpc.needs && (
            <>
              <div
                style={{
                  display: "grid",
                  gridTemplateColumns: "repeat(4, minmax(0, 1fr))",
                  gap: 4,
                  marginTop: 8,
                  marginBottom: 8,
                }}
              >
                {(
                  [
                    ["status", "Потребности"],
                    ["traits", "Характер"],
                    ["memory", "Память и связи"],
                    ["bio", "Личность"],
                    ["relations", "Отношения"],
                    ["social", "Соц. жизнь"],
                    ["rumors", "Слухи и инфо"],
                    ["reputation", "Репутация"],
                  ] as const
                ).map(([id, label]) => (
                  <button
                    key={id}
                    type="button"
                    onClick={() => setTab(id)}
                    style={{
                      padding: "4px 4px",
                      fontSize: 10.5,
                      borderRadius: 6,
                      whiteSpace: "nowrap",
                      overflow: "hidden",
                      textOverflow: "ellipsis",
                      border:
                        tab === id
                          ? "1px solid rgba(236, 189, 108, 0.75)"
                          : "1px solid rgba(255, 255, 255, 0.14)",
                      background:
                        tab === id
                          ? "rgba(236, 189, 108, 0.2)"
                          : "rgba(255, 255, 255, 0.05)",
                      color: "#f5ebd6",
                      cursor: "pointer",
                    }}
                  >
                    {label}
                  </button>
                ))}
              </div>

              {tab === "status" && (
                <div style={{ display: "grid", gap: 4, maxHeight: 240, overflowY: "auto" }}>
                  {liveNpc.biography && (
                    <div className="inspector-desc" style={{ marginBottom: 4 }}>
                      {liveNpc.biography}
                    </div>
                  )}
                  {(liveNpc.homeName || liveNpc.workplaceName) && (
                    <div className="inspector-sub" style={{ marginBottom: 4 }}>
                      {liveNpc.homeName ? `Дом: ${liveNpc.homeName}` : ""}
                      {liveNpc.homeName && liveNpc.workplaceName ? " · " : ""}
                      {liveNpc.workplaceName ? `Работа: ${liveNpc.workplaceName}` : ""}
                    </div>
                  )}
                  {topEmotions.length > 0 && (
                    <div style={{ display: "flex", flexWrap: "wrap", gap: 4, marginBottom: 4 }}>
                      {topEmotions.map(([key, val]) => (
                        <span
                          key={key}
                          style={{
                            fontSize: 10,
                            padding: "2px 6px",
                            borderRadius: 10,
                            background:
                              key === "joy" || key === "contentment"
                                ? "rgba(106, 179, 108, 0.22)"
                                : "rgba(224, 90, 79, 0.22)",
                            border: "1px solid rgba(255,255,255,0.12)",
                          }}
                        >
                          {EMOTION_LABELS_RU[key] ?? key}: {Math.round(val * 100)}%
                        </span>
                      ))}
                    </div>
                  )}
                  <div
                    style={{
                      display: "grid",
                      gridTemplateColumns: "1fr 1fr",
                      gap: "4px 10px",
                    }}
                  >
                    {Object.entries(liveNpc.needs).map(([k, val]) => {
                      const pct = Math.max(0, Math.min(100, Math.round(val)));
                      const barColor =
                        pct < 30 ? "#e05a4f" : pct < 55 ? "#e3a84f" : "#6ab36c";
                      return (
                        <div key={k} style={{ fontSize: 11 }}>
                          <div
                            style={{
                              display: "flex",
                              justifyContent: "space-between",
                              opacity: 0.9,
                            }}
                          >
                            <span>{NEED_LABELS_RU[k] ?? k}</span>
                            <span>{pct}%</span>
                          </div>
                          <div
                            style={{
                              height: 4,
                              borderRadius: 2,
                              background: "rgba(255,255,255,0.12)",
                              overflow: "hidden",
                              marginTop: 2,
                            }}
                          >
                            <div
                              style={{
                                width: `${pct}%`,
                                height: "100%",
                                background: barColor,
                              }}
                            />
                          </div>
                        </div>
                      );
                    })}
                  </div>
                  {liveNpc.schedule && liveNpc.schedule.length > 0 && (
                    <div
                      style={{
                        marginTop: 6,
                        paddingTop: 6,
                        borderTop: "1px solid rgba(255,255,255,0.08)",
                        fontSize: 11,
                      }}
                    >
                      <div style={{ fontWeight: 600, marginBottom: 3 }}>
                        Распорядок дня
                      </div>
                      {liveNpc.schedule.map((slot, idx) => (
                        <div
                          key={`${slot.startHour}-${slot.endHour}-${idx}`}
                          style={{
                            display: "flex",
                            justifyContent: "space-between",
                            gap: 8,
                            opacity: 0.9,
                            padding: "1px 0",
                          }}
                        >
                          <span>
                            {String(slot.startHour).padStart(2, "0")}:00–
                            {String(slot.endHour).padStart(2, "0")}:00
                          </span>
                          <span style={{ textAlign: "right" }}>{slot.label}</span>
                        </div>
                      ))}
                    </div>
                  )}
                </div>
              )}

              {tab === "traits" && liveNpc.personality && (
                <div style={{ display: "grid", gap: 8, maxHeight: 240, overflowY: "auto" }}>
                  <div
                    style={{
                      display: "grid",
                      gridTemplateColumns: "1fr 1fr",
                      gap: "4px 10px",
                    }}
                  >
                    {Object.entries(liveNpc.personality).map(([k, val]) => {
                      if (typeof val !== "number") return null;
                      const pct = Math.max(0, Math.min(100, Math.round(val * 100)));
                      return (
                        <div key={k} style={{ fontSize: 11 }}>
                          <div
                            style={{
                              display: "flex",
                              justifyContent: "space-between",
                              opacity: 0.9,
                            }}
                          >
                            <span>{TRAIT_LABELS_RU[k] ?? k}</span>
                            <span>{pct}%</span>
                          </div>
                          <div
                            style={{
                              height: 4,
                              borderRadius: 2,
                              background: "rgba(255,255,255,0.12)",
                              overflow: "hidden",
                              marginTop: 2,
                            }}
                          >
                            <div
                              style={{
                                width: `${pct}%`,
                                height: "100%",
                                background: "#d7b06b",
                              }}
                            />
                          </div>
                        </div>
                      );
                    })}
                  </div>

                  {liveNpc.psychologicalProfile && (
                    <div
                      style={{
                        paddingTop: 6,
                        borderTop: "1px solid rgba(255,255,255,0.08)",
                      }}
                    >
                      <div style={{ fontSize: 11, fontWeight: 600, marginBottom: 4 }}>
                        Психологический профиль
                      </div>
                      <div
                        style={{
                          display: "grid",
                          gridTemplateColumns: "1fr 1fr",
                          gap: "4px 10px",
                        }}
                      >
                        {Object.entries(liveNpc.psychologicalProfile).map(([k, val]) => {
                          const pct = Math.max(0, Math.min(100, Math.round(val * 100)));
                          return (
                            <div key={k} style={{ fontSize: 11 }}>
                              <div
                                style={{
                                  display: "flex",
                                  justifyContent: "space-between",
                                  opacity: 0.9,
                                }}
                              >
                                <span>{PSYCH_LABELS_RU[k] ?? k}</span>
                                <span>{pct}%</span>
                              </div>
                              <div
                                style={{
                                  height: 4,
                                  borderRadius: 2,
                                  background: "rgba(255,255,255,0.12)",
                                  overflow: "hidden",
                                  marginTop: 2,
                                }}
                              >
                                <div
                                  style={{
                                    width: `${pct}%`,
                                    height: "100%",
                                    background: "#8bb8d8",
                                  }}
                                />
                              </div>
                            </div>
                          );
                        })}
                      </div>
                    </div>
                  )}

                  {liveNpc.personalityHistory && liveNpc.personalityHistory.length > 0 && (
                    <div
                      style={{
                        paddingTop: 6,
                        borderTop: "1px solid rgba(255,255,255,0.08)",
                        fontSize: 11,
                      }}
                    >
                      <div style={{ fontWeight: 600, marginBottom: 3 }}>
                        Развитие характера ({liveNpc.personalityHistory.length})
                      </div>
                      {liveNpc.personalityHistory.slice(-3).map((rec) => (
                        <div key={rec.id} style={{ opacity: 0.9, padding: "1px 0" }}>
                          • {TRAIT_LABELS_RU[rec.traitName] ?? rec.traitName}{" "}
                          {rec.delta >= 0 ? "+" : ""}
                          {Math.round(rec.delta * 100)}% — {rec.reason}
                        </div>
                      ))}
                    </div>
                  )}
                </div>
              )}

              {tab === "memory" && (
                <div style={{ display: "grid", gap: 6, fontSize: 11, maxHeight: 240, overflowY: "auto" }}>
                  <div>
                    <div style={{ fontWeight: 600, marginBottom: 3 }}>
                      Воспоминания ({liveNpc.recentMemories?.length ?? 0})
                    </div>
                    {liveNpc.recentMemories && liveNpc.recentMemories.length > 0 ? (
                      liveNpc.recentMemories.slice(0, 5).map((m) => (
                        <div
                          key={m.id}
                          style={{
                            opacity: 0.9,
                            padding: "2px 0",
                            borderBottom: "1px solid rgba(255,255,255,0.06)",
                          }}
                        >
                          <span style={{ opacity: 0.7, marginRight: 4 }}>
                            [{translateMemoryLayer(m.layer)}
                            {m.reinforcementCount && m.reinforcementCount > 1
                              ? ` ×${m.reinforcementCount}`
                              : ""}
                            ]
                          </span>
                          {m.summary}
                        </div>
                      ))
                    ) : (
                      <div style={{ opacity: 0.7 }}>
                        Пока тихий день в Сигансине.
                      </div>
                    )}
                  </div>
                  <div>
                    <div style={{ fontWeight: 600, marginBottom: 3 }}>
                      Отношения ({liveNpc.relationships?.length ?? 0})
                    </div>
                    {liveNpc.relationships && liveNpc.relationships.length > 0 ? (
                      liveNpc.relationships.slice(0, 4).map((r) => (
                        <div
                          key={r.targetNpcId}
                          style={{
                            display: "flex",
                            justifyContent: "space-between",
                            opacity: 0.9,
                          }}
                        >
                          <span>
                            {r.targetName} ({translateRelationshipKind(r.kind)})
                          </span>
                          <span>
                            {r.affinity >= 0 ? `+${r.affinity}` : r.affinity}
                          </span>
                        </div>
                      ))
                    ) : (
                      <div style={{ opacity: 0.7 }}>
                        Новые знакомства появятся при встречах на улицах.
                      </div>
                    )}
                  </div>
                </div>
              )}

              {tab === "bio" && (
                <div style={{ display: "grid", gap: 6, fontSize: 11, maxHeight: 240, overflowY: "auto" }}>
                  {liveNpc.identity && (
                    <>
                      <div style={{ opacity: 0.92 }}>
                        {liveNpc.identity.birthDate && (
                          <div>
                            <strong>Дата рождения:</strong> {liveNpc.identity.birthDate}
                            {liveNpc.identity.birthplace ? ` · ${liveNpc.identity.birthplace}` : ""}
                          </div>
                        )}
                        {(liveNpc.identity.familyBackground || liveNpc.identity.socialStanding) && (
                          <div>
                            <strong>Происхождение:</strong>{" "}
                            {translateFamilyBackground(liveNpc.identity.familyBackground)} ·{" "}
                            {translateSocialStanding(liveNpc.identity.socialStanding)}
                          </div>
                        )}
                        {liveNpc.identity.education && (
                          <div>
                            <strong>Образование:</strong> {liveNpc.identity.education}
                          </div>
                        )}
                      </div>

                      {liveNpc.identity.beliefs && liveNpc.identity.beliefs.length > 0 && (
                        <div>
                          <div style={{ fontWeight: 600 }}>Убеждения</div>
                          {liveNpc.identity.beliefs.map((b, i) => (
                            <div key={i} style={{ opacity: 0.9 }}>
                              • {b}
                            </div>
                          ))}
                        </div>
                      )}

                      {liveNpc.identity.personalGoals && liveNpc.identity.personalGoals.length > 0 && (
                        <div>
                          <div style={{ fontWeight: 600 }}>Личные цели</div>
                          {liveNpc.identity.personalGoals.map((g, i) => (
                            <div key={i} style={{ opacity: 0.9 }}>
                              • {g}
                            </div>
                          ))}
                        </div>
                      )}

                      {liveNpc.identity.habits && liveNpc.identity.habits.length > 0 && (
                        <div>
                          <div style={{ fontWeight: 600 }}>Привычки</div>
                          <div style={{ opacity: 0.9 }}>
                            {liveNpc.identity.habits.join(" · ")}
                          </div>
                        </div>
                      )}
                    </>
                  )}

                  {liveNpc.autobiography && liveNpc.autobiography.length > 0 && (
                    <div
                      style={{
                        paddingTop: 6,
                        borderTop: "1px solid rgba(255,255,255,0.08)",
                      }}
                    >
                      <div style={{ fontWeight: 600, marginBottom: 3 }}>
                        Автобиография ({liveNpc.autobiography.length})
                      </div>
                      {liveNpc.autobiography.slice(-5).map((entry) => (
                        <div
                          key={entry.id}
                          style={{
                            opacity: 0.9,
                            padding: "2px 0",
                            borderBottom: "1px solid rgba(255,255,255,0.06)",
                          }}
                        >
                          <strong>{entry.title}</strong> ({entry.worldTime.slice(0, 10)}):{" "}
                          {entry.description}
                        </div>
                      ))}
                    </div>
                  )}
                </div>
              )}

              {tab === "relations" && (
                <div style={{ display: "grid", gap: 6, maxHeight: 240, overflowY: "auto" }}>
                  {liveNpc.relationships && liveNpc.relationships.length > 0 ? (
                    liveNpc.relationships.slice(0, 8).map((rel) => {
                      const metrics = rel.metrics ?? {};
                      const activeDims = Object.entries(metrics).filter(
                        ([, val]) => typeof val === "number" && val >= 8,
                      );
                      return (
                        <div
                          key={rel.targetNpcId}
                          style={{
                            padding: "6px 8px",
                            borderRadius: 6,
                            background: "rgba(255, 255, 255, 0.04)",
                            border: "1px solid rgba(255, 255, 255, 0.08)",
                          }}
                        >
                          <div
                            style={{
                              display: "flex",
                              justifyContent: "space-between",
                              fontSize: 12,
                              fontWeight: 600,
                              color: "#f5ebd6",
                            }}
                          >
                            <span>{rel.targetName}</span>
                            <span style={{ color: "#ecbd6c", fontSize: 11 }}>
                              {translateRelationshipKind(rel.kind)}
                            </span>
                          </div>
                          <div style={{ fontSize: 11, opacity: 0.85, marginTop: 2 }}>
                            Доверие: {rel.trust} · Знакомство: {rel.familiarity}% · Симпатия:{" "}
                            {rel.affinity}
                          </div>
                          {activeDims.length > 0 && (
                            <div
                              style={{
                                display: "flex",
                                flexWrap: "wrap",
                                gap: 4,
                                marginTop: 4,
                              }}
                            >
                              {activeDims.map(([k, val]) => (
                                <span
                                  key={k}
                                  style={{
                                    fontSize: 10,
                                    padding: "1px 5px",
                                    borderRadius: 4,
                                    background:
                                      k === "hostility" ||
                                      k === "dislike" ||
                                      k === "resentment" ||
                                      k === "fear" ||
                                      k === "rivalry" ||
                                      k === "jealousy"
                                        ? "rgba(220, 90, 90, 0.22)"
                                        : "rgba(110, 195, 130, 0.2)",
                                    color: "#f5ebd6",
                                  }}
                                >
                                  {RELATIONSHIP_METRIC_LABELS_RU[k] ?? k}: {Math.round(val ?? 0)}
                                </span>
                              ))}
                            </div>
                          )}
                          {rel.history && rel.history.length > 0 && (
                            <div style={{ fontSize: 10.5, opacity: 0.72, marginTop: 4 }}>
                              Последнее: {rel.history[rel.history.length - 1]?.summary}
                            </div>
                          )}
                        </div>
                      );
                    })
                  ) : (
                    <div className="inspector-desc">Пока нет сформированных связей.</div>
                  )}
                </div>
              )}

              {tab === "social" && (
                <div style={{ display: "grid", gap: 6, maxHeight: 240, overflowY: "auto" }}>
                  <div style={{ fontSize: 11, fontWeight: 600, color: "#ecbd6c" }}>
                    Социальные группы ({liveNpc.socialGroups?.length ?? 0})
                  </div>
                  {liveNpc.socialGroups && liveNpc.socialGroups.length > 0 ? (
                    liveNpc.socialGroups.map((g) => (
                      <div
                        key={g.groupId}
                        style={{
                          padding: "5px 7px",
                          borderRadius: 6,
                          background: "rgba(236, 189, 108, 0.08)",
                          border: "1px solid rgba(236, 189, 108, 0.22)",
                          fontSize: 11,
                        }}
                      >
                        <div style={{ fontWeight: 600 }}>
                          {g.groupName} {g.isLeader ? "· Лидер" : ""}
                        </div>
                        <div style={{ opacity: 0.8, fontSize: 10.5 }}>
                          {translateGroupKind(g.kind)} · Участников: {g.memberCount} · Сплочённость:{" "}
                          {Math.round(g.cohesion)}%
                        </div>
                        {g.leaderName && !g.isLeader && (
                          <div style={{ opacity: 0.72, fontSize: 10.5 }}>
                            Неформальный лидер: {g.leaderName}
                          </div>
                        )}
                      </div>
                    ))
                  ) : (
                    <div className="inspector-desc">
                      Пока не входит в устойчивые группы квартала.
                    </div>
                  )}

                  <div style={{ fontSize: 11, fontWeight: 600, color: "#ecbd6c", marginTop: 4 }}>
                    История общения ({liveNpc.recentInteractions?.length ?? 0})
                  </div>
                  {liveNpc.recentInteractions && liveNpc.recentInteractions.length > 0 ? (
                    liveNpc.recentInteractions
                      .slice(-6)
                      .reverse()
                      .map((inter) => (
                        <div
                          key={inter.id}
                          style={{
                            padding: "4px 6px",
                            borderRadius: 5,
                            background: "rgba(255, 255, 255, 0.04)",
                            fontSize: 11,
                          }}
                        >
                          <div style={{ fontWeight: 600 }}>
                            {translateInteractionKind(inter.kind)} · {inter.locationName}
                          </div>
                          <div style={{ opacity: 0.85 }}>{inter.summary}</div>
                          <div style={{ opacity: 0.65, fontSize: 10 }}>
                            Причина: {inter.reason}
                          </div>
                        </div>
                      ))
                  ) : (
                    <div className="inspector-desc">Недавних бесед пока нет.</div>
                  )}
                </div>
              )}

              {tab === "rumors" && (
                <div style={{ display: "grid", gap: 6, maxHeight: 240, overflowY: "auto" }}>
                  {liveNpc.knownInformation && liveNpc.knownInformation.length > 0 ? (
                    liveNpc.knownInformation
                      .slice(-8)
                      .reverse()
                      .map((info) => (
                        <div
                          key={info.id}
                          style={{
                            padding: "5px 7px",
                            borderRadius: 6,
                            background: "rgba(255, 255, 255, 0.04)",
                            border: "1px solid rgba(255, 255, 255, 0.08)",
                            fontSize: 11,
                          }}
                        >
                          <div
                            style={{
                              display: "flex",
                              justifyContent: "space-between",
                              fontWeight: 600,
                              color: "#f5ebd6",
                            }}
                          >
                            <span>{translateInfoSource(info.sourceKind)}</span>
                            <span style={{ color: "#ecbd6c", fontSize: 10.5 }}>
                              Надёжность: {Math.round(info.reliability * 100)}%
                            </span>
                          </div>
                          <div style={{ marginTop: 2 }}>{info.content}</div>
                          <div style={{ opacity: 0.7, fontSize: 10, marginTop: 2 }}>
                            Статус: {translateVerificationStatus(info.verificationStatus)}
                            {info.receivedFromName ? ` · От: ${info.receivedFromName}` : ""}
                            {info.isEyewitness ? " · Очевидец" : ""}
                          </div>
                        </div>
                      ))
                  ) : (
                    <div className="inspector-desc">
                      Житель пока не располагает новостями или слухами о событиях в районе.
                    </div>
                  )}
                </div>
              )}

              {tab === "reputation" && (
                <div style={{ display: "grid", gap: 6, maxHeight: 240, overflowY: "auto" }}>
                  {liveNpc.reputation ? (
                    <>
                      {(
                        [
                          ["Личная репутация", liveNpc.reputation.personalReputation],
                          ["Среди знакомых", liveNpc.reputation.acquaintanceReputation],
                          ["Профессиональная", liveNpc.reputation.professionalReputation],
                          ["Общественная (район)", liveNpc.reputation.publicReputation],
                        ] as const
                      ).map(([label, val]) => {
                        const pct = Math.max(0, Math.min(100, Math.round((val + 100) / 2)));
                        return (
                          <div key={label} style={{ fontSize: 11 }}>
                            <div style={{ display: "flex", justifyContent: "space-between" }}>
                              <span>{label}</span>
                              <span style={{ color: "#ecbd6c" }}>
                                {Math.round(val)} · {reputationTierLabelRu(val)}
                              </span>
                            </div>
                            <div
                              style={{
                                height: 5,
                                borderRadius: 3,
                                background: "rgba(255, 255, 255, 0.1)",
                                overflow: "hidden",
                                marginTop: 2,
                              }}
                            >
                              <div
                                style={{
                                  width: `${pct}%`,
                                  height: "100%",
                                  background:
                                    val >= 15
                                      ? "#6ec382"
                                      : val >= -15
                                        ? "#ecbd6c"
                                        : "#dc5a5a",
                                }}
                              />
                            </div>
                          </div>
                        );
                      })}
                      <div style={{ fontSize: 11, fontWeight: 600, color: "#ecbd6c", marginTop: 4 }}>
                        Известные поступки
                      </div>
                      {liveNpc.reputation.knownDeeds && liveNpc.reputation.knownDeeds.length > 0 ? (
                        liveNpc.reputation.knownDeeds.map((deed, i) => (
                          <div key={`${deed}-${i}`} style={{ fontSize: 11, opacity: 0.85 }}>
                            • {deed}
                          </div>
                        ))
                      ) : (
                        <div className="inspector-desc">Пока нет заметных поступков в молве.</div>
                      )}
                    </>
                  ) : (
                    <div className="inspector-desc">Данные о репутации формируются.</div>
                  )}
                </div>
              )}
            </>
          )}

            </div>
          </details>

          {!liveNpc.needs && (
            <div className="inspector-desc" style={{ marginTop: 4 }}>
              Позиция: ({Math.round(liveNpc.positionX)},{" "}
              {Math.round(liveNpc.positionY)}) · Живёт по суточному расписанию
              Сигансины.
            </div>
          )}
        </div>
      )}

      {selected.kind === "object" && (
        <div className="inspector-info">
          <div className="inspector-header">
            <div>
              <div className="inspector-title">{selected.object.name}</div>
              <div className="inspector-sub">
                {translateObjectKind(selected.object.kind)} · ({selected.object.x},{" "}
                {selected.object.y})
              </div>
            </div>
            <button
              type="button"
              className="inspector-close"
              aria-label="Закрыть панель"
              onClick={() => setSelected(null)}
            >
              ×
            </button>
          </div>
          {selected.object.description && (
            <div className="inspector-desc">{selected.object.description}</div>
          )}
        </div>
      )}
    </div>
  );
}
