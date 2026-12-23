import {
  ClockSpeed,
  CreateWorldRequest,
  GridCoord,
  HealthResponse,
  HealthResponseSchema,
  MovePlayerResponse,
  MovePlayerResponseSchema,
  SaveWorldResponse,
  SaveWorldResponseSchema,
  WorldClock,
  WorldClockSchema,
  WorldMap,
  WorldMapSchema,
  WorldMetadata,
  WorldMetadataSchema,
  WorldState,
  WorldStateSchema,
} from "@living-world/shared-types";
import { z } from "zod";
import { BROWSER_EDITION } from "./browserEdition";

const API_BASE = (import.meta.env.VITE_API_BASE_URL ?? "").replace(/\/$/, "");

export class ApiHttpError extends Error {
  public readonly status: number;
  public readonly code: string;

  constructor(status: number, code: string, message: string) {
    super(message);
    this.name = "ApiHttpError";
    this.status = status;
    this.code = code;
  }
}

function buildHeaders(hasBody = false): HeadersInit {
  const headers: Record<string, string> = {
    Accept: "application/json",
  };
  if (hasBody) {
    headers["Content-Type"] = "application/json";
  }
  return headers;
}

async function requestJson<T>(
  path: string,
  schema: z.ZodType<T, z.ZodTypeDef, unknown>,
  init?: RequestInit
): Promise<T> {
  if(BROWSER_EDITION){
    try{
      const {localRequest}=await import("./localRuntime");
      return schema.parse(await localRequest(path,init));
    }catch(err){
      if(err instanceof Error&&"status" in err&&typeof err.status==="number"){
        throw new ApiHttpError(err.status,"code" in err&&typeof err.code==="string"?err.code:"LOCAL_ERROR",err.message);
      }
      throw err;
    }
  }
  const res = await fetch(`${API_BASE}${path}`, {
    ...init,
    credentials: "include",
    headers: {
      ...buildHeaders(Boolean(init?.body)),
      ...(init?.headers ?? {}),
    },
  });

  const text = await res.text();
  let data: { error?: { code?: string; message?: string } } = {};
  if (text) {
    try {
      data = JSON.parse(text) as { error?: { code?: string; message?: string } };
    } catch {
      if (!res.ok) {
        throw new ApiHttpError(
          res.status,
          `HTTP_${res.status}`,
          `HTTP ${res.status}: ${res.statusText || "Unexpected server response"}`
        );
      }
      throw new ApiHttpError(
        res.status,
        "INVALID_JSON",
        "Сервер вернул некорректный ответ"
      );
    }
  }

  if (!res.ok) {
    const code = data?.error?.code ?? `HTTP_${res.status}`;
    const message =
      data?.error?.message ?? `HTTP ${res.status}: ${res.statusText}`;
    throw new ApiHttpError(res.status, code, message);
  }

  return schema.parse(data);
}

const ClockUpdateResponseSchema = z.object({
  worldId: z.string().uuid(),
  clock: WorldClockSchema,
  revision: z.number().int().nonnegative(),
});

const AuthStatusSchema = z.object({
  authenticated: z.boolean(),
  sessionId: z.string(),
});

const LogoutResponseSchema = z.object({
  authenticated: z.boolean(),
});

export const api = {
  getHealth(): Promise<HealthResponse> {
    return requestJson("/health", HealthResponseSchema);
  },

  authMe(): Promise<{ authenticated: boolean; sessionId: string }> {
    return requestJson("/api/v1/auth/me", AuthStatusSchema);
  },

  authLogin(
    accessCode: string
  ): Promise<{ authenticated: boolean; sessionId: string }> {
    return requestJson("/api/v1/auth/login", AuthStatusSchema, {
      method: "POST",
      body: JSON.stringify({ accessCode }),
    });
  },

  authLogout(): Promise<{ authenticated: boolean }> {
    return requestJson("/api/v1/auth/logout", LogoutResponseSchema, {
      method: "POST",
    });
  },

  listWorlds(): Promise<WorldMetadata[]> {
    return requestJson("/api/v1/worlds", z.array(WorldMetadataSchema));
  },

  createWorld(body: CreateWorldRequest = {}): Promise<WorldMetadata> {
    return requestJson("/api/v1/worlds", WorldMetadataSchema, {
      method: "POST",
      body: JSON.stringify(body),
    });
  },

  getWorld(worldId: string): Promise<WorldMetadata> {
    return requestJson(`/api/v1/worlds/${worldId}`, WorldMetadataSchema);
  },

  getWorldState(worldId: string): Promise<WorldState> {
    return requestJson(`/api/v1/worlds/${worldId}/state`, WorldStateSchema);
  },

  getWorldMap(worldId: string): Promise<WorldMap> {
    return requestJson(`/api/v1/worlds/${worldId}/map`, WorldMapSchema);
  },

  updateClock(
    worldId: string,
    speed: ClockSpeed
  ): Promise<{ worldId: string; clock: WorldClock; revision: number }> {
    return requestJson(
      `/api/v1/worlds/${worldId}/clock`,
      ClockUpdateResponseSchema,
      {
        method: "POST",
        body: JSON.stringify({ speed }),
      }
    );
  },

  movePlayer(worldId: string, target: GridCoord): Promise<MovePlayerResponse> {
    return requestJson(
      `/api/v1/worlds/${worldId}/player/move`,
      MovePlayerResponseSchema,
      {
        method: "POST",
        body: JSON.stringify({ target }),
      }
    );
  },

  saveWorld(
    worldId: string,
    expectedRevision?: number
  ): Promise<SaveWorldResponse> {
    return requestJson(
      `/api/v1/worlds/${worldId}/save`,
      SaveWorldResponseSchema,
      {
        method: "POST",
        body: JSON.stringify(
          expectedRevision !== undefined ? { expectedRevision } : {}
        ),
      }
    );
  },
};
