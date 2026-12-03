// 백엔드(src-tauri/src/state.rs)와 1:1로 맞춰야 하는 IPC 타입/래퍼.
import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

export type ConnectionState =
  | { state: "searching" }
  | { state: "connecting"; port: number }
  | { state: "connected"; port: number };

export type Phase =
  | "None"
  | "Lobby"
  | "Matchmaking"
  | "CheckedIntoTournament"
  | "ReadyCheck"
  | "ChampSelect"
  | "GameStart"
  | "FailedToLaunch"
  | "InProgress"
  | "Reconnect"
  | "WaitingForStats"
  | "PreEndOfGame"
  | "EndOfGame"
  | "TerminatedInError"
  | "Unknown";

export interface Status {
  connection: ConnectionState;
  phase: Phase | null;
}

export interface LogLine {
  ts: number;
  level: "info" | "warn";
  message: string;
}

export interface Snapshot extends Status {
  logs: LogLine[];
}

export const getSnapshot = () => invoke<Snapshot>("get_snapshot");

export const onStatus = (cb: (s: Status) => void): Promise<UnlistenFn> =>
  listen<Status>("status", (e) => cb(e.payload));

export const onLog = (cb: (l: LogLine) => void): Promise<UnlistenFn> =>
  listen<LogLine>("log", (e) => cb(e.payload));

// ---- 설정 (src-tauri/src/config.rs) ----

export type LockMode = "instant" | "beforeTimeout" | "hoverOnly";

export interface PerPosition {
  top: number[];
  jungle: number[];
  middle: number[];
  bottom: number[];
  utility: number[];
  default: number[];
}

export interface Config {
  version: number;
  autoAccept: { enabled: boolean; delayMs: [number, number] };
  champSelect: {
    enabled: boolean;
    queues: number[];
    lockMode: LockMode;
    lockAtSecondsLeft: number;
    hoverDuringPlanning: boolean;
    protectMyPick: boolean;
    picks: PerPosition;
    bans: PerPosition;
  };
  app: { lightweightAfterSec: number; startMinimized: boolean };
}

export type Toggle = "autoAccept" | "champSelect";

export const getConfig = () => invoke<Config>("get_config");
export const saveConfig = (config: Config) => invoke<Config>("save_config", { config });
export const setToggle = (kind: Toggle, on: boolean) => invoke<Config>("set_toggle", { kind, on });

export const onConfig = (cb: (c: Config) => void): Promise<UnlistenFn> =>
  listen<Config>("config", (e) => cb(e.payload));
