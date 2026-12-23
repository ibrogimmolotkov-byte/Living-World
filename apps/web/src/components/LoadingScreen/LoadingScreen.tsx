import { useUiStore } from "../../stores/uiStore";

interface LoadingScreenProps {
  onRetry: () => void;
}

export function LoadingScreen({ onRetry }: LoadingScreenProps) {
  const loading = useUiStore((s) => s.loading);
  const loadingMessage = useUiStore((s) => s.loadingMessage);
  const errorMessage = useUiStore((s) => s.errorMessage);

  if (!loading && !errorMessage) return null;

  return (
    <div className="loading-screen" data-testid="loading-screen">
      <div className="loading-crest">⚔</div>
      <div>
        <h2 style={{ margin: "0 0 6px", color: "#f2c572" }}>LIVING WORLD</h2>
        <p style={{ margin: 0, fontSize: 13, color: "#9aa7b8" }}>
          {errorMessage ?? loadingMessage}
        </p>
      </div>
      {errorMessage && (
        <button
          type="button"
          className="menu-btn"
          style={{ maxWidth: 220 }}
          onClick={onRetry}
        >
          Повторить подключение
        </button>
      )}
    </div>
  );
}
