# AGENTS.md

이 저장소에서 작업하는 에이전트/개발자를 위한 안내. 처음 작업을 이어받는다면 이 문서 → `docs/DESIGN.md` 순으로 읽는다.

## 프로젝트 한 줄 요약

LoL 클라이언트의 비공식 로컬 API(LCU)로 **매칭 자동 수락**과 **챔프 선택 자동 픽/밴**을 하는 Windows 트레이 앱. Tauri 2(Rust 백엔드) + SvelteKit(Svelte 5, 정적 빌드).

## 현재 상태 (2026-12-03 기준)

| 단계 | 내용 | 상태 |
|---|---|---|
| M1 | 클라이언트 탐지, REST/WebSocket 연결·재연결, 이벤트 기록 | ✅ 실전 확인 |
| M2 | 트레이, 경량 모드(창 닫으면 WebView 해제) | ✅ 실전 확인 (WebView2 약 346MB → 0) |
| M3 | 자동 수락 | ✅ 실전 확인 (매칭 후 약 1초에 수락) |
| M4·M5 | 자동 픽/밴: 호버, 확정 방식 3종, 사용자 개입 감지, 큐 필터, 닷지 초기화, 셀 교환 대응 | 구현 + fixture 재생 테스트 통과, **실전 미확인** |
| M6 | 픽·밴 편집(초성 검색, 드래그 정렬), 설정 화면, 챔피언 아이콘 | ✅ UI 자동화로 확인 |

### 다음에 할 일 (우선순위 순)

1. **자동 픽/밴 실전 확인.** 픽·밴 탭에서 목록을 채우고 대시보드에서 "자동 픽/밴"을 켠 뒤 일반 또는 랭크 게임을 돌린다. 확인할 것:
   - 확정 요청 `PATCH /lol-champ-select/v1/session/actions/{id}` `{championId, completed: true}`가 실제로 확정되는지. 안 되면 `POST .../actions/{id}/complete`로 바꾼다.
   - 준비 단계(PLANNING)에서 픽 의사 표시 PATCH가 받아들여지는지
   - `beforeTimeout` 예약 시점이 맞는지
2. 대시보드에 챔프 선택 요약(내 포지션, 예정 픽/밴, 수동 전환 여부)을 표시한다. 설계 §7의 `champ-select` 이벤트로, 아직 구현하지 않았다.
3. 엔진 실행부 테스트. `LcuHttp`를 트레이트로 추상화하고 mock으로 "세션 시퀀스 → 호출된 REST" 검증(설계 §9). 지금은 결정 로직(`champ_select.rs`)만 테스트한다.
4. 미검증 엣지 케이스:
   - 블라인드 픽(430)
   - 클라이언트 재시작이나 계정 전환 시 재연결
   - 관리자 권한으로 실행된 클라이언트(lockfile 경로로 접속)
5. 릴리스 빌드와 배포(`pnpm tauri build`), 필요하면 시작 프로그램 등록.

범위 밖(하지 않기로 함): 스펠/룬, 트레이드/스왑, **인게임 자동화 일체**.

## 빠른 시작

```sh
pnpm install
pnpm tauri dev                    # 개발 실행. Vite 포트는 5180 (아래 "주의" 참고)
cd src-tauri && cargo test        # Rust 단위 + fixture 재생 테스트
pnpm check                        # 프론트 타입 검사 (svelte-check)
cd src-tauri && cargo fmt         # 커밋 전 포맷
```

- 디버그 빌드 exe(`src-tauri/target/debug/auto-lol.exe`)는 화면을 Vite 개발 서버(`http://localhost:5180`)에서 받는다. exe만 따로 띄울 때는 `pnpm dev`를 먼저 켜 둔다.
- 사용자가 게임 중이면 `cargo build -j 2`처럼 코어 수를 제한한다. `tauri dev`의 파일 감시는 저장할 때마다 다시 빌드하므로 `--no-watch`를 고려한다.
- 실행 중인 exe가 파일을 잠그므로 다시 빌드하기 전에 `taskkill //F //IM auto-lol.exe`로 끈다. 앱은 연결이 끊기면 다시 붙으므로 게임에는 영향이 없다.

## 코드 지도

