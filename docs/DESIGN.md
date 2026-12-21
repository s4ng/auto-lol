# auto-lol 설계 문서

LCU(League Client Update) API로 **매칭 자동 수락**과 **챔피언 선택 픽/밴 자동화**를 제공하는 Windows 트레이 앱.

- 범위(MVP): 자동 수락, 자동 밴, 자동 픽(호버/락인)
- 범위 외: 스펠/룬, 트레이드/스왑 요청 보내기·수락(사용자가 한 교환을 따라가는 것은 함), 인게임 기능 일체

---

## 1. 핵심 결정

| 항목 | 결정 | 이유 |
|---|---|---|
| 프레임워크 | **Tauri 2** | 가벼운 트레이 앱, WebView2 재사용 |
| 코어 로직 위치 | **Rust 백엔드** | 경량 모드에서 WebView를 파괴하므로 로직은 웹뷰 밖에 있어야 함 |
| 프론트엔드 | **Svelte 5 + TypeScript + Vite** | 번들/런타임이 작음, 설정 화면 수준에 충분 |
| 상태 동기화 | 백엔드가 단일 진실 원천(SSOT), 프론트는 스냅샷 조회 + 이벤트 구독 | 웹뷰가 재생성되어도 상태 유실 없음 |
| 이벤트 처리 | 단일 엔진 태스크(액터)가 순차 처리 | 초당 수십 번 오는 session 이벤트의 경쟁 조건 제거 |
| 설정 저장 | `%APPDATA%\auto-lol\config.json`, 챔피언은 **ID로 저장** | 클라이언트 언어/이름 변경에 무관 |

### Rust 주요 크레이트

| 용도 | 크레이트 |
|---|---|
| 비동기 런타임 | `tokio` (Tauri 기본 런타임 공유) |
| REST | `reqwest` (native-tls) |
| WebSocket | `tokio-tungstenite` (native-tls) |
| 직렬화 | `serde`, `serde_json` |
| 프로세스 탐지 | `sysinfo` |
| TLS | `native-tls` (Schannel, Riot 루트 CA가 SHA-1이라 rustls 불가) |
| 알림(연결 토스트) | `tauri-plugin-notification` |
| 로깅 | `tracing`, `tracing-subscriber`, `tracing-appender`(파일 로그) |
| 에러 | `thiserror`, `anyhow` |
| Tauri 플러그인 | `tauri-plugin-single-instance` (중복 실행 방지) |

---

## 2. 아키텍처

```
┌──────────────────────── Tauri Process (항상 살아있음) ────────────────────────┐
│                                                                              │
│  Tray ─────────────┐        WindowManager (GUI ↔ 경량 모드 전환)              │
│                    ▼                ▲                                        │
│  Commands (IPC) ◄──► AppState ──────┘  emit("status", ...) ──► WebView(있을 때) │
│                    ▲   (status, config, champions, logs)                     │
│                    │                                                         │
│  Engine Actor  ◄── mpsc ── LcuSupervisor                                     │
│   ├ GameflowSM            ├ Discovery (프로세스/lockfile)                     │
│   ├ ReadyCheck            ├ HttpClient (Basic auth, TLS)                      │
│   └ ChampSelect           └ WsClient (WAMP 구독, 재연결)                      │
│       └ candidate (순수 함수)                                                 │
└──────────────────────────────────────────────────────────────────────────────┘
                               ▲ https / wss 127.0.0.1:{port}
                         LeagueClientUx.exe
```

### 2.1 태스크 구성

| 태스크 | 역할 |
|---|---|
| `LcuSupervisor` | 클라이언트 탐지 → 연결 → 이벤트를 `EngineMsg`로 변환해 엔진에 전달 → 끊기면 백오프 후 재탐지 |
| `Engine` | `EngineMsg`를 순차 처리. REST 호출은 공유 `HttpClient` 사용. 지연 작업(수락 딜레이, 락인 타이머)은 취소 가능한 타이머로 스케줄 |
| Tauri 메인 | 트레이, 윈도우, IPC 커맨드 |

