<script lang="ts">
  import { onMount } from "svelte";
  import {
    getChampions,
    getConfig,
    getSnapshot,
    onChampions,
    onConfig,
    onLog,
    onStatus,
    saveConfig,
    setToggle,
    type Champion,
    type Config,
    type LogLine,
    type Status,
    type Toggle,
  } from "$lib/ipc";
  import ChampionLists from "$lib/components/ChampionLists.svelte";
  import Dashboard from "$lib/components/Dashboard.svelte";
  import Icon from "$lib/components/Icon.svelte";
  import Settings from "$lib/components/Settings.svelte";
  import UpdateBar from "$lib/components/UpdateBar.svelte";

  const MAX_LOGS = 200;

  type Tab = "dashboard" | "champions" | "settings";

  let tab = $state<Tab>("dashboard");
  let status = $state<Status>({
    connection: { state: "searching" },
    phase: null,
    champStage: null,
    lastPick: null,
    lastBan: null,
  });
  let logs = $state<LogLine[]>([]);
  let config = $state<Config | null>(null);
  let champions = $state<Champion[]>([]);
  let error = $state<string | null>(null);

  // 픽·밴 탭은 자동 픽이나 자동 밴이 켜져 있을 때만 보인다.
  const champsOn = $derived(
    !!config && (config.champSelect.pickEnabled || config.champSelect.banEnabled),
  );
  const tabs = $derived(
    [
      { key: "dashboard" as Tab, label: "대시보드", show: true },
      { key: "champions" as Tab, label: "픽·밴", show: champsOn },
      { key: "settings" as Tab, label: "설정", show: true },
    ].filter((t) => t.show),
  );
  $effect(() => {
    if (tab === "champions" && config && !champsOn) tab = "dashboard";
  });

  const connLabel = $derived.by(() => {
    const c = status.connection;
    if (c.state === "connected") return "연결됨";
    if (c.state === "connecting") return "연결 중";
    return "연결 안 됨";
  });

  async function run(p: Promise<Config>) {
    try {
      config = await p;
      error = null;
    } catch (e) {
      error = String(e);
    }
  }
  const toggle = (kind: Toggle, on: boolean) => run(setToggle(kind, on));
  const save = (next: Config) => run(saveConfig(next));

  onMount(() => {
    const unlisten: Promise<() => void>[] = [];
    // 놓치는 이벤트가 없도록 구독을 먼저 걸고 스냅샷을 받는다.
    unlisten.push(onStatus((s) => (status = s)));
    unlisten.push(onLog((l) => (logs = [...logs, l].slice(-MAX_LOGS))));
    unlisten.push(onConfig((c) => (config = c)));
    unlisten.push(onChampions((c) => (champions = c)));
    getConfig().then((c) => (config = c));
    getChampions().then((c) => (champions = c));
    getSnapshot().then((snap) => {
      const { logs: l, ...s } = snap;
      status = s;
      logs = l;
    });
    return () => unlisten.forEach((p) => p.then((f) => f()));
  });
</script>

