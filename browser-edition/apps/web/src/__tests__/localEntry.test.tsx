import { fireEvent,render,screen,waitFor } from "@testing-library/react";
import { describe,expect,it,vi } from "vitest";
import type { WorldMetadata } from "@living-world/shared-types";
import { LocalEntry } from "../components/LocalEntry/LocalEntry";
import { api } from "../services/api";
import { saveService } from "../services/saveService";

const one:WorldMetadata={id:"00000000-0000-0000-0000-000000000001",name:"Shiganshina",universe:"AoT",location:"Shiganshina",startDate:"0844-04-01",mapWidth:160,mapHeight:160,createdAt:"2026-12-23T00:00:00Z",updatedAt:"2026-12-23T00:00:00Z"};
describe("browser edition real local entry",()=>{
 it("offers one-click play on a fresh browser with no password",async()=>{
  const list=vi.spyOn(api,"listWorlds").mockResolvedValue([]);
  const start=vi.fn(async()=>{}),resume=vi.fn(async()=>{});
  render(<LocalEntry onResume={resume} onNew={start}/>);
  await waitFor(()=>expect(screen.getByRole("button",{name:/Начать игру/})).toBeEnabled());
  expect(screen.queryByRole("textbox")).not.toBeInTheDocument();
  fireEvent.click(screen.getByRole("button",{name:/Начать игру/}));
  await waitFor(()=>expect(start).toHaveBeenCalledOnce());
  expect(resume).not.toHaveBeenCalled();list.mockRestore();
 });
 it("continues the actual selected save and keeps other worlds available",async()=>{
  const other={...one,id:"00000000-0000-0000-0000-000000000002",updatedAt:"2026-12-22T00:00:00Z"};
  const list=vi.spyOn(api,"listWorlds").mockResolvedValue([one,other]);
  const active=vi.spyOn(saveService,"getSavedWorldId").mockReturnValue(other.id);
  const resume=vi.fn(async()=>{});
  render(<LocalEntry onResume={resume} onNew={vi.fn(async()=>{})}/>);
  const button=await screen.findByRole("button",{name:/Продолжить игру/});
  fireEvent.click(button);await waitFor(()=>expect(resume).toHaveBeenCalledWith(other.id));
  expect(screen.getByText(/Другие сохранения/)).toBeInTheDocument();
  list.mockRestore();active.mockRestore();
 });
 it("shows real save loading errors rather than claiming an empty world",async()=>{
  const list=vi.spyOn(api,"listWorlds").mockRejectedValue(new Error("Хранилище недоступно"));
  render(<LocalEntry onResume={vi.fn(async()=>{})} onNew={vi.fn(async()=>{})}/>);
  expect(await screen.findByRole("alert")).toHaveTextContent("Хранилище недоступно");
  list.mockRestore();
 });
});
