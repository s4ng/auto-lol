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
  import Settings from "$lib/components/Settings.svelte";

  const MAX_LOGS = 200;

  type Tab = "dashboard" | "champions" | "settings";
  const TABS: { key: Tab; label: string }[] = [
    { key: "dashboard", label: "대시보드" },
    { key: "champions", label: "픽·밴" },
    { key: "settings", label: "설정" },
  ];

  let tab = $state<Tab>("dashboard");
  let status = $state<Status>({ connection: { state: "searching" }, phase: null });
  let logs = $state<LogLine[]>([]);
  let config = $state<Config | null>(null);
  let champions = $state<Champion[]>([]);
  let error = $state<string | null>(null);

  const connLabel = $derived.by(() => {
    const c = status.connection;
    if (c.state === "connected") return "연결됨";
    if (c.state === "connecting") return "연결 중";
    return "클라이언트 찾는 중";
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
      status = { connection: snap.connection, phase: snap.phase };
      logs = snap.logs;
    });
    return () => unlisten.forEach((p) => p.then((f) => f()));
  });
</script>

<main>
  <header>
    <div class="brand">
      <img src="/favicon.png" alt="" width="24" height="24" />
      <h1>auto-lol</h1>
    </div>
    <nav>
      {#each TABS as t (t.key)}
        <button class:on={tab === t.key} onclick={() => (tab = t.key)}>{t.label}</button>
      {/each}
    </nav>
    <span class="badge {status.connection.state}">{connLabel}</span>
  </header>

  {#if error}<div class="error">{error}</div>{/if}

  {#if tab === "dashboard"}
    <Dashboard {status} {logs} {config} ontoggle={toggle} />
  {:else if !config}
    <p class="muted">설정을 불러오는 중…</p>
  {:else if tab === "champions"}
    <ChampionLists {config} {champions} onsave={save} />
  {:else}
    <Settings {config} onsave={save} />
  {/if}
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
    --accent: #c8aa6e;
    --accent-bg: rgba(200, 170, 110, 0.12);
    color-scheme: dark;
    font-family: "Pretendard", "Malgun Gothic", system-ui, sans-serif;
    font-size: 14px;
    background: var(--bg);
    color: var(--text);
  }
  :global(body) {
    margin: 0;
  }
  :global(.card) {
    background: var(--card);
    border: 1px solid var(--line);
    border-radius: 8px;
    padding: 12px 14px;
  }
  :global(.label) {
    color: var(--muted);
    font-size: 12px;
    margin-bottom: 6px;
  }
  main {
    display: flex;
    flex-direction: column;
    gap: 12px;
    height: 100vh;
    box-sizing: border-box;
    padding: 14px 16px 16px;
  }
  header {
    display: flex;
    align-items: center;
    gap: 16px;
  }
  .brand {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  h1 {
    margin: 0;
    font-size: 17px;
  }
  nav {
    display: flex;
    gap: 4px;
    flex: 1;
  }
  nav button {
    background: transparent;
    border: 0;
    border-bottom: 2px solid transparent;
    color: var(--muted);
    padding: 6px 10px;
    cursor: pointer;
    font: inherit;
  }
  nav button.on {
    color: var(--text);
    border-bottom-color: var(--accent);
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
  .error {
    color: var(--warn);
  }
  .muted {
    color: var(--muted);
  }
</style>
