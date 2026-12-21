# AGENTS.md

이 저장소에서 작업하는 에이전트/개발자를 위한 안내. 처음 작업을 이어받는다면 이 문서 → `docs/DESIGN.md` 순으로 읽는다.

## 프로젝트 한 줄 요약

LoL 클라이언트의 비공식 로컬 API(LCU)로 **매칭 자동 수락**과 **챔프 선택 자동 픽/밴**을 하는 Windows 트레이 앱. Tauri 2(Rust 백엔드) + SvelteKit(Svelte 5, 정적 빌드).

## 현재 상태 (2026-12-21 기준, 1.0.3)

| 단계 | 내용 | 상태 |
|---|---|---|
| M1 | 클라이언트 탐지, REST/WebSocket 연결·재연결, 이벤트 기록 | ✅ 실전 확인 |
| M2 | 트레이, 경량 모드(창 닫으면 WebView 해제) | ✅ 실전 확인 (WebView2 약 346MB → 0) |
| M3 | 자동 수락 | ✅ 실전 확인 (매칭 후 약 1초에 수락) |
| M4·M5 | 자동 픽/밴: 대기 시간(설정, 기본 0.25초) 뒤 확정, 준비 단계 의사 표시, 사용자 개입 감지, 큐 필터, 닷지 초기화, 순서·라인 교환 따라가기(교환 뒤 픽 대기 시간만큼 기다려 확정) | 픽·의사 표시·개입 감지 ✅ 실전 확인. 밴은 bannable `[-1]` 버그 수정 후 **재확인 필요**. 교환 따라가기는 **실전 확인 필요** |
| M6 | 픽·밴 편집(초성 검색, 드래그 정렬), 설정 화면, 챔피언 아이콘 | ✅ UI 자동화로 확인 |
| M7 | 대기 시간 설정(수락·픽·밴, 기본 0.25초), GitHub 릴리스 자동 업데이트 | 대기 시간 화면, 업데이트 알림·실패 표시는 테스트 서버로 확인. 실제 업데이트(내려받기 → UAC → 설치 → 다시 켜짐)는 **확인 필요** |

### 다음에 할 일 (우선순위 순)

1. **자동 밴 실전 재확인.** 2026-12-05 첫 판에서 bannable 목록이 `[-1]`이라 밴을 건너뛰었다(수정함). 밴 목록을 채우고 다시 돌려 "밴 확정" 로그와 클라이언트 결과를 본다. 연결 알림(토스트)도 눈으로 확인한다.
2. **순서·라인 교환 실전 확인.** 2026-12-09 판에서 교환 뒤 "직접 픽을 골라서 자동 픽을 멈췄습니다"가 떠서 자동 픽이 멈췄다. 교환으로 받은 액션에 이미 챔피언이 있어서 직접 선택으로 오인한 것으로 보고 고쳤다(`champ_select.rs`의 `follow_seat`). 릴리스 빌드라 이벤트 기록이 없어 원인은 추정이다. 디버그 빌드로 교환해 보고 "픽 순서가 바뀌었습니다"·"라인이 바뀌었습니다" 뒤 픽 대기 시간이 지나 "픽 확정"이 나오는지 본다. 이벤트 기록에서 아래 두 가지도 확인해 "LCU 실측 사실"에 옮긴다.
   - 픽 순서 교환 직후 새 픽 액션의 `championId`가 내 선택인지, 원래 그 자리 아군의 선택인지
   - 라인 교환(`positionSwaps`) 때 `assignedPosition`만 바뀌는지, 셀도 바뀌는지
