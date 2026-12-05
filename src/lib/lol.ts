// 롤 도메인 표기: 포지션, 큐 이름. 백엔드 lcu/types.rs의 queue_label과 이름을 맞춘다.
import type { PerPosition } from "./ipc";

export type Pos = keyof PerPosition;

export const POSITIONS: { key: Pos; label: string }[] = [
  { key: "top", label: "탑" },
  { key: "jungle", label: "정글" },
  { key: "middle", label: "미드" },
  { key: "bottom", label: "원딜" },
  { key: "utility", label: "서폿" },
  { key: "default", label: "공통" },
];

/** 설정에서 고를 수 있는 큐 (짧은 이름은 대시보드 요약용) */
export const QUEUES: { id: number; label: string; short: string }[] = [
  { id: 420, label: "솔로 랭크", short: "솔랭" },
  { id: 440, label: "자유 랭크", short: "자랭" },
  { id: 400, label: "일반 (드래프트)", short: "일반" },
  { id: 430, label: "일반 (블라인드)", short: "블라인드" },
  { id: 490, label: "빠른 대전", short: "빠른 대전" },
];

/** 시:분:초 (24시간) */
export const clock = (ts: number) =>
  new Date(ts).toLocaleTimeString("ko-KR", {
    hour: "2-digit",
    minute: "2-digit",
    second: "2-digit",
    hourCycle: "h23",
  });
