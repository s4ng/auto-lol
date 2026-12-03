<script lang="ts">
  import type { Config, LogLine, Status, Toggle } from "$lib/ipc";

  let {
    status,
    logs,
    config,
    ontoggle,
  }: {
    status: Status;
    logs: LogLine[];
    config: Config | null;
    ontoggle: (kind: Toggle, on: boolean) => void;
  } = $props();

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

  const pickCount = $derived(
    config
      ? Object.values(config.champSelect.picks).reduce((n, l) => n + l.length, 0)
      : 0,
  );

  const fmtTime = (ts: number) => new Date(ts).toLocaleTimeString("ko-KR", { hour12: false });
</script>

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
      onchange={(e) => ontoggle("autoAccept", e.currentTarget.checked)}
    />
    자동 수락
  </label>
  <label>
    <input
      type="checkbox"
      checked={config?.champSelect.enabled ?? false}
      disabled={!config}
      onchange={(e) => ontoggle("champSelect", e.currentTarget.checked)}
    />
    자동 픽/밴
  </label>
  {#if config?.champSelect.enabled && pickCount === 0}
    <span class="hint">픽 목록이 비어 있습니다. 픽·밴 탭에서 챔피언을 추가하세요.</span>
  {/if}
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

<style>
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
  .hint {
    color: var(--pending);
    font-size: 12px;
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
