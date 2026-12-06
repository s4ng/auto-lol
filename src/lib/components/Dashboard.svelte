<script lang="ts">
  import type { Config, LogLine, Outcome, Status, Toggle } from "$lib/ipc";
  import { clock } from "$lib/lol";
  import Icon, { type IconName } from "./Icon.svelte";
  import Switch from "./Switch.svelte";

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
    None: "대기 중",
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

  const headline = $derived.by(() => {
    const c = status.connection.state;
    if (c === "searching") return "롤 클라이언트를 기다리는 중";
    if (c === "connecting") return "롤 클라이언트에 연결하는 중";
    return status.phase ? (PHASE_LABEL[status.phase] ?? status.phase) : "대기 중";
  });
  const subline = $derived(
    status.connection.state === "searching"
      ? "롤 클라이언트를 켜면 자동으로 연결됩니다."
      : null,
  );

  const cs = $derived(config?.champSelect);
  const noQueue = $derived(!!cs && cs.queues.length === 0);

  type Row = {
    kind: Toggle;
    icon: IconName;
    title: string;
    on: boolean;
    outcome: Outcome | null;
    warning: string | null;
  };
  const rows = $derived.by((): Row[] => {
    if (!config || !cs) return [];
    const queueWarn = noQueue
      ? "적용할 게임이 하나도 없어 동작하지 않습니다. 설정에서 게임 종류를 고르세요."
      : null;
    return [
      {
        kind: "autoAccept",
        icon: "accept",
        title: "자동 수락",
        on: config.autoAccept.enabled,
        outcome: null,
        warning: null,
      },
      {
        kind: "autoPick",
        icon: "pick",
        title: "자동 픽",
        on: cs.pickEnabled,
        outcome: status.lastPick,
        warning: cs.pickEnabled
          ? queueWarn
          : null,
      },
      {
        kind: "autoBan",
        icon: "ban",
        title: "자동 밴",
        on: cs.banEnabled,
        outcome: status.lastBan,
        warning: cs.banEnabled
          ? queueWarn
          : null,
      },
    ];
  });

  const OUTCOME_LABEL: Record<Outcome["kind"], string> = {
    done: "완료",
    skipped: "건너뜀",
    manual: "직접 선택",
    failed: "실패",
  };

  // 진행 상황: 지난 단계는 초록, 지금 진행 중인 단계는 노랑(스피너), 아직인 단계는 회색.
  const STEPS = ["클라이언트 연결", "매칭", "밴", "픽", "게임 시작"];
  type StepState = "done" | "active" | "todo";
  /** 끝난 단계 수와 진행 중인 단계 번호(없으면 -1) */
  const progress = $derived.by((): { done: number; active: number } => {
    const c = status.connection.state;
    if (c === "searching") return { done: 0, active: -1 };
    if (c === "connecting") return { done: 0, active: 0 };
    switch (status.phase) {
      case "Matchmaking":
      case "CheckedIntoTournament":
      case "ReadyCheck":
        return { done: 1, active: 1 };
      case "ChampSelect":
        return status.champStage === "pick" ? { done: 3, active: 3 } : { done: 2, active: 2 };
      case "GameStart":
      case "InProgress":
      case "Reconnect":
        return { done: 4, active: 4 };
      default:
        // 연결만 된 상태(로비, 게임 종료 등): 진행 중인 단계 없음
        return { done: 1, active: -1 };
    }
  });
  const stepState = (i: number): StepState =>
    i === progress.active ? "active" : i < progress.done ? "done" : "todo";

  let showLogs = $state(false);
  const shownLogs = $derived(logs.toReversed());
</script>