```
src-tauri/src/
├─ lib.rs              Tauri 빌더: 플러그인, 커맨드, 커스텀 프로토콜, 창 이벤트, ExitRequested 방지
├─ lcu/                LCU 지식은 전부 여기 (패치로 바뀌면 여기만 고친다)
│  ├─ discovery.rs     LeagueClientUx.exe 실행 인자 → 실패 시 lockfile (RiotClientInstalls.json으로 설치 경로 탐색)
│  ├─ http.rs          REST (native-tls + Riot 루트 CA, 호스트네임 검증만 끔)
│  ├─ ws.rs            WAMP 구독/파싱
│  ├─ supervisor.rs    탐지 → API 준비 대기 → 연결 → 끊기면 재탐지 루프
│  └─ types.rs         Phase, LcuEvent, Session/Action/Member, URI 상수
├─ engine/             단일 액터. 모든 이벤트를 순차 처리
│  ├─ mod.rs           이벤트 라우팅, 타이머, Command 실행(REST 호출)
│  ├─ ready_check.rs   자동 수락 (세대 번호로 예약 취소)
│  ├─ champ_select.rs  픽/밴 결정 로직: Session → Vec<Command>  ※ I/O 없음
│  └─ candidate.rs     후보 선택 순수 함수 (Board: 밴/픽/아군 호버 집합)
├─ config.rs           Config 스키마, ConfigStore(watch 채널, 원자적 저장)
├─ settings.rs         설정 변경 단일 진입점: 저장 → 트레이 체크 동기화 → "config" 이벤트
├─ champions.rs        챔피언 목록 캐시, lcu-asset:// 아이콘 프로토콜
├─ state.rs            AppState(연결 상태, 단계, 로그 링버퍼, 현재 LcuHttp) + 이벤트 emit
├─ tray.rs / window.rs 트레이 메뉴, 경량 모드(창 숨김 → N초 후 destroy, 세대 번호로 취소)
├─ commands.rs         IPC 커맨드
└─ recorder.rs         디버그 빌드에서 이벤트를 JSONL로 기록

src/
├─ lib/ipc.ts          백엔드 타입/커맨드/이벤트 래퍼 (Rust 구조체와 1:1로 맞출 것)
├─ lib/hangul.ts       초성 검색
├─ lib/components/     Dashboard, ChampionLists, Settings, ChampIcon
└─ routes/+page.svelte 탭 셸, 전역 상태 보유, 공통 스타일
```

## 지켜야 할 규칙