```rust
enum EngineMsg {
    Connected(LcuHandle),            // 연결 직후 → REST로 현재 상태 동기화
    Disconnected,
    GameflowPhase(Phase),
    ReadyCheck(ReadyCheckData),
    ChampSelectSession(Session),
    ChampSelectEnded,                // session Delete 이벤트
    Timer(TimerKind),                // 엔진이 스스로 예약한 타이머 발화
    ConfigChanged(Arc<Config>),
}
```

---

## 3. LCU 연결

### 3.1 탐지 (Discovery)

설치 경로가 사용자마다 다르므로(예: `E:\Riot Games\League of Legends`) 아래 순서로 시도한다.

1. **프로세스 인자**: `LeagueClientUx.exe`의 커맨드라인에서 `--app-port=`, `--remoting-auth-token=` 파싱
2. **lockfile**: 실패 시(관리자 권한 실행 등으로 인자 접근 불가) 아래 경로의 `lockfile` 읽기
   - 실행 중 프로세스의 exe 경로 디렉터리
   - `C:\ProgramData\Riot Games\RiotClientInstalls.json`의 `associated_client` 키
   - 기본값 `C:\Riot Games\League of Legends`
   - 형식: `LeagueClient:{pid}:{port}:{password}:https`
3. 폴링 주기: 미연결 시 3초. 연결 중에는 폴링하지 않고 WS 종료를 끊김 신호로 사용

### 3.2 HTTP

- `Authorization: Basic base64("riot:{token}")`
- TLS: Riot 루트 인증서(`riotgames.pem`)를 번들해 루트로 등록. 루트가 **SHA-1 서명**이라 rustls(webpki)는 쓰지 않고 **native-tls(Schannel)** 사용. 호스트네임 검증만 끄고 체인 검증은 유지 (M1에서 실클라이언트로 확인)
- 타임아웃 5초, 실패 시 엔진이 다음 이벤트에서 재평가(별도 재시도 루프 없음)

### 3.3 WebSocket (WAMP 1.0)

- `wss://127.0.0.1:{port}/` + 동일 Authorization 헤더
- 구독: `[5, "OnJsonApiEvent_lol-gameflow_v1_gameflow-phase"]`, `..._lol-matchmaking_v1_ready-check`, `..._lol-champ-select_v1_session`
- 수신: `[8, topic, { uri, eventType: Create|Update|Delete, data }]`
- 연결 직후 REST로 `gameflow-phase`, `ready-check`, `session`을 1회 조회 → 챔프 선택 도중 앱을 켜도 정상 동작

### 3.4 사용 엔드포인트

| 메서드 | 경로 | 용도 |
|---|---|---|
| GET | `/lol-gameflow/v1/gameflow-phase` | 현재 단계 |
| GET | `/lol-gameflow/v1/session` | 큐 ID 확인 (`gameData.queue.id`) |
| GET | `/lol-matchmaking/v1/ready-check` | 수락 대기 상태 |
| POST | `/lol-matchmaking/v1/ready-check/accept` | 수락 |
| GET | `/lol-champ-select/v1/session` | 챔프 선택 세션 |
| PATCH | `/lol-champ-select/v1/session/actions/{id}` | `{championId}` 호버 |
| POST | `/lol-champ-select/v1/session/actions/{id}/complete` | 확정 |
| GET | `/lol-champ-select/v1/pickable-champion-ids` | 픽 가능 목록 |
| GET | `/lol-champ-select/v1/bannable-champion-ids` | 밴 가능 목록 |
| GET | `/lol-game-data/assets/v1/champion-summary.json` | 챔피언 ID/이름 (클라이언트 언어) |
| GET | `/lol-game-data/assets/v1/champion-icons/{id}.png` | 아이콘 (GUI용 프록시) |

---

## 4. 엔진 로직

### 4.1 Gameflow 상태 머신

```
None/Lobby ─► Matchmaking ─► ReadyCheck ─► ChampSelect ─► GameStart/InProgress
                  ▲              │               │
                  └── 거절/타임아웃 ┘   닷지/취소 ────┘
```