3. **자동 업데이트 실전 확인.** 업데이트 기능은 1.0.3부터 들어 있으므로 1.0.3은 직접 설치한다. 다음 버전을 릴리스해(`latest.json` 포함) 1.0.3에서 창을 열었을 때 알림 막대 → 내려받기 진행률 → UAC → 설치 → 앱이 다시 켜지는지 본다.
4. 대시보드에 챔프 선택 요약(내 포지션, 예정 픽/밴, 수동 전환 여부)을 표시한다. 지금은 "진행 상황" 카드(클라이언트 연결 → 매칭 → 밴 → 픽 → 게임 시작)만 있다. 단계는 `Status.champStage`(`engine/champ_select.rs`의 `stage`)로 알린다. 진행 상황 카드가 실제 게임에서 단계대로 넘어가는지도 아직 확인하지 않았다.
5. 엔진 실행부 테스트. `LcuHttp`를 트레이트로 추상화하고 mock으로 "세션 시퀀스 → 호출된 REST" 검증(설계 §9). 지금은 결정 로직(`champ_select.rs`)만 테스트한다.
6. 미검증 엣지 케이스:
   - 블라인드 픽(430)
   - 클라이언트 재시작이나 계정 전환 시 재연결
   - 관리자 권한으로 실행된 클라이언트(lockfile 경로로 접속)

범위 밖(하지 않기로 함): 스펠/룬, 트레이드/스왑 요청 보내기·수락(사용자가 한 교환을 따라가는 것은 한다), **인게임 자동화 일체**.

## 빠른 시작

```sh
pnpm install
pnpm tauri dev                    # 개발 실행. Vite 포트는 15180 (아래 "주의" 참고)
cd src-tauri && cargo test        # Rust 단위 + fixture 재생 테스트
pnpm check                        # 프론트 타입 검사 (svelte-check)
cd src-tauri && cargo fmt         # 커밋 전 포맷
```

- 디버그 빌드 exe(`src-tauri/target/debug/auto-lol.exe`)는 화면을 Vite 개발 서버(`http://localhost:15180`)에서 받는다. exe만 따로 띄울 때는 `pnpm dev`를 먼저 켜 둔다.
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
├─ autostart.rs        Windows 시작 프로그램 등록(HKCU Run "Auto LoL", 인자 --autostart면 트레이로 시작)
├─ config.rs           Config 스키마, ConfigStore(watch 채널, 원자적 저장)
├─ settings.rs         설정 변경 단일 진입점: 저장 → 트레이 체크 동기화 → "config" 이벤트
├─ champions.rs        챔피언 목록 캐시, lcu-asset:// 아이콘 프로토콜
├─ state.rs            AppState(연결 상태, 단계, 로그 링버퍼, 현재 LcuHttp) + 이벤트 emit
├─ tray.rs / window.rs 트레이 메뉴, 경량 모드(창 숨김 → N초 후 destroy, 세대 번호로 취소)
├─ commands.rs         IPC 커맨드
├─ updater.rs          GitHub 릴리스 latest.json으로 새 버전 확인·설치 (tauri-plugin-updater)
└─ recorder.rs         디버그 빌드에서 이벤트를 JSONL로 기록

