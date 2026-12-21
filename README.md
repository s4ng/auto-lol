<p align="center"><img src="assets/icon.png" width="96" alt="Auto LoL 아이콘"></p>

# Auto LoL

League of Legends 클라이언트(LCU API)를 이용해 **매칭을 자동으로 수락**하고 **챔피언 선택에서 자동으로 픽·밴**하는 Windows 트레이 앱입니다.

- 매칭이 잡히면 0.25초 뒤에 수락합니다.
- 포지션별 우선순위 목록에 따라 내 차례가 오면 0.25초 뒤에 밴하고 픽합니다. 수락·픽·밴마다 기다리는 시간은 설정 탭에서 바꿀 수 있습니다. 자동 픽과 자동 밴은 따로 켜고 끌 수 있습니다. 이미 밴되거나 픽된 챔피언, 팀원이 고른 챔피언, 미보유 챔피언은 건너뜁니다.
- 직접 다른 챔피언을 고르면 그 픽이나 밴은 자동화를 멈춥니다.
- 창을 열 때 GitHub에 새 버전이 있는지 확인하고, 있으면 알림을 띄웁니다. "업데이트"를 누르면 앱 안에서 내려받아 설치합니다.
- 창을 닫으면 트레이로 숨고, 일정 시간이 지나면 화면(WebView)을 내려 메모리를 아끼는 **경량 모드**로 바뀝니다. 경량 모드에서도 자동화는 계속 동작합니다.

<p align="center">
  <img src="docs/images/dashboard.png" width="49%" alt="대시보드: 자동 수락, 자동 픽, 자동 밴 스위치, 진행 상황(클라이언트 연결, 매칭, 밴, 픽, 게임 시작)과 로그">
  <img src="docs/images/pick-ban.png" width="49%" alt="픽·밴 화면: 포지션별 챔피언 우선순위 목록과 챔피언 검색">
</p>

## 설치

1. [Releases](https://github.com/s4ng/auto-lol/releases/latest)에서 `Auto.LoL_<버전>_x64-setup.exe`를 받아 실행합니다. Windows 10/11 전용입니다. `C:\Program Files\Auto LoL`에 설치되므로 설치할 때 관리자 권한을 묻습니다.
2. 설치 마지막에 **Windows를 시작할 때 자동으로 실행할지** 묻습니다. 켜 두면 컴퓨터를 켤 때 창 없이 트레이에서 시작합니다. 나중에 설정 탭의 "Windows 시작 시 실행"에서 바꿀 수 있습니다.
3. 서명하지 않은 설치 파일이라 Windows SmartScreen 경고가 뜰 수 있습니다. "추가 정보" → "실행"을 누르면 설치됩니다.

## 사용법

1. 앱을 실행하면 롤 클라이언트를 자동으로 찾아 연결합니다. 연결되면 오른쪽 위에 "연결됨"이 뜨고, 트레이 아이콘이 회색에서 컬러로 바뀌며 "롤 연결됨" 알림이 뜹니다.
2. **대시보드**에서 "자동 수락", "자동 픽", "자동 밴"을 켭니다. 트레이 메뉴에서도 켜고 끌 수 있습니다.
   - 아래 **진행 상황**에서 지금 어느 단계(클라이언트 연결 → 매칭 → 밴 → 픽 → 게임 시작)인지 봅니다. 지난 단계는 초록, 진행 중인 단계는 노랑입니다. 오른쪽 "로그 보기"를 누르면 동작 기록이 열립니다.
3. **픽·밴** 탭에서 포지션(탑·정글·미드·원딜·서폿·공통)별로 픽과 밴 챔피언을 추가하고 순서를 정합니다.
   - 검색은 한글, 초성(`ㄹㅂ`), 영문(`rumble`) 모두 됩니다.
   - 포지션 목록을 먼저 쓰고, 그 목록의 챔피언을 모두 쓸 수 없으면 **공통** 목록을 씁니다.
   - 이 탭은 자동 픽이나 자동 밴이 켜져 있을 때만 보이고, 꺼진 쪽 목록은 고를 수 없습니다.
4. **설정** 탭에서 준비 단계 픽 의사 표시, 적용할 게임 종류, Windows 시작 시 실행, 경량 모드 전환 시간을 바꿀 수 있습니다.

## 진행 상황

| 단계 | 내용 | 상태 |
|---|---|---|
| M1 | 클라이언트 탐지, REST/WebSocket 연결, 이벤트 기록 | ✅ |
| M2 | 트레이, 경량 모드, 대시보드 | ✅ |
| M3 | 자동 수락 | ✅ |
| M4~M5 | 자동 픽/밴 (대기 시간 뒤 확정, 준비 단계 의사 표시, 사용자 개입 감지, 큐 필터) | 픽 실전 확인, 밴 재확인 대기 |
| M6 | 픽·밴 편집(초성 검색, 드래그 정렬), 설정 화면 | ✅ |

다음 작업 목록은 [AGENTS.md](AGENTS.md#다음에-할-일-우선순위-순)에 있습니다.

## 개발

요구 사항: Windows 10/11, Rust(stable, MSVC), Node 20+, pnpm, WebView2(Windows 11 기본 포함)

```sh
pnpm install
pnpm tauri dev          # 개발 실행 (Vite 포트 15180)
pnpm tauri build        # 릴리스 빌드, NSIS 설치 파일 생성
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

## 라이선스

[MIT](LICENSE). 이 저장소의 코드와 자체 디자인 아이콘에만 적용됩니다. 앱이 클라이언트에서 받아 보여 주는 챔피언 이름과 아이콘은 Riot Games의 것입니다.

Auto LoL is not endorsed by Riot Games and does not reflect the views or opinions of Riot Games or anyone officially involved in producing or managing Riot Games properties. Riot Games and all associated properties are trademarks or registered trademarks of Riot Games, Inc.
