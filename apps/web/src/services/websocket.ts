import {
  WorldStreamEvent,
  WorldStreamEventSchema,
} from "@living-world/shared-types";
import type { ConnectionStatus } from "../stores/worldStore";

const WS_BASE = (import.meta.env.VITE_WS_BASE_URL ?? "").replace(/\/$/, "");

export interface WorldSocketCallbacks {
  onEvent: (event: WorldStreamEvent) => void;
  onStatusChange: (status: ConnectionStatus) => void;
}

export class WorldWebSocketClient {
  private worldId: string;
  private callbacks: WorldSocketCallbacks;
  private ws: WebSocket | null = null;
  private reconnectAttempt = 0;
  private reconnectTimer: ReturnType<typeof setTimeout> | null = null;
  private closedManually = false;

  constructor(worldId: string, callbacks: WorldSocketCallbacks) {
    this.worldId = worldId;
    this.callbacks = callbacks;
  }

  /** Builds WebSocket URL with zero secrets in query string (auth uses HttpOnly session cookie). */
  private buildUrl(): string {
    if (WS_BASE) {
      return `${WS_BASE}/api/v1/worlds/${this.worldId}/stream`;
    }
    const protocol = window.location.protocol === "https:" ? "wss:" : "ws:";
    return `${protocol}//${window.location.host}/api/v1/worlds/${this.worldId}/stream`;
  }

  connect(): void {
    this.closedManually = false;
    this.clearReconnect();

    if (
      this.ws &&
      (this.ws.readyState === WebSocket.OPEN ||
        this.ws.readyState === WebSocket.CONNECTING)
    ) {
      return;
    }

    this.callbacks.onStatusChange(
      this.reconnectAttempt > 0 ? "reconnecting" : "offline"
    );

    const ws = new WebSocket(this.buildUrl());
    this.ws = ws;

    ws.onopen = () => {
      if (this.ws !== ws) return;
      this.reconnectAttempt = 0;
      this.callbacks.onStatusChange("connected");
    };

    ws.onmessage = (ev) => {
      if (this.ws !== ws) return;
      try {
        const parsedJson = JSON.parse(String(ev.data));
        const validated = WorldStreamEventSchema.safeParse(parsedJson);
        if (validated.success) {
          this.callbacks.onEvent(validated.data);
        } else {
          console.warn("[WS] Ignored frame failing schema validation", validated.error.issues);
        }
      } catch {
        // Ignore malformed frames cleanly
      }
    };

    ws.onerror = () => {
      if (this.ws === ws) {
        ws.close();
      }
    };

    ws.onclose = () => {
      if (this.ws !== ws) return;
      this.ws = null;
      if (this.closedManually) {
        this.callbacks.onStatusChange("offline");
        return;
      }
      this.scheduleReconnect();
    };
  }

  private scheduleReconnect(): void {
    this.callbacks.onStatusChange("reconnecting");
    const delayMs = Math.min(1000 * Math.pow(1.6, this.reconnectAttempt), 10000);
    this.reconnectAttempt += 1;
    this.clearReconnect();
    this.reconnectTimer = setTimeout(() => {
      this.connect();
    }, delayMs);
  }

  private clearReconnect(): void {
    if (this.reconnectTimer) {
      clearTimeout(this.reconnectTimer);
      this.reconnectTimer = null;
    }
  }

  /** Re-establishes socket immediately when Safari returns from background without duplicating sockets. */
  handleVisibilityResume(): void {
    if (this.closedManually) return;
    if (!this.ws || this.ws.readyState !== WebSocket.OPEN) {
      this.reconnectAttempt = 0;
      this.connect();
    }
  }

  disconnect(): void {
    this.closedManually = true;
    this.clearReconnect();
    if (this.ws) {
      const old = this.ws;
      this.ws = null;
      old.onopen = null;
      old.onmessage = null;
      old.onerror = null;
      old.onclose = null;
      old.close();
    }
    this.callbacks.onStatusChange("offline");
  }
}
