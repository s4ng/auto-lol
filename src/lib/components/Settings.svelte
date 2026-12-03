<script lang="ts">
  import type { Config, LockMode } from "$lib/ipc";

  let { config, onsave }: { config: Config; onsave: (next: Config) => void } = $props();

  const QUEUES: { id: number; label: string }[] = [
    { id: 420, label: "솔로 랭크" },
    { id: 440, label: "자유 랭크" },
    { id: 400, label: "일반 (드래프트)" },
    { id: 430, label: "일반 (블라인드)" },
    { id: 490, label: "빠른 대전" },
  ];

  const LOCK_MODES: { value: LockMode; label: string; desc: string }[] = [
    { value: "beforeTimeout", label: "시간 끝나기 직전 확정", desc: "바로 선택해 두고, 남은 시간이 설정값이 되면 확정" },
    { value: "instant", label: "즉시 확정", desc: "내 차례가 오자마자 확정" },
    { value: "hoverOnly", label: "선택만", desc: "선택만 해 두고 확정은 직접" },
  ];

  /** 설정 일부를 바꿔 저장한다. */
  function patch(f: (c: Config) => void) {
    const next = $state.snapshot(config) as Config;
    f(next);
    onsave(next);
  }

  const num = (e: Event) => Number((e.currentTarget as HTMLInputElement).value);

  function toggleQueue(id: number, on: boolean) {
    patch((c) => {
      const set = new Set(c.champSelect.queues);
      if (on) set.add(id);
      else set.delete(id);
      c.champSelect.queues = [...set];
    });
  }

  const lightweightLabel = $derived.by(() => {
    const s = config.app.lightweightAfterSec;
    if (s < 0) return "사용 안 함";
    if (s === 0) return "창을 닫자마자";
    return s >= 60 ? `${Math.round(s / 60)}분 후` : `${s}초 후`;
  });
</script>

<div class="settings">
  <section class="card">
    <h2>자동 수락</h2>
    <div class="row">
      <span>수락 전 대기 (초)</span>
      <input
        type="number"
        min="0"
        max="8"
        step="0.5"
        value={config.autoAccept.delayMs[0] / 1000}
        onchange={(e) => patch((c) => (c.autoAccept.delayMs[0] = Math.round(num(e) * 1000)))}
      />
      <span class="muted">~</span>
      <input
        type="number"
        min="0"
        max="8"
        step="0.5"
        value={config.autoAccept.delayMs[1] / 1000}
        onchange={(e) => patch((c) => (c.autoAccept.delayMs[1] = Math.round(num(e) * 1000)))}
      />
      <span class="muted">사이에서 무작위</span>
    </div>
  </section>

  <section class="card">
    <h2>자동 픽/밴</h2>
    <div class="label">확정 방식</div>
    <div class="radios">
      {#each LOCK_MODES as m (m.value)}
        <label>
          <input
            type="radio"
            name="lockMode"
            checked={config.champSelect.lockMode === m.value}
            onchange={() => patch((c) => (c.champSelect.lockMode = m.value))}
          />
          <span>{m.label}</span>
          <small class="muted">{m.desc}</small>
        </label>
      {/each}
    </div>

    {#if config.champSelect.lockMode === "beforeTimeout"}
      <div class="row">
        <span>남은 시간</span>
        <input
          type="number"
          min="1"
          max="25"
          value={config.champSelect.lockAtSecondsLeft}
          onchange={(e) => patch((c) => (c.champSelect.lockAtSecondsLeft = num(e)))}
        />
        <span class="muted">초일 때 확정</span>
      </div>
    {/if}

    <label class="check">
      <input
        type="checkbox"
        checked={config.champSelect.hoverDuringPlanning}
        onchange={(e) => patch((c) => (c.champSelect.hoverDuringPlanning = e.currentTarget.checked))}
      />
      준비 단계에서 픽 의사 표시 (팀원에게 내 픽을 미리 보여줌)
    </label>
    <label class="check">
      <input
        type="checkbox"
        checked={config.champSelect.protectMyPick}
        onchange={(e) => patch((c) => (c.champSelect.protectMyPick = e.currentTarget.checked))}
      />
      내 픽 1순위 챔피언은 밴하지 않음
    </label>

    <div class="label">적용할 게임</div>
    <div class="queues">
      {#each QUEUES as q (q.id)}
        <label class="check">
          <input
            type="checkbox"
            checked={config.champSelect.queues.includes(q.id)}
            onchange={(e) => toggleQueue(q.id, e.currentTarget.checked)}
          />
          {q.label}
        </label>
      {/each}
    </div>
  </section>

  <section class="card">
    <h2>앱</h2>
    <div class="row">
      <span>창을 닫은 뒤 경량 모드 전환</span>
      <select
        value={String(config.app.lightweightAfterSec)}
        onchange={(e) => patch((c) => (c.app.lightweightAfterSec = num(e)))}
      >
        <option value="0">즉시</option>
        <option value="60">1분 후</option>
        <option value="300">5분 후</option>
        <option value="900">15분 후</option>
        <option value="-1">사용 안 함</option>
        {#if ![0, 60, 300, 900, -1].includes(config.app.lightweightAfterSec)}
          <option value={String(config.app.lightweightAfterSec)}>{lightweightLabel}</option>
        {/if}
      </select>
    </div>
    <p class="muted small">
      경량 모드에서는 화면(WebView)을 내려 메모리를 아끼고, 자동 수락과 픽/밴은 계속 동작합니다.
    </p>
    <label class="check">
      <input
        type="checkbox"
        checked={config.app.startMinimized}
        onchange={(e) => patch((c) => (c.app.startMinimized = e.currentTarget.checked))}
      />
      실행 시 트레이로 바로 숨기기
    </label>
  </section>
</div>

<style>
  .settings {
    display: flex;
    flex-direction: column;
    gap: 12px;
    overflow-y: auto;
    min-height: 0;
  }
  h2 {
    font-size: 14px;
    margin: 0 0 10px;
  }
  .row {
    display: flex;
    align-items: center;
    gap: 8px;
    margin: 6px 0;
  }
  input[type="number"],
  select {
    background: var(--bg);
    border: 1px solid var(--line);
    color: var(--text);
    border-radius: 6px;
    padding: 4px 6px;
    font: inherit;
  }
  input[type="number"] {
    width: 64px;
  }
  .label {
    margin-top: 12px;
  }
  .radios {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .radios label,
  .check {
    display: flex;
    gap: 8px;
    align-items: center;
    cursor: pointer;
    margin: 4px 0;
  }
  .queues {
    display: flex;
    flex-wrap: wrap;
    gap: 4px 16px;
  }
  .muted {
    color: var(--muted);
  }
  .small {
    font-size: 12px;
    margin: 4px 0 8px;
  }
</style>