- `ChampSelect` 진입 시: 큐 ID 확인 → `config.champSelect.queues`에 없으면 해당 세션 비활성
- `ChampSelect` 이탈 시: 챔프 선택 컨텍스트(처리한 action, 사용자 개입 플래그, 타이머) 전부 초기화

### 4.2 자동 수락

> **실측(M1)**: `OnJsonApiEvent_lol-matchmaking_v1_ready-check` 구독으로는 이벤트가 오지 않았다.
> 따라서 **gameflow phase가 `ReadyCheck`로 바뀌는 것을 트리거**로 쓰고, ready-check 이벤트는 오면 보조로 사용한다.

```
on Phase(ReadyCheck) or ReadyCheck(d):
  if !config.autoAccept.enabled → return
  if d.state == InProgress && d.playerResponse == None && !scheduled:
      schedule Timer(Accept) after autoAccept.delayMs (기본 0.25초)
on Timer(Accept):
  d = GET ready-check            // 대기 중 취소/수동 수락 확인
  if still InProgress && None → POST accept
```

### 4.3 챔프 선택

session 이벤트마다 **전체 상태를 재평가**하는 방식(상태 누적 X).

> **실측(M1, 자랭 440)** — fixture: `src-tauri/tests/fixtures/flex_440_draft_swap.jsonl`
> - session `Create`가 phase `ChampSelect` 이벤트보다 **먼저** 온다 → phase에 의존하지 말고 session 자체로 활성화
> - **`localPlayerCellId`가 도중에 바뀐다** (픽 순서 교환 시 7 → 6). 매 이벤트마다 내 셀/액션을 새로 계산
> - `bans.myTeamBans/theirTeamBans`는 밴 완료 후에도 **비어 있다** → 밴된 챔프는 **완료된 `ban` 액션**에서 수집
> - 동시 밴 큐에서는 `PLANNING` 중에도 ban 액션이 `isInProgress: true` → 밴은 `timer.phase == BAN_PICK`일 때만 실행
> - 액션 타입에 `ten_bans_reveal`이 있다 → `ban`/`pick` 외 타입은 무시
> - 타이머 단계: `PLANNING` → `BAN_PICK` → `FINALIZATION` → `GAME_STARTING`
> - 세션에 `queueId`가 있으므로 큐 필터는 세션 값으로 판단
> - `Delete` 이벤트에도 빈 세션 데이터가 실려 온다 → eventType으로 판단

```
on Session(s):
  if !ctx.active → return
  me   = s.myTeam[cellId == s.localPlayerCellId]
  pos  = me.assignedPosition or "default"
  mine = flatten(s.actions).filter(actorCellId == me.cellId && !completed)

  detect_manual_override(mine)                 // 4.4

  for a in mine:
    match (a.type, a.isInProgress, s.timer.phase):
      ("ban",  true, _)          → act(a, pick_ban(s, pos))
      ("pick", false, PLANNING)  → hover_intent(a, pick_champ(s, pos))   // 의사 표시만
      ("pick", true, _)          → act(a, pick_champ(s, pos))
```

**act(action, champ)**

차례가 오면 대기 시간 뒤 `PATCH {championId, completed: true}`로 확정한다. 대기 시간은 픽(`champSelect.pickDelayMs`)과 밴(`champSelect.banDelayMs`)을 따로 설정하고 기본값은 0.25초다. 준비 단계 의사 표시도 픽 대기 시간을 쓴다. (2026-12에 확정 방식 선택(직전 확정/선택만)을 없애고 즉시 확정만 남겼다. 너무 빨라 어색해서 1.5초 고정 지연을 넣었다가, 1.0.3에서 기본 0.25초로 줄이고 수락·픽·밴마다 설정하게 했다.) 지연은 결정 로직이 (액션, 의사 표시/확정)별로 처음 동작 가능해진 시각을 기록해 재고, 기다리는 동안 `Command::Recheck`로 엔진에 마지막 세션의 재평가를 요청한다. 그 사이 사용자가 직접 고르면 개입으로 감지되어 동작하지 않는다.

