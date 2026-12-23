import { fireEvent, render, screen, within } from "@testing-library/react";
import type { NpcState } from "@living-world/shared-types";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { GameHUD } from "../components/GameHUD/GameHUD";
import { usePlayerStore } from "../stores/playerStore";
import { useWorldStore } from "../stores/worldStore";
import { useUiStore } from "../stores/uiStore";

const worldId = "00000000-0000-0000-0000-000000000010";
const npc: NpcState = { id:"00000000-0000-0000-0000-000000000011", name:"Анна", role:"Citizen", positionX:6, positionY:5, currentActivity:"Walking", destinationX:null, destinationY:null, currentGoal:"Работать", workSummary: { profession:"baker",roleTitle:"Пекарь",workplaceName:"Пекарня",workplaceDistrict:"Шиганшина",shiftLabel:"Утро",shiftStartHour:6,shiftEndHour:12,workFatigue:25,dutiesCompletedToday:1,dutiesTotalToday:4,shiftsCompletedTotal:2,primarySkillName:"Выпечка",primarySkillLevel:3,primarySkillTier:"novice" } };
describe("Map-first gameplay HUD", () => {
  beforeEach(() => {
    useWorldStore.getState().reset();
    usePlayerStore.getState().reset();
    useUiStore.getState().setSelected(null);
    useUiStore.getState().setMenuOpen(false);
    usePlayerStore.getState().setPlayer({ id:"00000000-0000-0000-0000-000000000012", worldId, name:"Странник", position:{x:5,y:5}, direction:0, movementState:"idle" });
    useWorldStore.getState().applyDelta({revision:1,npcs:[npc,{...npc,id:"00000000-0000-0000-0000-000000000013",name:"Далёкий житель",positionX:60,positionY:60}]});
  });
  it("lists only nearby residents and keeps private simulation details collapsed", () => {
    render(<GameHUD onSelectSpeed={vi.fn()} onCenterPlayer={vi.fn()} onSaveNow={vi.fn()}/>);
    expect(screen.getByText("Странник")).toBeVisible();
    fireEvent.click(screen.getByRole("button",{name:"Рядом 1"}));
    const list = screen.getByRole("region",{name:"Жители поблизости"});
    expect(within(list).getByText("Анна")).toBeVisible();
    expect(within(list).queryByText("Далёкий житель")).toBeNull();
    fireEvent.click(within(list).getByRole("button",{name:/Анна/}));
    const panel=screen.getByRole("region",{name:"Информация об объекте"});
    expect(within(panel).getByText("Анна")).toBeVisible();
    const details=panel.querySelector("details");
    expect(details).not.toHaveAttribute("open");
    expect(within(panel).getByText("Профессия и работа")).not.toBeVisible();
    fireEvent.click(within(panel).getByText("Режим разработчика",{exact:false}));
    expect(details).toHaveAttribute("open");
    expect(within(panel).getByText("Профессия и работа")).toBeVisible();
  });
  it("keeps actual save, center and menu actions functional", () => {
    const center=vi.fn();
    const save=vi.fn();
    render(<GameHUD onSelectSpeed={vi.fn()} onCenterPlayer={center} onSaveNow={save}/>);
    fireEvent.click(screen.getByRole("button",{name:"Игрок"}));
    expect(center).toHaveBeenCalledTimes(1);
    expect(useUiStore.getState().selected).toEqual({kind:"player"});
    fireEvent.click(screen.getByRole("button",{name:"Сохранить"}));
    expect(save).toHaveBeenCalledTimes(1);
    fireEvent.click(screen.getByRole("button",{name:"Меню"}));
    expect(useUiStore.getState().menuOpen).toBe(true);
  });
});
