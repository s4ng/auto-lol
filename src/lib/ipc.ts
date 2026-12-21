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

export type OutcomeKind = "done" | "skipped" | "manual" | "failed";

/** 자동 픽/밴이 마지막으로 한 일 (src-tauri/src/state.rs Outcome) */
export interface Outcome {
  ts: number;
  kind: OutcomeKind;
  message: string;
}

/** 챔프 선택 안에서 지금 하는 일 (src-tauri/src/state.rs ChampStage) */
export type ChampStage = "ban" | "pick";

export interface Status {
  connection: ConnectionState;
  phase: Phase | null;
  /** 챔프 선택 중일 때만 값이 있다 */
  champStage: ChampStage | null;
  lastPick: Outcome | null;
  lastBan: Outcome | null;
}

export interface LogLine {
  seq: number;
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
  /** delayMs: 매칭이 잡힌 뒤 수락까지 기다리는 시간(밀리초) */
  autoAccept: { enabled: boolean; delayMs: number };
  champSelect: {
    pickEnabled: boolean;
    banEnabled: boolean;
    queues: number[];
    hoverDuringPlanning: boolean;
    /** 픽할 수 있게 된 뒤 기다리는 시간(밀리초) */
    pickDelayMs: number;
    /** 밴 차례가 온 뒤 확정까지 기다리는 시간(밀리초) */
    banDelayMs: number;
    picks: PerPosition;
    bans: PerPosition;
  };
  app: { lightweightAfterSec: number; startMinimized: boolean };
}

export type Toggle = "autoAccept" | "autoPick" | "autoBan";

export const getConfig = () => invoke<Config>("get_config");
export const saveConfig = (config: Config) => invoke<Config>("save_config", { config });
export const setToggle = (kind: Toggle, on: boolean) => invoke<Config>("set_toggle", { kind, on });
/** Windows 시작 프로그램 등록 여부 (설정 파일이 아니라 레지스트리가 기준) */
export const getAutostart = () => invoke<boolean>("get_autostart");
export const setAutostart = (on: boolean) => invoke<boolean>("set_autostart", { on });

export const onConfig = (cb: (c: Config) => void): Promise<UnlistenFn> =>
  listen<Config>("config", (e) => cb(e.payload));

// ---- 업데이트 (src-tauri/src/updater.rs) ----

export interface UpdateInfo {
  version: string;
  currentVersion: string;
}

export interface UpdateProgress {
  downloaded: number;
  /** 전체 크기를 모르면 null */
  total: number | null;
}

/** GitHub 최신 릴리스를 확인한다. 새 버전이 없으면 null. */
export const checkUpdate = () => invoke<UpdateInfo | null>("check_update");
/** 내려받아 설치한다. 설치 프로그램이 뜨면 앱이 꺼졌다가 설치 뒤 다시 켜진다. */
export const installUpdate = () => invoke<void>("install_update");

export const onUpdateProgress = (cb: (p: UpdateProgress) => void): Promise<UnlistenFn> =>
  listen<UpdateProgress>("update-progress", (e) => cb(e.payload));

// ---- 챔피언 (src-tauri/src/champions.rs) ----

export interface Champion {
  id: number;
  name: string;
  alias: string;
}

export const getChampions = () => invoke<Champion[]>("get_champions");

export const onChampions = (cb: (c: Champion[]) => void): Promise<UnlistenFn> =>
  listen<Champion[]>("champions", (e) => cb(e.payload));

/** 백엔드가 LCU에서 받아 캐시하는 챔피언 아이콘 URL. Windows WebView2는 http://{scheme}.localhost 형식. */
export const championIconUrl = (id: number): string =>
  navigator.userAgent.includes("Windows")
    ? `http://lcu-asset.localhost/champion/${id}`
    : `lcu-asset://localhost/champion/${id}`;