src/
├─ lib/ipc.ts          백엔드 타입/커맨드/이벤트 래퍼 (Rust 구조체와 1:1로 맞출 것)
├─ lib/hangul.ts       초성 검색
├─ lib/components/     Dashboard, ChampionLists, Settings, ChampIcon, UpdateBar(창이 열릴 때 업데이트 확인·알림)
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
- 아이콘은 평면 디자인을 유지한다(광택·베벨·그림자 없음). 금색(#e3b75c) 바탕에 남색(#13304f) L이다. 롤 클라이언트 아이콘(어두운 바탕에 금색)과 헷갈리지 않도록 바탕을 금색으로 둔다. 작은 트레이 크기에서도 L이 또렷해야 한다.
- 트레이 아이콘은 클라이언트에 연결되면 컬러(기본 창 아이콘), 아니면 회색(`src-tauri/icons/tray-gray.png`, `include_image!`로 포함)이다. 연결될 때 "롤 연결됨" 알림(tauri-plugin-notification)도 띄운다. icon.svg를 고치면 `python scripts/gray_icon.py`로 `assets/icon-gray.svg`를 다시 만들고, Edge 헤드리스로 `assets/icon-gray.png`를 렌더링한 뒤 `pnpm tauri icon assets/icon-gray.png -o <임시 폴더> --png 64`로 만든 64x64.png를 `tray-gray.png`로 복사한다. `static/favicon.png`는 `src-tauri/icons/64x64.png` 사본이다.
- **화면은 Windows 11 설정 앱의 구조에 앱 아이콘의 색을 입힌다.** 색과 글꼴은 `+page.svelte`의 CSS 변수만 쓴다. 강조색은 아이콘의 금색 `--accent`(#e3b75c)이고, **밴은 항상 빨강 계열 `--ban`**으로 픽과 구분한다. 보조 글자색 `--text-3`(#a0a0a0)은 대비 4.5:1을 맞춘 값이라 더 어둡게 하지 않는다.
- 켜고 끄는 설정은 `Switch`, 설정 한 줄은 `SettingRow`로 만든다. 대시보드의 핵심 세 기능은 한 패널 안의 줄로 묶어 부가 설정과 모양을 다르게 한다.
- 아이콘은 `Icon.svelte`의 자체 SVG만 쓴다(포지션 아이콘도 자체 디자인). 유니코드 기호·이모지를 아이콘 대신 쓰지 않는다. 그라데이션, 광택, 발광 효과, 상자 한쪽 면에만 긋는 색 막대도 쓰지 않는다.
- 사용자에게 보이는 로그(`log_info`/`log_warn`)에는 LCU, pid, 포트, 파일 경로, 영문 enum을 넣지 않는다. 진단 정보는 `tracing`으로 파일 로그에만 남긴다. 자동 픽/밴 결과는 `AppState::set_outcome`으로 남겨 대시보드에 "지난 결과"로 보인다.
- 디자인 점검은 Impeccable 플러그인(`/impeccable critique`, `polish`)을 쓴다. 기록은 `.impeccable/critique/`에 남는다. WebView2 화면 검사는 앱을 `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS="--remote-debugging-port=9222 --remote-debugging-address=127.0.0.1"`로 띄운 뒤 `impeccable detect --cdp 9222 --target 15180`으로 한다.

## LCU 실측 사실 (문서와 다르거나 직관과 다른 것)

fixture: `src-tauri/tests/fixtures/flex_440_draft_swap.jsonl`(픽 순서 교환 포함), `flex_440_draft_readycheck.jsonl`(ready-check 이벤트 포함)

- **TLS:** Riot 루트 CA가 SHA-1 서명이라 rustls(webpki)를 쓸 수 없다. native-tls(Schannel)를 쓴다.
- **ready-check 이벤트는 올 때도 있고 안 올 때도 있다.** 첫 판에는 0건, 두 번째 판에는 왔다. 그래서 자동 수락은 gameflow `ReadyCheck` 진입을 주 트리거로 쓰고 ready-check 이벤트는 보조로 쓴다.
- **session `Create`가 phase `ChampSelect`보다 먼저 온다.** 단계 이벤트에 의존하지 말고 세션 이벤트 자체로 판단한다.
- **`localPlayerCellId`가 도중에 바뀐다.** 픽 순서를 교환하면 7에서 6으로 바뀌었고, 내 액션 ID도 15에서 12로 바뀌었다. 액션은 셀에 붙어 있고 사람과 `assignedPosition`이 셀을 옮겨 간다(탑이던 내가 셀 6으로 가도 탑). 교환으로 들어간 자리가 마침 픽 차례면 그 액션이 바로 `isInProgress: true`다.
- **`bans.myTeamBans`/`theirTeamBans`는 밴이 끝난 뒤에도 비어 있다.** 밴된 챔피언은 완료된 `ban` 액션에서 모은다.
- **동시 밴 큐는 PLANNING 중에도 ban 액션이 `isInProgress: true`다.** 그래서 밴은 `timer.phase == "BAN_PICK"`일 때만 한다.
- **`bannable-champion-ids`가 밴 단계에서도 `[-1]`을 돌려준다**(2026-12-05, 자유랭크 440). 양수 ID가 없으면 제한 없음으로 본다(`engine/mod.rs`의 `parse_id_list`).
- 확정 요청 `PATCH /lol-champ-select/v1/session/actions/{id}` `{championId, completed: true}`로 픽이 실제로 확정된다(2026-12-05 실전 확인). 준비 단계(PLANNING)의 픽 의사 표시 PATCH도 받아들여진다.
- 액션 타입에 `ten_bans_reveal`이 있다(→ `ActionKind::Other`).
- 타이머 단계 순서는 `PLANNING` → `BAN_PICK` → `FINALIZATION` → `GAME_STARTING`이다.
- 세션 `Delete` 이벤트에도 빈 세션 데이터가 실려 온다. eventType으로 판단한다.
- `champion-summary.json`에 모드 전용 변형(`Jade_*`, ID 60000번대)이 섞여 있다. ID가 10000 미만인 것만 쓴다.
- 클라이언트가 막 켜지면 몇 초간 API 요청이 연결 오류로 실패한다. 그래서 supervisor가 최대 90초 동안 재시도한다.

## 환경 주의 (이 개발 PC)

- **동적 포트 범위가 1024–15000이라 Windows(Hyper-V 또는 WinNAT)가 이 안의 포트를 부팅마다 다르게 예약한다.** 1420, 5180이 차례로 막혔다(`listen EACCES`). 그래서 범위 밖인 15180을 쓴다(`vite.config.js`, `tauri.conf.json`). 확인: `netsh interface ipv4 show excludedportrange protocol=tcp`.
- 롤 설치 경로는 `E:\Riot Games\League of Legends`라서 기본 경로(C:)가 아니다. 탐지 로직은 경로를 하드코딩하지 않는다.
- Git: `core.autocrlf=true` 환경이다. `.gitattributes`에서 `eol=lf`로 고정했다.

## 테스트와 확인 방법

- **단위·재생 테스트:** `cargo test`. `champ_select.rs`의 테스트는 fixture를 재생해 Command 시퀀스를 검증한다. 새 fixture를 넣으면 같은 방식으로 재생 테스트를 추가한다.
- **GUI 확인:** 앱을 띄운 상태에서 `powershell -File scripts/ui-shot.ps1 -Tab "픽·밴" -Search "ㄹㅂ" -Out <png>`를 실행한다. UI Automation으로 탭과 버튼을 누르고 창을 캡처한다.
- **경량 모드 확인:** `(Get-Process auto-lol).CloseMainWindow()`로 창을 닫는다. 그 뒤 명령줄에 `com.autolol.app`이 들어간 `msedgewebview2.exe` 프로세스 수가 0이 되는지 본다. 테스트용으로 설정의 `lightweightAfterSec`를 5로 낮추면 빠르다.
- **실전 확인:** 로그 파일(`%LOCALAPPDATA%\com.autolol.app\logs\auto-lol.log.*`)이나 dev 콘솔에서 "단계:", "매칭 수락 완료", "밴 확정", "픽 확정" 줄을 본다.

## 릴리스

- `pnpm tauri build`로 Windows용 NSIS 설치 파일(`src-tauri/target/release/bundle/nsis/Auto LoL_<버전>_x64-setup.exe`)만 만든다. 모든 사용자용 설치(`perMachine`)라 기본 경로는 `C:\Program Files\Auto LoL`이고 설치할 때 관리자 권한(UAC)을 묻는다. 시작 프로그램 등록은 설치를 실행한 사용자의 HKCU에 한다.
- 버전은 `src-tauri/tauri.conf.json`, `src-tauri/Cargo.toml`, `package.json` 세 곳을 함께 올린다.
- 설치 프로그램 훅(`src-tauri/windows/hooks.nsh`)이 설치 끝에 "Windows 시작 시 자동 실행" 여부를 묻는다. 레지스트리 값 이름과 인자는 `autostart.rs`와 같아야 한다. 설정 탭의 같은 스위치로 나중에 바꿀 수 있다.
- 실행 파일 이름은 `mainBinaryName`으로 `auto-lol.exe`에 고정했다(제품 이름은 "Auto LoL").
- GitHub 릴리스: `gh release create v<버전> "<설치 파일>" "<latest.json>" --title ... --notes ...`
- **자동 업데이트:** 앱은 최신 릴리스의 `latest.json`(`releases/latest/download/latest.json`)을 읽는다. 그래서 릴리스마다 `latest.json`을 꼭 올리고, 프리릴리스로 만들지 않는다. `bundle.createUpdaterArtifacts`가 켜져 있어 빌드할 때 서명 키가 없으면 빌드가 실패한다.
- **서명 키:** 개인 키는 `%USERPROFILE%\.tauri\auto-lol.key`(비밀번호 없음), 공개 키는 `tauri.conf.json`의 `plugins.updater.pubkey`다. 개인 키는 저장소에 넣지 않는다. 잃어버리면 이미 설치된 앱이 새 버전의 서명을 확인하지 못해 자동 업데이트가 끊기므로 따로 백업한다. `TAURI_SIGNING_PRIVATE_KEY`에는 파일 경로가 아니라 키 내용을 넣는다.

### 릴리스 순서

빌드 스크립트는 따로 두지 않는다. 아래 순서를 그대로 따른다.

1. 버전을 올린다. `src-tauri/tauri.conf.json`, `src-tauri/Cargo.toml`, `package.json` 세 곳을 같은 값으로 바꾼다. `Cargo.lock`은 `cargo check`로 갱신된다. 세 값이 같은지 `grep -n '"version"\|^version' package.json src-tauri/tauri.conf.json src-tauri/Cargo.toml`로 확인한다. 설정 탭의 "정보" 카드는 `tauri.conf.json` 버전을 읽으므로 따로 고칠 것이 없다.
2. 검사: `cd src-tauri && cargo fmt && cargo test`, `pnpm check`.
3. 커밋하고 `main`에 푸시한다. 태그는 6단계에서 `gh release create`가 이 커밋에 붙인다.
4. 실행 중인 앱을 끈다(`taskkill //F //IM auto-lol.exe`). 그다음 서명 키를 넣고 빌드한다(Git Bash): `TAURI_SIGNING_PRIVATE_KEY="$(cat ~/.tauri/auto-lol.key)" TAURI_SIGNING_PRIVATE_KEY_PASSWORD="" pnpm tauri build`. 게임 중이면 끝에 `-- -j 2`를 붙여 코어 수를 제한한다. 설치 파일 옆에 서명(`.exe.sig`)이 생긴다.
5. `python scripts/make_latest_json.py`로 `src-tauri/target/release/bundle/nsis/latest.json`을 만든다. 설치 파일 URL과 서명이 들어간다.
6. `gh release create v<버전> "src-tauri/target/release/bundle/nsis/Auto LoL_<버전>_x64-setup.exe" "src-tauri/target/release/bundle/nsis/latest.json" --title "Auto LoL <버전>" --notes-file <노트>`로 만든다. 릴리스 노트는 한국어로 쓴다. 이전 릴리스(`gh release view v<이전 버전>`)와 같은 형식(설치, 바뀐 점, 알려진 사항)을 따른다. GitHub에서는 파일 이름의 공백이 `.`으로 바뀐다(`Auto.LoL_<버전>_x64-setup.exe`). 노트에 파일 이름을 적을 때는 이 이름을 쓴다.

## 파일 위치 (런타임)

| 내용 | 경로 |
|---|---|
| 설정 | `%APPDATA%\com.autolol.app\config.json` |
| 챔피언 목록 캐시 | `%APPDATA%\com.autolol.app\champions.json` |
| 아이콘 캐시 | `%LOCALAPPDATA%\com.autolol.app\icons\` |
| 로그 (일별, 7개 보관) | `%LOCALAPPDATA%\com.autolol.app\logs\auto-lol.log.*` |
| 이벤트 기록 (디버그 빌드) | `%LOCALAPPDATA%\com.autolol.app\logs\events\*.jsonl` |
| 업데이트 서명 개인 키 (개발 PC) | `%USERPROFILE%\.tauri\auto-lol.key` |

## 커밋 규칙

- 사용자가 요청할 때만 커밋·푸시한다. 원격: `https://github.com/s4ng/auto-lol` (`main`)
- 커밋 메시지는 한국어로 쓴다. 커밋 전에 `cargo fmt`, `cargo test`, `pnpm check`를 통과시킨다.
