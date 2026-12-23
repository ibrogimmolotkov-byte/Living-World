import { useEffect, useRef, useState } from "react";
import { GameHUD } from "../components/GameHUD/GameHUD";
import { LoadingScreen } from "../components/LoadingScreen/LoadingScreen";
import { BROWSER_EDITION } from "../services/browserEdition";
import { LocalEntry } from "../components/LocalEntry/LocalEntry";
import { LoginScreen } from "../components/LoginScreen/LoginScreen";
import { WorldMenu } from "../components/WorldMenu/WorldMenu";
import { GameEngine } from "../engine/GameEngine";
import { MapCanvas } from "../features/map/MapCanvas";
import { CityOverview } from "../features/map/CityOverview";
import { useWorldSession } from "../features/world/useWorldSession";
import { useUiStore } from "../stores/uiStore";

export function GameSceneView() {
  const engineRef = useRef<GameEngine | null>(null);
  const authChecked = useUiStore((s) => s.authChecked);
  const authenticated = useUiStore((s) => s.authenticated);
  const errorMessage = useUiStore((s) => s.errorMessage);
  const [overviewOpen,setOverviewOpen]=useState(false);
  useEffect(()=>{if(!authenticated){setOverviewOpen(false);}},[authenticated]);
  const closeOverview=()=>{engineRef.current?.setPresentationPaused(false);setOverviewOpen(false);};
  const {
    bootstrap,
    login,
    enterLocalWorld,
    logout,
    setSpeed,
    movePlayer,
    saveNow,
    createNewWorld,
  } = useWorldSession();

  return (
    <main className="game-shell">
      {authenticated && (
        <>
          <MapCanvas onMovePlayer={movePlayer} engineRef={engineRef} />

          <GameHUD
            onSelectSpeed={setSpeed}
            onCenterPlayer={() => engineRef.current?.centerOnPlayer()}
            onSaveNow={saveNow}
            onOpenOverview={()=>{engineRef.current?.setPresentationPaused(true);setOverviewOpen(true);}}
          />
          {overviewOpen&&<CityOverview onClose={closeOverview} onFocus={(x,y)=>{
            closeOverview();engineRef.current?.focusOnTile(x,y);useUiStore.getState().setSelected(null);
          }}/>}

          <WorldMenu
        onFocusNpc={(npc) => engineRef.current?.focusOnTile(npc.positionX, npc.positionY)}
            onSaveNow={saveNow}
            onCreateNewWorld={createNewWorld}
            onLogout={logout}
          />
        </>
      )}

      {authChecked && !authenticated && !errorMessage && (
        BROWSER_EDITION ? <LocalEntry onResume={enterLocalWorld} onNew={createNewWorld}/> : <LoginScreen onLogin={login} />
      )}

      <LoadingScreen onRetry={bootstrap} />
    </main>
  );
}
