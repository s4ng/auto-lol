<script lang="ts">
  import { onMount } from "svelte";
  import { getVersion } from "@tauri-apps/api/app";
  import { getAutostart, setAutostart, type Config } from "$lib/ipc";
  import { QUEUES } from "$lib/lol";
  import SettingRow from "./SettingRow.svelte";
  import Switch from "./Switch.svelte";

  let { config, onsave }: { config: Config; onsave: (next: Config) => void } = $props();

  /** 설정 일부를 바꿔 저장한다. */
  function patch(f: (c: Config) => void) {
    const next = $state.snapshot(config) as Config;
    f(next);
    onsave(next);
  }

  function toggleQueue(id: number, on: boolean) {
    patch((c) => {
      const set = new Set(c.champSelect.queues);
      if (on) set.add(id);
      else set.delete(id);
      c.champSelect.queues = [...set];
    });
  }

  let autostart = $state<boolean | null>(null);
  let autostartError = $state(false);
  let version = $state<string | null>(null);
  onMount(() => {
    getAutostart().then((on) => (autostart = on));
    getVersion().then((v) => (version = v));
  });
  async function toggleAutostart(on: boolean) {
    try {
      autostart = await setAutostart(on);
      autostartError = false;
    } catch {
      autostartError = true;
    }
  }

  /** 대기 시간 선택지(밀리초). 설정 파일에 다른 값이 있으면 그 값도 보여 준다. */
  const DELAY_PRESETS = [0, 250, 500, 1000, 1500, 2000, 3000, 5000];
  const delayLabel = (ms: number) => (ms === 0 ? "즉시" : `${ms / 1000}초`);

  const lightweightLabel = $derived.by(() => {
    const s = config.app.lightweightAfterSec;
    if (s < 0) return "사용 안 함";
    if (s === 0) return "즉시";
    return s >= 60 ? `${Math.round(s / 60)}분 후` : `${s}초 후`;
  });
</script>

{#snippet delaySelect(label: string, value: number, set: (c: Config, ms: number) => void)}
  <select
    aria-label={label}
    value={String(value)}
    onchange={(e) => patch((c) => set(c, Number(e.currentTarget.value)))}
  >
    {#each DELAY_PRESETS as ms (ms)}
      <option value={String(ms)}>{delayLabel(ms)}</option>
    {/each}
    {#if !DELAY_PRESETS.includes(value)}
      <option value={String(value)}>{delayLabel(value)}</option>
    {/if}
  </select>
{/snippet}

<h2>자동 픽/밴</h2>
<div class="stack">
  <SettingRow
    title="픽 미리 보여 주기"
    desc="내 픽 차례가 오기 전, 준비 단계에서 1순위 챔피언을 팀원에게 띄워 둡니다."
  >
    <Switch
      label="픽 미리 보여 주기"
      checked={config.champSelect.hoverDuringPlanning}
      onchange={(on) => patch((c) => (c.champSelect.hoverDuringPlanning = on))}
    />
  </SettingRow>
  <SettingRow
    title="적용할 게임"
    desc="고른 게임 모드에서만 자동 픽/밴을 합니다. 자동 수락은 모든 게임에서 동작합니다."
    note={config.champSelect.queues.length === 0
      ? "하나도 고르지 않아 자동 픽/밴이 동작하지 않습니다."
      : undefined}
  >
    {#snippet below()}
      <div class="queues">
        {#each QUEUES as q (q.id)}
          <label>
            <input
              type="checkbox"
              checked={config.champSelect.queues.includes(q.id)}
              onchange={(e) => toggleQueue(q.id, e.currentTarget.checked)}
            />
            {q.label}
          </label>
        {/each}
      </div>
    {/snippet}
  </SettingRow>
</div>

<h2>대기 시간</h2>
<div class="stack">
  <SettingRow title="자동 수락" desc="매칭이 잡힌 뒤 수락하기까지 기다립니다.">
    {@render delaySelect("자동 수락 대기 시간", config.autoAccept.delayMs, (c, ms) => (c.autoAccept.delayMs = ms))}
  </SettingRow>
  <SettingRow
    title="자동 픽"
    desc="내 픽 차례가 온 뒤 확정하기까지 기다립니다. 픽을 미리 보여 줄 때와 픽 순서·라인을 바꾼 뒤에도 이만큼 기다립니다."
  >
    {@render delaySelect("자동 픽 대기 시간", config.champSelect.pickDelayMs, (c, ms) => (c.champSelect.pickDelayMs = ms))}
  </SettingRow>
  <SettingRow title="자동 밴" desc="내 밴 차례가 온 뒤 확정하기까지 기다립니다.">
    {@render delaySelect("자동 밴 대기 시간", config.champSelect.banDelayMs, (c, ms) => (c.champSelect.banDelayMs = ms))}
  </SettingRow>
</div>

<h2>앱</h2>
<div class="stack">
  <SettingRow
    title="Windows 시작 시 실행"
    desc="컴퓨터를 켜면 창 없이 트레이에서 시작합니다."
    note={autostartError ? "시작 프로그램 등록을 바꾸지 못했습니다. 다시 시도해 주세요." : undefined}
  >
    <Switch
      label="Windows 시작 시 실행"
      checked={autostart ?? false}
      disabled={autostart === null}
      onchange={toggleAutostart}
    />
  </SettingRow>
  <SettingRow
    title="경량 모드"
    desc="창을 닫고 이 시간이 지나면 화면을 그리는 엔진(WebView)을 꺼서 메모리를 약 300MB 아낍니다. 자동 수락과 픽/밴은 계속 동작하고, 트레이 아이콘을 누르면 다시 열립니다."
  >
    <select
      value={String(config.app.lightweightAfterSec)}
      onchange={(e) => patch((c) => (c.app.lightweightAfterSec = Number(e.currentTarget.value)))}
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
  </SettingRow>
  <SettingRow title="트레이로 시작" desc="실행할 때 창을 띄우지 않고 트레이 아이콘만 둡니다.">
    <Switch
      label="트레이로 시작"
      checked={config.app.startMinimized}
      onchange={(on) => patch((c) => (c.app.startMinimized = on))}
    />
  </SettingRow>
</div>

<h2>정보</h2>
<div class="stack">
  <!-- Riot 개발자 정책이 요구하는 법적 고지. 원문 그대로 둔다. -->
  <SettingRow
    title="Auto LoL"
    desc="Auto LoL is not endorsed by Riot Games and does not reflect the views or opinions of Riot Games or anyone officially involved in producing or managing Riot Games properties. Riot Games and all associated properties are trademarks or registered trademarks of Riot Games, Inc."
  >
    {#if version}<span class="version">버전 {version}</span>{/if}
  </SettingRow>
</div>

<style>
  .queues {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(150px, 1fr));
    gap: 8px 16px;
  }
  .queues label {
    display: flex;
    gap: 8px;
    align-items: center;
    cursor: pointer;
  }
  input[type="checkbox"] {
    width: 16px;
    height: 16px;
    margin: 0;
  }
  .version {
    color: var(--text-2);
    font-variant-numeric: tabular-nums;
  }
  select {
    min-width: 120px;
    cursor: pointer;
    background: var(--surface-2);
    border: 1px solid var(--stroke-2);
    border-radius: 4px;
    padding: 5px 8px;
  }
</style>
