<script lang="ts">
  import { onMount } from "svelte";
  import {
    getConfig,
    getSnapshot,
    onConfig,
    onLog,
    onStatus,
    setToggle,
    type Config,
    type LogLine,
    type Status,
    type Toggle,
  } from "$lib/ipc";

  const MAX_LOGS = 200;

  let status = $state<Status>({ connection: { state: "searching" }, phase: null });
  let logs = $state<LogLine[]>([]);
  let config = $state<Config | null>(null);
  let error = $state<string | null>(null);

  async function toggle(kind: Toggle, on: boolean) {
    try {
      config = await setToggle(kind, on);
      error = null;
    } catch (e) {
      error = String(e);
    }
  }

  const PHASE_LABEL: Record<string, string> = {
    None: "대기",
    Lobby: "로비",
    Matchmaking: "매칭 중",
    ReadyCheck: "수락 대기",
    ChampSelect: "챔피언 선택",
    GameStart: "게임 시작",
    InProgress: "게임 중",
    Reconnect: "재접속",
    WaitingForStats: "결과 대기",
    PreEndOfGame: "게임 종료",
    EndOfGame: "게임 종료",
  };

  const connLabel = $derived.by(() => {
    const c = status.connection;
    if (c.state === "connected") return `연결됨 · ${c.port}`;
    if (c.state === "connecting") return `연결 중 · ${c.port}`;
    return "클라이언트 찾는 중";
  });

  const fmtTime = (ts: number) =>
    new Date(ts).toLocaleTimeString("ko-KR", { hour12: false });

  onMount(() => {
    const unlisten: Promise<() => void>[] = [];
    // 놓치는 이벤트가 없도록 구독을 먼저 걸고 스냅샷을 받는다.
    unlisten.push(onStatus((s) => (status = s)));
    unlisten.push(
      onLog((l) => {
        logs = [...logs, l].slice(-MAX_LOGS);
      }),
    );
    unlisten.push(onConfig((c) => (config = c)));
    getConfig().then((c) => (config = c));
    getSnapshot().then((snap) => {
      status = { connection: snap.connection, phase: snap.phase };
      logs = snap.logs;
    });
    return () => unlisten.forEach((p) => p.then((f) => f()));
  });
</script>

<main>
  <header>
    <h1>auto-lol</h1>
    <span class="badge {status.connection.state}">{connLabel}</span>
  </header>

  <section class="card">
    <div class="label">현재 단계</div>
    <div class="phase">
      {status.phase ? (PHASE_LABEL[status.phase] ?? status.phase) : "—"}
    </div>
  </section>

  <section class="card toggles">
    <label>
      <input
        type="checkbox"
        checked={config?.autoAccept.enabled ?? false}
        disabled={!config}
        onchange={(e) => toggle("autoAccept", e.currentTarget.checked)}
      />
      자동 수락
    </label>
    <label>
      <input
        type="checkbox"
        checked={config?.champSelect.enabled ?? false}
        disabled={!config}
        onchange={(e) => toggle("champSelect", e.currentTarget.checked)}
      />
      자동 픽/밴 <small>(준비 중)</small>
    </label>
    {#if error}<div class="error">{error}</div>{/if}
  </section>

  <section class="card logs">
    <div class="label">로그</div>
    <ol>
      {#each logs.toReversed() as l (l.ts + l.message)}
        <li class={l.level}><time>{fmtTime(l.ts)}</time>{l.message}</li>
      {:else}
        <li class="empty">아직 로그가 없습니다.</li>
      {/each}
    </ol>
  </section>
</main>

<style>
  :global(:root) {
    --bg: #0f1115;
    --card: #181b22;
    --line: #262a33;
    --text: #e6e8ec;
    --muted: #8b919c;
    --ok: #3fb950;
    --pending: #d29922;
    --warn: #f0883e;
    color-scheme: dark;
    font-family: "Pretendard", "Malgun Gothic", system-ui, sans-serif;
    font-size: 14px;
    background: var(--bg);
    color: var(--text);
  }
  :global(body) {
    margin: 0;
  }
  main {
    display: flex;
    flex-direction: column;
    gap: 12px;
    height: 100vh;
    box-sizing: border-box;
    padding: 16px;
  }
  header {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }
  h1 {
    margin: 0;
    font-size: 18px;
  }
  .badge {
    padding: 4px 10px;
    border-radius: 999px;
    font-size: 12px;
    border: 1px solid var(--line);
    color: var(--muted);
  }
  .badge.connected {
    color: var(--ok);
    border-color: var(--ok);
  }
  .badge.connecting {
    color: var(--pending);
    border-color: var(--pending);
  }
  .card {
    background: var(--card);
    border: 1px solid var(--line);
    border-radius: 8px;
    padding: 12px 14px;
  }
  .label {
    color: var(--muted);
    font-size: 12px;
    margin-bottom: 6px;
  }
  .phase {
    font-size: 20px;
    font-weight: 600;
  }
  .toggles {
    display: flex;
    gap: 20px;
    align-items: center;
    flex-wrap: wrap;
  }
  .toggles label {
    display: flex;
    gap: 6px;
    align-items: center;
    cursor: pointer;
  }
  .toggles small {
    color: var(--muted);
  }
  .error {
    color: var(--warn);
    width: 100%;
  }
  .logs {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }
  ol {
    list-style: none;
    margin: 0;
    padding: 0;
    overflow-y: auto;
    font-family: ui-monospace, Consolas, monospace;
    font-size: 12px;
  }
  li {
    padding: 2px 0;
    white-space: pre-wrap;
    word-break: break-all;
  }
  li.warn {
    color: var(--warn);
  }
  li.empty {
    color: var(--muted);
  }
  time {
    color: var(--muted);
    margin-right: 8px;
  }
</style>