<div class="dash">
<section class="status">
  <div class="headline">{headline}</div>
  {#if subline}<div class="subline">{subline}</div>{/if}
</section>

<h2>자동화</h2>
<div class="panel">
  {#each rows as r (r.kind)}
    <div class="auto" class:off={!r.on}>
      <span class="lead" class:ban={r.kind === "autoBan"}><Icon name={r.icon} size={20} /></span>
      <div class="text">
        <div class="title">{r.title}</div>
        {#if r.on && r.warning}
          <div class="note warn"><Icon name="warn" size={14} />{r.warning}</div>
        {:else if r.on && r.outcome}
          <div class="note {r.outcome.kind}">
            <span class="tag">{OUTCOME_LABEL[r.outcome.kind]}</span>
            <span>{r.outcome.message}</span>
            <time>{clock(r.outcome.ts)}</time>
          </div>
        {/if}
      </div>
      <Switch label={r.title} checked={r.on} onchange={(on) => ontoggle(r.kind, on)} />
    </div>
  {:else}
    <div class="auto"><div class="text desc">설정을 불러오는 중…</div></div>
  {/each}
</div>

<div class="section-head">
  <h2>진행 상황</h2>
  <button class="link" onclick={() => (showLogs = !showLogs)} aria-expanded={showLogs}>
    {showLogs ? "로그 숨기기" : "로그 보기"}
  </button>
</div>
<div class="panel progress">
  <ol class="steps" aria-label="진행 상황">
    {#each STEPS as label, i (label)}
      {@const st = stepState(i)}
      <li class="step {st}" aria-current={st === "active" ? "step" : undefined}>
        <span class="dot">
          {#if st === "done"}
            <Icon name="check" size={12} />
          {:else if st === "active"}
            <span class="spin"><Icon name="spinner" size={12} /></span>
          {/if}
        </span>
        <span class="label">{label}<span class="sr">{st === "done" ? " (완료)" : st === "active" ? " (진행 중)" : ""}</span></span>
      </li>
    {/each}
  </ol>
</div>

{#if showLogs}
<ol class="logs" aria-label="로그">
  {#each shownLogs as l (l.seq)}
    <li class={l.level}>
      <time>{clock(l.ts)}</time>
      {#if l.level === "warn"}<span class="tag">주의</span>{/if}
      <span class="msg">{l.message}</span>
    </li>
  {:else}
    <li class="empty">아직 기록이 없습니다.</li>
  {/each}
</ol>
{/if}
</div>

<style>
  /* 부모(.body)가 flex 열이라 내용이 줄어들지 않도록 블록으로 감싼다 */
  .dash {
    flex-shrink: 0;
  }
  .headline {
    font-size: 20px;
    line-height: 28px;
    font-weight: 600;
  }
  .subline {
    color: var(--text-2);
    margin-top: 2px;
  }
  h2 {
    margin-top: 24px;
  }
  .section-head h2 {
    margin: 0;
  }

  /* 자동화: 한 패널 안에 구분선으로 나눈 세 줄 */
  .panel {
    background: var(--surface);
    border: 1px solid var(--stroke);
    border-radius: 8px;
  }
  .auto {
    display: flex;
    align-items: center;
    gap: 16px;
    padding: 14px 20px 14px 16px;
  }
  .auto + .auto {
    border-top: 1px solid var(--stroke);
  }
  .lead {
    display: grid;
    place-items: center;
    width: 36px;
    height: 36px;
    border-radius: 6px;
    background: var(--accent-soft);
    color: var(--accent);
    flex-shrink: 0;
  }
  .lead.ban {
    background: var(--ban-soft);
    color: var(--ban);
  }
  .auto.off .lead {
    background: var(--hover);
    color: var(--text-3);
  }
  .text {
    flex: 1;
    min-width: 0;
  }
  .title {
    font-size: 15px;
    font-weight: 600;
  }
  .desc {
    color: var(--text-2);
    font-size: 12px;
    line-height: 16px;
    margin-top: 2px;
  }
  .note {
    display: flex;
    align-items: center;
    gap: 6px;
    margin-top: 6px;
    font-size: 12px;
    line-height: 16px;
    color: var(--text-2);
  }
  .note time {
    color: var(--text-3);
    font-variant-numeric: tabular-nums;
  }
  .note.warn {
    color: var(--caution);
  }
  .tag {
    flex-shrink: 0;
    padding: 0 5px;
    border: 1px solid currentColor;
    border-radius: 3px;
    font-size: 11px;
    line-height: 15px;
  }
  .note.done .tag {
    color: var(--success);
  }
  .note.skipped .tag,
  .note.manual .tag {
    color: var(--caution);
  }
  .note.failed .tag {
    color: var(--critical);
  }

  .section-head {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: 12px;
    margin: 24px 0 8px;
  }
  .link {
    background: none;
    border: 0;
    padding: 0;
    color: var(--text-3);
    font-size: 12px;
    cursor: pointer;
  }
  .link:hover {
    color: var(--text-2);
    text-decoration: underline;
    text-underline-offset: 3px;
  }

  /* 진행 상황: 노드 다섯 개를 선으로 잇는다. 선은 다음 노드가 도달했을 때 초록 */
  .progress {
    padding: 18px 8px 14px;
  }
  .steps {
    list-style: none;
    margin: 0;
    padding: 0;
    display: grid;
    grid-template-columns: repeat(5, 1fr);
  }
  .step {
    position: relative;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 8px;
    padding: 0;
  }
  .step + .step::before {
    content: "";
    position: absolute;
    top: 10px;
    right: calc(50% + 14px);
    left: calc(-50% + 14px);
    height: 2px;
    border-radius: 1px;
    background: var(--stroke-2);
  }
  .step.done + .step.done::before {
    background: var(--success);
  }
  .step.done + .step.active::before {
    background: var(--accent);
  }
  .dot {
    display: grid;
    place-items: center;
    width: 22px;
    height: 22px;
    border-radius: 50%;
    border: 2px solid var(--stroke-2);
    color: var(--on-accent);
    box-sizing: border-box;
  }
  .step.done .dot {
    background: var(--success);
    border-color: var(--success);
  }
  .step.active .dot {
    border-color: var(--accent);
    color: var(--accent);
  }
  .spin {
    display: grid;
    animation: spin 0.9s linear infinite;
  }
  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .spin {
      animation-duration: 3s;
    }
  }
  .sr {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
  }
  .label {
    font-size: 12px;
    line-height: 16px;
    color: var(--text-3);
    text-align: center;
  }
  .step.done .label {
    color: var(--text-2);
  }
  .step.active .label {
    color: var(--accent);
    font-weight: 600;
  }

  /* 로그 */
  .logs {
    list-style: none;
    margin: 12px 0 0;
    max-height: 240px;
    overflow-y: auto;
    padding: 8px 0;
    background: var(--surface);
    border: 1px solid var(--stroke);
    border-radius: 8px;
    font-size: 12px;
    line-height: 18px;
  }
  .logs li {
    display: flex;
    align-items: baseline;
    gap: 10px;
    padding: 2px 16px;
  }
  .logs li .msg {
    color: var(--text-2);
    white-space: pre-wrap;
    word-break: break-word;
  }
  .logs li.warn .msg,
  .logs li.warn .tag {
    color: var(--critical);
  }
  .logs li.empty {
    color: var(--text-3);
  }
  .logs li time {
    color: var(--text-3);
    font-variant-numeric: tabular-nums;
    flex-shrink: 0;
  }
</style>
