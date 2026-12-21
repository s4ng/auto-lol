<script lang="ts">
  import { onMount } from "svelte";
  import { checkUpdate, installUpdate, onUpdateProgress, type UpdateInfo } from "$lib/ipc";
  import Icon from "./Icon.svelte";

  // 창이 열릴 때(화면이 새로 그려질 때) GitHub 최신 릴리스를 확인하고, 새 버전이 있으면 알린다.
  // 경량 모드를 끄면 화면이 계속 남아 있으므로, 창으로 돌아왔을 때도 이 간격이 지났으면 다시 확인한다.
  const RECHECK_MS = 60 * 60 * 1000;

  type Phase = "available" | "downloading" | "installing" | "failed";

  let info = $state<UpdateInfo | null>(null);
  let phase = $state<Phase>("available");
  let percent = $state<number | null>(null);
  let dismissed = $state(false);
  let checkedAt = 0;

  async function check() {
    checkedAt = Date.now();
    try {
      const next = await checkUpdate();
      // 닫아 둔 뒤 더 새 버전이 나오면 다시 보여 준다.
      if (next && next.version !== info?.version) dismissed = false;
      info = next;
    } catch {
      // 오프라인이거나 릴리스에 latest.json이 없으면 조용히 넘어간다 (원인은 파일 로그에 남는다).
    }
  }

  async function install() {
    phase = "downloading";
    percent = null;
    try {
      // Windows에서는 설치 프로그램이 뜨면서 앱이 꺼지므로 보통 돌아오지 않는다.
      await installUpdate();
    } catch {
      phase = "failed";
    }
  }

  onMount(() => {
    const unlisten = onUpdateProgress((p) => {
      if (!p.total) return;
      percent = Math.min(100, Math.floor((p.downloaded * 100) / p.total));
      if (p.downloaded >= p.total) phase = "installing";
    });
    check();
    const onFocus = () => {
      if (phase === "available" && Date.now() - checkedAt > RECHECK_MS) check();
    };
    window.addEventListener("focus", onFocus);
    return () => {
      unlisten.then((f) => f());
      window.removeEventListener("focus", onFocus);
    };
  });
</script>

{#if info && !dismissed}
  <div class="bar" role="status">
    <span class="lead"><Icon name="download" /></span>
    <div class="msg">
      {#if phase === "available"}
        <strong>새 버전이 나왔습니다</strong>
        <span>
          지금 버전 {info.currentVersion}, 새 버전 {info.version}. 업데이트하면 앱이 잠시 꺼졌다가 다시
          켜집니다.
        </span>
      {:else if phase === "downloading"}
        <strong>업데이트를 내려받는 중{percent === null ? "…" : ` ${percent}%`}</strong>
        <div class="track"><div class="fill" style:width="{percent ?? 0}%"></div></div>
      {:else if phase === "installing"}
        <strong>설치 프로그램을 실행합니다</strong>
        <span>관리자 권한을 물으면 "예"를 눌러 주세요. 설치가 끝나면 앱이 다시 켜집니다.</span>
      {:else}
        <strong>업데이트하지 못했습니다</strong>
        <span>인터넷 연결을 확인하고 다시 시도해 주세요. 관리자 권한을 물으면 "예"를 눌러야 합니다.</span>
      {/if}
    </div>
    {#if phase === "available" || phase === "failed"}
      <button class="primary" onclick={install}>
        {phase === "failed" ? "다시 시도" : "업데이트"}
      </button>
      <button class="dismiss" aria-label="닫기" onclick={() => (dismissed = true)}>
        <Icon name="close" />
      </button>
    {/if}
  </div>
{/if}

<style>
  .bar {
    display: flex;
    align-items: center;
    gap: 12px;
    margin: 12px 24px 0;
    padding: 8px 8px 8px 14px;
    background: var(--accent-soft);
    border: 1px solid var(--stroke-2);
    border-radius: 4px;
  }
  .lead {
    color: var(--accent);
  }
  .msg {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .msg strong {
    font-weight: 600;
  }
  .msg span {
    color: var(--text-2);
    font-size: 12px;
  }
  .track {
    height: 3px;
    margin: 4px 0 2px;
    border-radius: 2px;
    background: var(--stroke-2);
    overflow: hidden;
  }
  .fill {
    height: 100%;
    background: var(--accent);
    transition: width 0.2s linear;
  }
  @media (prefers-reduced-motion: reduce) {
    .fill {
      transition: none;
    }
  }
  .primary {
    flex-shrink: 0;
    padding: 5px 14px;
    background: var(--accent);
    color: var(--on-accent);
    border: 0;
    border-radius: 4px;
    font-weight: 600;
    cursor: pointer;
  }
  .primary:hover {
    opacity: 0.9;
  }
  .dismiss {
    display: grid;
    place-items: center;
    flex-shrink: 0;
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
</style>