<main>
  <header>
    <img src="/favicon.png" alt="" width="20" height="20" />
    <span class="app">Auto LoL</span>
    <div class="tabs" role="tablist" aria-label="화면">
      {#each tabs as t (t.key)}
        <button
          role="tab"
          aria-selected={tab === t.key}
          class:on={tab === t.key}
          onclick={() => (tab = t.key)}>{t.label}</button
        >
      {/each}
    </div>
    <span class="conn {status.connection.state}" role="status"><i></i>{connLabel}</span>
  </header>

  {#if error}
    <div class="infobar" role="alert">
      <Icon name="warn" />
      <div class="msg">
        <strong>설정을 저장하지 못했습니다.</strong>
        <span>잠시 뒤 다시 바꿔 보세요. 계속되면 앱을 다시 켜 주세요.</span>
        <details>
          <summary>자세히</summary>
          <code>{error}</code>
        </details>
      </div>
      <button class="dismiss" aria-label="닫기" onclick={() => (error = null)}>
        <Icon name="close" />
      </button>
    </div>
  {/if}

  <UpdateBar />

  <div class="body">
    {#if tab === "dashboard"}
      <Dashboard {status} {logs} {config} ontoggle={toggle} />
    {:else if !config}
      <p class="muted">설정을 불러오는 중…</p>
    {:else if tab === "champions"}
      <ChampionLists {config} {champions} onsave={save} />
    {:else}
      <Settings {config} onsave={save} />
    {/if}
  </div>
</main>

<style>
  /* Windows 11 다크 테마 구조에 앱 아이콘의 금색을 강조색으로 쓴다. 밴은 빨강 계열. */
  :global(:root) {
    --bg: #202020;
    --surface: #2b2b2b;
    --surface-2: #323232;
    --hover: rgba(255, 255, 255, 0.06);
    --stroke: rgba(255, 255, 255, 0.07);
    --stroke-2: rgba(255, 255, 255, 0.12);
    --text: #ffffff;
    --text-2: #c5c5c5;
    --text-3: #a0a0a0;
    --accent: #e3b75c;
    --accent-soft: rgba(227, 183, 92, 0.14);
    --on-accent: #1a1a1a;
    --ban: #ff99a4;
    --ban-soft: rgba(255, 153, 164, 0.1);
    --ban-line: rgba(255, 153, 164, 0.35);
    --success: #6ccb5f;
    --caution: #fce100;
    --critical: #ff99a4;
    color-scheme: dark;
    font-family: "Segoe UI Variable Text", "Segoe UI", "Malgun Gothic", sans-serif;
    font-size: 14px;
    line-height: 20px;
    background: var(--bg);
    color: var(--text);
    accent-color: var(--accent);
    caret-color: var(--accent);
    scrollbar-color: #5c5c5c transparent;
  }
  :global(::selection) {
    background: rgba(227, 183, 92, 0.35);
    color: var(--text);
  }
  :global(::placeholder) {
    color: var(--text-3);
    opacity: 1;
  }
  :global(body) {
    margin: 0;
  }
  :global(h2) {
    font-size: 14px;
    font-weight: 600;
    margin: 24px 0 8px;
  }
  :global(h2:first-child) {
    margin-top: 0;
  }
  :global(.stack) {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  :global(.muted) {
    color: var(--text-2);
  }
  :global(button) {
    font: inherit;
  }
  :global(input),
  :global(select) {
    font: inherit;
    color: var(--text);
  }
  :global(:focus-visible) {
    outline: 2px solid var(--text);
    outline-offset: 2px;
  }
  main {
    display: flex;
    flex-direction: column;
    height: 100vh;
  }
  header {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 10px 24px 0;
  }
  .app {
    font-weight: 600;
    letter-spacing: 0.01em;
    margin-right: 16px;
  }
  .tabs {
    display: flex;
    flex: 1;
  }
  .tabs button {
    position: relative;
    background: none;
    border: 0;
    border-radius: 4px;
    color: var(--text-2);
    padding: 8px 12px 10px;
    cursor: pointer;
  }
  .tabs button:hover {
    background: var(--hover);
    color: var(--text);
  }
  .tabs button.on {
    color: var(--text);
    font-weight: 600;
  }
  /* 선택 표시: 글자 아래 짧은 막대 (픽·밴 탭의 세그먼트도 같은 표시를 쓴다) */
  .tabs button.on::after {
    content: "";
    position: absolute;
    left: 50%;
    bottom: 2px;
    width: 16px;
    height: 3px;
    margin-left: -8px;
    border-radius: 2px;
    background: var(--accent);
  }
  .conn {
    display: flex;
    align-items: center;
    gap: 6px;
    color: var(--text-2);
    font-size: 12px;
  }
  .conn i {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--text-3);
  }
  .conn.connected i {
    background: var(--success);
  }
  .conn.connecting i {
    background: var(--caution);
    animation: pulse 1.2s ease-in-out infinite alternate;
  }
  @keyframes pulse {
    from {
      opacity: 1;
    }
    to {
      opacity: 0.35;
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .conn.connecting i {
      animation: none;
    }
  }
  .infobar {
    display: flex;
    align-items: flex-start;
    gap: 12px;
    margin: 12px 24px 0;
    padding: 10px 8px 10px 14px;
    background: #442726;
    border: 1px solid rgba(255, 153, 164, 0.3);
    border-radius: 4px;
    color: var(--critical);
  }
  .infobar :global(.icon) {
    margin-top: 2px;
  }
  .msg {
    flex: 1;
    display: flex;
    flex-direction: column;
    gap: 2px;
    color: var(--text);
  }
  .msg strong {
    font-weight: 600;
  }
  .msg span,
  .msg summary {
    color: var(--text-2);
    font-size: 12px;
  }
  .msg summary {
    cursor: pointer;
    width: fit-content;
  }
  .msg code {
    display: block;
    margin-top: 4px;
    font-family: "Cascadia Mono", Consolas, monospace;
    font-size: 12px;
    color: var(--text-2);
    word-break: break-all;
  }
  .dismiss {
    display: grid;
    place-items: center;
    width: 28px;
    height: 28px;
    background: none;
    border: 0;
    border-radius: 4px;
    color: var(--text-2);
    cursor: pointer;
  }
  .dismiss:hover {
    background: var(--hover);
    color: var(--text);
  }
  .body {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    padding: 16px 24px 20px;
    overflow-y: auto;
  }
</style>