- 픽은 `champSelect.pickEnabled`, 밴은 `champSelect.banEnabled`가 켜져 있을 때만 한다. 준비 단계 의사 표시는 픽 쪽 설정이다.

- 같은 champ로 이미 호버 중이면 PATCH 생략(이벤트 폭주 방지)
- 후보가 바뀌면(누가 먼저 픽함) 다시 PATCH
- 픽 차례에 기다리는 동안 다른 챔피언이 선택돼 있으면(라인이 바뀌었거나 그 챔피언이 막힘) 후보를 먼저 선택(`Command::Hover`)해 두고, 선택한 뒤 픽 대기 시간이 지나야 확정한다. 밴은 선택 없이 확정만 한다.

**순서·라인 교환 (2026-12)**

결정 로직이 지난 평가 때 내 자리(셀, 포지션, 미완료 액션)를 기억한다. 셀이 바뀌면 픽 순서 교환, 포지션이 바뀌면 라인 교환으로 본다.

- 같은 종류의 교환 전 액션 기록(엔진이 넣은 챔피언, 직접 선택 여부)을 새 액션으로 옮긴다. 새 액션에 이미 있는 챔피언은 교환으로 따라온 것이라 직접 선택으로 보지 않는다. (1.0.1에서는 이것을 직접 선택으로 오인해 자동 픽이 멈췄다.)
- 교환 전에 직접 골랐다면 교환 뒤에도 자동화하지 않는다.
- 다시 고르기(의사 표시, 차례 중 선택)는 바로 한다. 바뀐 자리가 지금 내 차례면 확정은 바뀐 때부터 대기 시간 뒤에 한다(1.0.2까지는 따로 1초). 아직 차례가 아니면 차례가 온 때부터 대기 시간을 잰다.
- 바뀐 라인의 목록(→ 공통 목록)에 쓸 챔피언이 없으면 아무것도 하지 않는다. 전 라인 챔피언이 선택된 채로 남아도 확정하지 않는다.
- 교환 요청을 보내거나 받아 주지는 않는다. 사용자가 클라이언트에서 한 교환을 따라가기만 한다.

### 4.4 사용자 개입 감지

- 엔진이 마지막으로 설정한 championId를 action별로 기록
- 세션의 해당 action championId가 0도 아니고 기록값과도 다르면 → **사용자가 직접 바꾼 것**으로 보고 그 action은 자동화 중단
- 순서·라인 교환으로 액션이 바뀔 때는 기록을 새 액션으로 옮기고, 새 액션에 있던 챔피언은 개입으로 보지 않는다(4.3)
- 트레이/GUI에 "수동 전환됨" 표시

### 4.5 후보 선택 (`candidate.rs`, 순수 함수)

```rust
fn pick_champ(s: &Session, pos: Position, cfg: &Config, pickable: &HashSet<i32>) -> Option<i32>
fn ban_champ (s: &Session, pos: Position, cfg: &Config, bannable: &HashSet<i32>) -> Option<i32>
```

| 제외 조건 | 픽 | 밴 |
|---|:-:|:-:|
| 이미 밴됨 (`bans.*`, 완료된 ban action) | ✓ | ✓ |
| 아군/적군이 이미 픽 확정 | ✓ | ✓ |
| `pickable`/`bannable` 목록에 없음 | ✓ | ✓ |
| 아군이 호버 중 (`championPickIntent`, 진행 중 pick action) | ✓ | ✓ |

- 목록 순서: `picks[pos]` → 비면 `picks.default`
- 후보 없음 → 아무것도 하지 않고 GUI/로그에 알림
- pickable/bannable은 챔프 선택 진입 시 1회 + 내 차례 시작 시 갱신

### 4.6 에러 처리 원칙

- REST 실패는 로그만 남기고 다음 이벤트에서 자연 재평가
- 같은 action에 3회 연속 실패 시 해당 action 자동화 중단(무한 루프 방지)

---

## 5. 설정 스키마

