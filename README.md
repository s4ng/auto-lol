<p align="center"><img src="assets/icon.png" width="96" alt="auto-lol 아이콘"></p>

# auto-lol

League of Legends 클라이언트(LCU API)를 이용해 **매칭을 자동으로 수락**하고 **챔피언 선택에서 자동으로 픽·밴**하는 Windows 트레이 앱입니다.

- 매칭이 잡히면 0.5~2초 사이 무작위로 기다린 뒤 수락합니다.
- 포지션별 우선순위 목록에 따라 밴하고 픽합니다. 이미 밴되거나 픽된 챔피언, 팀원이 고른 챔피언, 미보유 챔피언은 건너뜁니다.
- 직접 다른 챔피언을 고르면 그 픽이나 밴은 자동화를 멈춥니다.
- 창을 닫으면 트레이로 숨고, 일정 시간이 지나면 화면(WebView)을 내려 메모리를 아끼는 **경량 모드**로 바뀝니다. 경량 모드에서도 자동화는 계속 동작합니다.

## 사용법

1. 앱을 실행하면 롤 클라이언트를 자동으로 찾아 연결합니다. 오른쪽 위 배지가 "연결됨"으로 바뀝니다.
2. **픽·밴** 탭에서 포지션(탑·정글·미드·원딜·서폿·공통)별로 픽과 밴 챔피언을 추가하고 순서를 정합니다.
   - 검색은 한글, 초성(`ㄹㅂ`), 영문(`rumble`) 모두 됩니다.
   - 포지션 목록을 먼저 쓰고, 그 목록의 챔피언을 모두 쓸 수 없으면 **공통** 목록을 씁니다.
3. **대시보드**에서 "자동 수락"과 "자동 픽/밴"을 켭니다. 트레이 메뉴에서도 켜고 끌 수 있습니다.
4. **설정** 탭에서 다음을 바꿀 수 있습니다.
   - 확정 방식: 시간 끝나기 직전 확정 / 즉시 확정 / 선택만
   - 적용할 게임 종류
   - 경량 모드 전환 시간

| 확정 방식 | 동작 |
|---|---|
| 시간 끝나기 직전 확정 (기본) | 차례가 오면 바로 선택해 두고, 남은 시간이 설정값(기본 5초)이 되면 확정 |
| 즉시 확정 | 차례가 오자마자 확정 |
| 선택만 | 선택만 해 두고 확정은 직접 |

## 진행 상황

| 단계 | 내용 | 상태 |
|---|---|---|
| M1 | 클라이언트 탐지, REST/WebSocket 연결, 이벤트 기록 | ✅ |
| M2 | 트레이, 경량 모드, 대시보드 | ✅ |
| M3 | 자동 수락 | ✅ |
| M4~M5 | 자동 픽/밴 (호버, 확정 방식, 사용자 개입 감지, 큐 필터) | 구현, 실전 확인 대기 |
| M6 | 픽·밴 편집(초성 검색, 드래그 정렬), 설정 화면 | ✅ |

다음 작업 목록은 [AGENTS.md](AGENTS.md#다음에-할-일-우선순위-순)에 있습니다.

## 개발

요구 사항: Windows 10/11, Rust(stable, MSVC), Node 20+, pnpm, WebView2(Windows 11 기본 포함)

```sh
pnpm install
pnpm tauri dev          # 개발 실행 (Vite 포트 5180)
pnpm tauri build        # 릴리스 빌드 / 설치 파일
cd src-tauri && cargo test
pnpm check              # 프론트엔드 타입 검사
```

- 구조, 규칙, LCU에서 실제로 확인한 사실, 테스트 방법: [AGENTS.md](AGENTS.md)
- 설계 문서: [docs/DESIGN.md](docs/DESIGN.md)
- 디버그 빌드는 받은 LCU 이벤트를 `%LOCALAPPDATA%\com.autolol.app\logs\events\*.jsonl`에 기록합니다. 테스트 데이터로 쓰려면 `python scripts/anonymize_events.py <입력> <출력>`으로 개인 정보를 먼저 지웁니다.
- 설정 파일: `%APPDATA%\com.autolol.app\config.json`

## 기술 스택

Tauri 2 · Rust (tokio, reqwest/tokio-tungstenite + native-tls, sysinfo) · SvelteKit (Svelte 5, adapter-static) · TypeScript

## 주의

- LCU는 Riot이 공식 지원하지 않는 API라서 패치에 따라 동작이 바뀔 수 있습니다.
- 클라이언트의 로비와 챔피언 선택만 자동화하며, 인게임 자동화는 하지 않습니다.
- Riot Games와 관련 없는 개인 프로젝트입니다. 앱 아이콘은 자체 디자인입니다.
