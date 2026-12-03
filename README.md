# auto-lol

League of Legends 클라이언트(LCU API)를 이용한 **매칭 자동 수락 / 챔피언 선택 자동 픽·밴** Windows 트레이 앱.

- Tauri 2 (Rust 백엔드) + SvelteKit(Svelte 5, 정적 빌드)
- 창을 닫으면 트레이로 숨고, 일정 시간 후 WebView를 해제하는 경량 모드로 전환
- 설계: [docs/DESIGN.md](docs/DESIGN.md)

## 진행 상황

| 단계 | 내용 | 상태 |
|---|---|---|
| M1 | 클라이언트 탐지, REST/WebSocket 연결, 이벤트 기록 | ✅ |
| M2 | 트레이, 경량 모드, 대시보드 | ✅ |
| M3 | 자동 수락 | 구현 완료, 실전 확인 대기 |
| M4~M6 | 자동 픽/밴, 설정 GUI | 예정 |

## 개발

요구 사항: Rust(stable, MSVC), Node 20+, pnpm, WebView2(Windows 11 기본 포함)

```sh
pnpm install
pnpm tauri dev          # 개발 실행 (dev 서버 포트 5180)
cd src-tauri && cargo test
pnpm check              # 프론트엔드 타입 검사
```

- 디버그 빌드는 수신한 LCU 이벤트를 `%LOCALAPPDATA%\com.autolol.app\logs\events\*.jsonl`에 기록한다.
  테스트 fixture로 쓰려면 `python scripts/anonymize_events.py <입력> <출력>`으로 개인정보를 지운다.
- 설정 파일: `%APPDATA%\com.autolol.app\config.json`

## 주의

LCU는 Riot이 공식 지원하지 않는 API이며 패치에 따라 바뀔 수 있다. 클라이언트(로비/챔피언 선택) 범위만 자동화하며 인게임 자동화는 하지 않는다.