```jsonc
{
  "version": 2,                            // 1 → 2: champSelect.enabled를 pickEnabled/banEnabled로 나눔 (읽을 때 자동 이전)
  "autoAccept": { "enabled": true, "delayMs": 250 },  // 수락까지 대기(밀리초, 0~10000). 버전 1의 [최소, 최대] 배열은 기본값으로 바꿈
  "champSelect": {
    "pickEnabled": true,
    "banEnabled": true,
    "queues": [400, 420, 430, 440, 490],   // 일반(드래프트/블라인드), 솔랭, 자랭, 빠른 대전
    "hoverDuringPlanning": true,
    "pickDelayMs": 250,                    // 픽 확정·의사 표시 전 대기(밀리초, 0~10000)
    "banDelayMs": 250,                     // 밴 확정 전 대기(밀리초, 0~10000)
    "picks": { "top": [86, 122], "jungle": [64], "middle": [103], "bottom": [222], "utility": [412], "default": [103] },
    "bans":  { "default": [157, 238] }
  },
  "app": {
    "lightweightAfterSec": 300,            // 0: 닫자마자, -1: 경량 모드 사용 안 함
    "startMinimized": false
  }
}
```

- 백엔드가 로드/검증/저장. 저장 시 엔진에 `ConfigChanged` 전송 → 즉시 반영
- 스키마 버전 필드로 이후 마이그레이션 대비
- 챔피언 목록(`champion-summary.json`)은 연결 시 받아 `%APPDATA%\auto-lol\champions.json`에 캐시 → 클라이언트 꺼져 있어도 GUI에서 편집 가능

---

## 6. 윈도우 / 트레이 / 경량 모드

### 6.1 상태

```
           창 닫기(X)                 lightweightAfterSec 경과
 [GUI 표시] ─────────► [GUI 숨김] ─────────────────────────► [경량 모드]
     ▲                    │  트레이 클릭                          │ 트레이 클릭
     └────────────────────┘ (show)                               │ (WebviewWindow 재생성)
     ▲───────────────────────────────────────────────────────────┘
```

| 상태 | WebView | 메모리(예상) |
|---|---|---|
| GUI 표시 | 존재, 표시 | WebView2 포함 ~80–150MB |
| GUI 숨김 | 존재, 숨김 | 위와 동일 (빠른 재표시용 유예) |
| 경량 모드 | **destroy** | Rust 프로세스만 ~10–20MB |

### 6.2 구현 포인트

- `WindowEvent::CloseRequested` → `api.prevent_close()` + `window.hide()` + 경량 전환 타이머 시작
- 다시 표시되면 타이머 취소
- 타이머 발화 → `window.destroy()` → WebView2 프로세스 종료
- `RunEvent::ExitRequested { code: None, .. }` → `api.prevent_exit()` (창이 없어도 앱 유지). 트레이 "종료"만 실제 종료(`app.exit(0)`)
- 재생성 시 동일 label(`main`)로 `WebviewWindowBuilder` 생성. 프론트는 마운트 시 `get_snapshot` 호출로 현재 상태 복원
- 이벤트 emit은 창 유무와 무관하게 수행(창이 없으면 무시됨). 단 대용량(세션 JSON)은 보내지 않고 요약 상태만 emit

### 6.3 트레이 메뉴

```
● 연결됨 · 챔피언 선택 중        (비활성 라벨, 상태 표시)
───────────
✓ 자동 수락
✓ 자동 픽
✓ 자동 밴
───────────
열기
종료
```

- 트레이 좌클릭: 창 열기
- 툴팁: 연결 상태 + 현재 단계
- 토글은 config에 저장되며 GUI와 동기화

---

## 7. GUI

| 화면 | 내용 |
|---|---|
| 대시보드 | 연결 상태, 현재 단계, 자동 수락/픽밴 토글, 현재 챔프 선택 요약(내 포지션, 예정 픽/밴, 수동 전환 여부), 최근 로그 |
| 픽/밴 | 포지션 탭(탑/정글/미드/원딜/서폿/기본) × 픽·밴 목록. 챔피언 검색(초성 검색 지원 고려) + 드래그 정렬 |
| 설정 | 대기 시간(수락·픽·밴), 픽 미리 보여 주기, 대상 큐, 시작 프로그램, 경량 모드 전환 시간, 트레이로 시작 |

