import { FormEvent, useState } from "react";

interface LoginScreenProps {
  onLogin: (accessCode: string) => Promise<void>;
}

/**
 * Private access gate for single-player iPhone prototype.
 * Submits the access code to POST /api/v1/auth/login over HTTPS;
 * never persists the access code in localStorage, sessionStorage, or URLs.
 */
export function LoginScreen({ onLogin }: LoginScreenProps) {
  const [code, setCode] = useState("");
  const [submitting, setSubmitting] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const handleSubmit = async (e: FormEvent) => {
    e.preventDefault();
    if (!code.trim() || submitting) return;
    setSubmitting(true);
    setError(null);
    try {
      await onLogin(code.trim());
      setCode("");
    } catch (err) {
      setError(
        err instanceof Error ? err.message : "Неверный код доступа"
      );
    } finally {
      setSubmitting(false);
    }
  };

  return (
    <div className="loading-screen" data-testid="login-screen">
      <div className="loading-crest">⚔</div>
      <div style={{ maxWidth: 320, width: "100%" }}>
        <h2 style={{ margin: "0 0 6px", color: "#f2c572" }}>LIVING WORLD</h2>
        <p style={{ margin: "0 0 16px", fontSize: 13, color: "#9aa7b8" }}>
          Shiganshina District · Введите код доступа для начала сессии
        </p>

        <form
          onSubmit={handleSubmit}
          style={{ display: "flex", flexDirection: "column", gap: 10 }}
        >
          <input
            type="password"
            value={code}
            onChange={(e) => setCode(e.target.value)}
            placeholder="Код доступа"
            autoComplete="current-password"
            aria-label="Код доступа"
            style={{
              width: "100%",
              padding: "12px 14px",
              borderRadius: 12,
              border: "1px solid rgba(214, 182, 122, 0.35)",
              background: "rgba(15, 21, 32, 0.9)",
              color: "#f3efe6",
              fontSize: 16,
              outline: "none",
            }}
          />
          {error && (
            <div style={{ fontSize: 12, color: "#ff9a9a" }} role="alert">
              {error}
            </div>
          )}
          <button
            type="submit"
            className="menu-btn"
            disabled={submitting || !code.trim()}
          >
            {submitting ? "Вход..." : "Войти в Шиганшину"}
          </button>
        </form>
      </div>
    </div>
  );
}