- **상태의 기준은 백엔드다.** 프론트는 `get_snapshot`/`get_config`/`get_champions`로 받고 이벤트(`status`, `log`, `config`, `champions`)로 갱신한다. 경량 모드에서 WebView가 사라졌다 다시 생기므로 프론트에 상태를 두지 않는다.
- **설정 변경은 `settings::update_config`/`replace_config`만 쓴다.** 직접 `ConfigStore`를 바꾸면 트레이 체크와 프론트가 어긋난다.
- **결정과 실행을 분리한다.** 챔프 선택 로직은 `Command`를 돌려주기만 하고 REST는 `engine/mod.rs`가 호출한다. 새 동작을 넣을 때도 이 구조를 유지해야 fixture 재생 테스트가 가능하다.
- **세션은 매 이벤트 전체 재평가.** 내 셀(`localPlayerCellId`)과 액션 ID를 캐시하지 않는다.
- **챔피언은 ID로 저장**한다. 이름은 클라이언트 언어에 따라 달라진다.
- **fixture에는 개인 정보를 넣지 않는다.** 원본 기록은 `%LOCALAPPDATA%\com.autolol.app\logs\events\`에 있고, 반드시 `python scripts/anonymize_events.py <입력> <출력>`을 거쳐 `src-tauri/tests/fixtures/`에 넣는다. 저장소는 공개(GitHub)다.
- 사용자에게 보이는 문자열(UI, 로그, 트레이)은 한국어로 쓴다. 코드 주석도 한국어를 기본으로 한다.
- 아이콘은 공식 로고를 복제하지 않은 자체 디자인(`assets/icon.svg`)이다. 바꿀 때는 SVG를 고치고 Edge 헤드리스로 PNG를 렌더링한 뒤 `pnpm tauri icon assets/icon.png`를 실행한다. `src-tauri/icons/android`, `src-tauri/icons/ios`는 지운다. 그다음 `touch src-tauri/tauri.conf.json`으로 다시 빌드해야 창 아이콘이 바뀐다.

## LCU 실측 사실 (문서와 다르거나 직관과 다른 것)

fixture: `src-tauri/tests/fixtures/flex_440_draft_swap.jsonl`(픽 순서 교환 포함), `flex_440_draft_readycheck.jsonl`(ready-check 이벤트 포함)

- **TLS:** Riot 루트 CA가 SHA-1 서명이라 rustls(webpki)를 쓸 수 없다. native-tls(Schannel)를 쓴다.
- **ready-check 이벤트는 올 때도 있고 안 올 때도 있다.** 첫 판에는 0건, 두 번째 판에는 왔다. 그래서 자동 수락은 gameflow `ReadyCheck` 진입을 주 트리거로 쓰고 ready-check 이벤트는 보조로 쓴다.
- **session `Create`가 phase `ChampSelect`보다 먼저 온다.** 단계 이벤트에 의존하지 말고 세션 이벤트 자체로 판단한다.
- **`localPlayerCellId`가 도중에 바뀐다.** 픽 순서를 교환하면 7에서 6으로 바뀌었고, 내 액션 ID도 15에서 12로 바뀌었다.
- **`bans.myTeamBans`/`theirTeamBans`는 밴이 끝난 뒤에도 비어 있다.** 밴된 챔피언은 완료된 `ban` 액션에서 모은다.
- **동시 밴 큐는 PLANNING 중에도 ban 액션이 `isInProgress: true`다.** 그래서 밴은 `timer.phase == "BAN_PICK"`일 때만 한다.
- 액션 타입에 `ten_bans_reveal`이 있다(→ `ActionKind::Other`).
- 타이머 단계 순서는 `PLANNING` → `BAN_PICK` → `FINALIZATION` → `GAME_STARTING`이다.
- 세션 `Delete` 이벤트에도 빈 세션 데이터가 실려 온다. eventType으로 판단한다.
- `champion-summary.json`에 모드 전용 변형(`Jade_*`, ID 60000번대)이 섞여 있다. ID가 10000 미만인 것만 쓴다.
- 클라이언트가 막 켜지면 몇 초간 API 요청이 연결 오류로 실패한다. 그래서 supervisor가 최대 90초 동안 재시도한다.

## 환경 주의 (이 개발 PC)

- **포트 1340–1439는 Windows(Hyper-V 또는 WinNAT)가 예약해 두었다.** 템플릿 기본 포트 1420 대신 5180을 쓴다(`vite.config.js`, `tauri.conf.json`).
- 롤 설치 경로는 `E:\Riot Games\League of Legends`라서 기본 경로(C:)가 아니다. 탐지 로직은 경로를 하드코딩하지 않는다.
- Git: `core.autocrlf=true` 환경이다. `.gitattributes`에서 `eol=lf`로 고정했다.

## 테스트와 확인 방법

- **단위·재생 테스트:** `cargo test`. `champ_select.rs`의 테스트는 fixture를 재생해 Command 시퀀스를 검증한다. 새 fixture를 넣으면 같은 방식으로 재생 테스트를 추가한다.
- **GUI 확인:** 앱을 띄운 상태에서 `powershell -File scripts/ui-shot.ps1 -Tab "픽·밴" -Search "ㄹㅂ" -Out <png>`를 실행한다. UI Automation으로 탭과 버튼을 누르고 창을 캡처한다.
- **경량 모드 확인:** `(Get-Process auto-lol).CloseMainWindow()`로 창을 닫는다. 그 뒤 명령줄에 `com.autolol.app`이 들어간 `msedgewebview2.exe` 프로세스 수가 0이 되는지 본다. 테스트용으로 설정의 `lightweightAfterSec`를 5로 낮추면 빠르다.
- **실전 확인:** 로그 파일(`%LOCALAPPDATA%\com.autolol.app\logs\auto-lol.log.*`)이나 dev 콘솔에서 "단계:", "매칭 수락 완료", "밴 확정", "픽 확정" 줄을 본다.

## 파일 위치 (런타임)

| 내용 | 경로 |
|---|---|
| 설정 | `%APPDATA%\com.autolol.app\config.json` |
| 챔피언 목록 캐시 | `%APPDATA%\com.autolol.app\champions.json` |
| 아이콘 캐시 | `%LOCALAPPDATA%\com.autolol.app\icons\` |
| 로그 (일별, 7개 보관) | `%LOCALAPPDATA%\com.autolol.app\logs\auto-lol.log.*` |
| 이벤트 기록 (디버그 빌드) | `%LOCALAPPDATA%\com.autolol.app\logs\events\*.jsonl` |

## 커밋 규칙

- 사용자가 요청할 때만 커밋·푸시한다. 원격: `https://github.com/s4ng/auto-lol` (`main`)
- 커밋 메시지는 한국어로 쓴다. 커밋 전에 `cargo fmt`, `cargo test`, `pnpm check`를 통과시킨다.