### IPC

| 커맨드 | 설명 |
|---|---|
| `get_snapshot()` | 연결/단계/챔프 선택 요약/최근 로그 |
| `get_config()` / `save_config(cfg)` | 설정 |
| `get_champions()` | 캐시된 챔피언 목록 |
| `set_toggle(kind, on)` | 자동 수락/픽밴 on/off |
| `check_update()` | GitHub 최신 릴리스 확인. 새 버전이 있으면 `{version, currentVersion}` |
| `install_update()` | 확인한 새 버전을 내려받아 설치 (Windows에서는 앱이 꺼짐) |

| 이벤트 | 페이로드 |
|---|---|
| `status` | 연결 상태, 단계 |
| `champ-select` | 요약(포지션, 예정 픽/밴, 수동 여부) |
| `log` | 로그 1줄 |
| `update-progress` | 업데이트 내려받기 진행률 `{downloaded, total}` |

- 챔피언 아이콘: 커스텀 프로토콜 `lcu-asset://champion/{id}` → 백엔드가 LCU에서 받아 디스크 캐시 후 응답 (웹뷰가 LCU 인증/인증서를 다룰 필요 없음)

### 자동 업데이트

`tauri-plugin-updater`로 GitHub 릴리스에서 새 버전을 받는다. 별도 서버는 없다.

- 엔드포인트: `https://github.com/s4ng/auto-lol/releases/latest/download/latest.json`. 최신 릴리스(프리릴리스 제외)에 올린 `latest.json`을 읽는다. GitHub API가 아니라 파일 다운로드라 요청 제한을 신경 쓰지 않아도 된다.
- 확인 시점: 창이 열려 화면이 새로 그려질 때(`UpdateBar` 마운트). 경량 모드를 꺼서 화면이 계속 남아 있으면, 창으로 돌아왔을 때(focus) 마지막 확인에서 1시간이 지났으면 다시 확인한다. 트레이로만 떠 있을 때는 확인하지 않는다.
- 새 버전이 있으면 창 위쪽에 알림 막대를 띄운다. "업데이트"를 누르면 내려받고(진행률 표시) 설치 프로그램을 passive 모드(`/P /UPDATE /R`)로 실행한 뒤 앱이 꺼진다. 모든 사용자용 설치라 UAC를 묻고, 설치가 끝나면 설치 프로그램이 앱을 다시 켠다. 확인 실패(오프라인, `latest.json` 없음)는 화면에 띄우지 않고 파일 로그에만 남긴다.
- 설치 프로그램 훅은 업데이트(`$UpdateMode = 1`)일 때 시작 프로그램 등록 여부를 다시 묻지 않는다.
- 다시 켤 때 지금 실행 인자를 그대로 넘긴다. 시작 프로그램(`--autostart`)으로 켜진 앱을 업데이트하면 다시 켜질 때도 트레이로만 시작한다.
- 서명: 설치 파일은 minisign 키로 서명하고(`bundle.createUpdaterArtifacts`), 앱은 `plugins.updater.pubkey`로 확인한다. 개인 키를 잃으면 이미 설치된 앱이 새 버전을 받을 수 없으므로 백업해 둔다. 릴리스 절차는 AGENTS.md "릴리스 순서".
- 업데이트 기능은 1.0.3부터 들어 있다. 1.0.2 이하에서는 1.0.3을 직접 설치해야 한다.

---

## 8. 디렉터리 구조

```
auto-lol/
├─ docs/DESIGN.md
├─ package.json            # Svelte + Vite
├─ src/                    # 프론트엔드
│  ├─ lib/ipc.ts           # invoke/listen 래퍼 + 타입
│  ├─ routes/ (Dashboard, Champions, Settings)
│  └─ App.svelte
└─ src-tauri/
   ├─ tauri.conf.json
   ├─ resources/riotgames.pem
   └─ src/
      ├─ main.rs / lib.rs  # Tauri 빌더, 플러그인, RunEvent
      ├─ lcu/
      │  ├─ discovery.rs   # 프로세스/lockfile
      │  ├─ http.rs
      │  ├─ ws.rs
      │  ├─ supervisor.rs
      │  └─ types.rs       # Session, Action, ReadyCheck, Phase ...
      ├─ engine/
      │  ├─ mod.rs         # 액터 루프, 타이머
      │  ├─ ready_check.rs
      │  ├─ champ_select.rs
      │  └─ candidate.rs   # 순수 함수 + 단위 테스트
      ├─ config.rs
      ├─ state.rs          # AppState, 스냅샷
      ├─ commands.rs
      ├─ tray.rs
      ├─ window.rs         # 경량 모드
      ├─ updater.rs        # GitHub 릴리스 자동 업데이트
      └─ assets.rs         # lcu-asset:// 프로토콜
   └─ tests/fixtures/      # 실제 session/ready-check JSON
```

---

## 9. 테스트 전략

- **candidate.rs**: 실제 세션 JSON fixture 기반 단위 테스트 (밴됨/픽됨/아군 호버/블라인드/후보 없음)
- **champ_select.rs**: `HttpClient`를 트레이트로 추상화 → mock으로 "세션 시퀀스 입력 → 호출된 REST 목록" 검증
- **M1에서 fixture 수집 모드**: 수신 이벤트를 `logs/events-*.jsonl`로 덤프하는 디버그 옵션

---

## 10. 마일스톤

| 단계 | 내용 | 완료 기준 | 상태 |
|---|---|---|---|
| M1 | Tauri 스캐폴딩, Discovery, HTTP/WS 연결, 이벤트 로그 덤프 | 클라이언트 켜고 끌 때 자동 연결/재연결, phase 로그 출력 | ✅ |
| M2 | 트레이 + 경량 모드 + 최소 대시보드(연결 상태) | 창 닫고 N초 후 WebView2 프로세스 사라짐, 트레이로 복원 | ✅ (WebView2 6개 ≈346MB → 0) |
| M3 | 자동 수락 | 실제 매칭 수락 | ✅ (매칭 발견 후 약 1초에 수락) |
| M4 | 픽/밴 (instant) + candidate 테스트 | 일반 드래프트에서 자동 밴/픽 | 구현, fixture 재생 테스트 통과, 실전 확인 대기 |
| M5 | 호버, beforeTimeout, 사용자 개입 감지, 큐 필터, 닷지 처리 | 엣지 케이스 체크리스트 통과 | 구현 (호버, 확정 예약, 개입 감지, 큐 필터, 닷지 초기화, 셀 교환) |
| M6 | 픽/밴 편집 GUI, 설정 화면, 아이콘 프로토콜 | GUI로 설정 후 즉시 반영 | ✅ (초성 검색, 드래그 정렬, 아이콘 프로토콜) |
| M7 | 대기 시간 설정, GitHub 릴리스 자동 업데이트 | 설정한 시간대로 동작, 앱 안에서 다음 버전으로 업데이트 | 구현, 실전 확인 대기 |

---

## 11. 엣지 케이스 체크리스트

- [ ] 챔프 선택 도중 앱 실행
- [ ] 클라이언트 재시작 / 로그아웃 / 계정 전환 (토큰·포트 변경)
- [ ] 닷지 → 재매칭 (컨텍스트 초기화)
- [ ] 블라인드 픽 (밴 없음, 포지션 없음)
- [ ] 대상 외 큐 (칼바람 450, 아레나, 사용자 설정)
- [ ] 내가 PATCH한 사이 다른 사람이 같은 챔프 확정
- [ ] 사용자가 직접 챔프 변경/확정
- [ ] 후보가 전부 제외됨
- [ ] 수락 딜레이 중 매칭 취소 / 수동 수락
- [ ] 클라이언트가 관리자 권한으로 실행됨 (커맨드라인 접근 불가 → lockfile)

---

## 12. 주의

- LCU는 비공식 API로 패치에 따라 변경될 수 있다. 엔드포인트/타입은 `lcu/` 계층에 격리한다.
- 클라이언트(로비/챔프 선택) 범위만 자동화하며 인게임 자동화는 하지 않는다.
