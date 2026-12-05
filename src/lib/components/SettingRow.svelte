<script lang="ts">
  import type { Snippet } from "svelte";

  // 설정 한 줄: 왼쪽에 제목과 설명, 오른쪽에 컨트롤 (Windows 설정 앱의 SettingsCard 형태).
  let {
    title,
    desc,
    note,
    children,
    below,
  }: {
    title: string;
    desc?: string;
    /** 설명 아래에 주의 문구 */
    note?: string;
    children?: Snippet;
    /** 줄 아래에 펼쳐 둘 내용 */
    below?: Snippet;
  } = $props();
</script>

<div class="row">
  <div class="head">
    <div class="text">
      <div class="title">{title}</div>
      {#if desc}<div class="desc">{desc}</div>{/if}
      {#if note}<div class="note">{note}</div>{/if}
    </div>
    {#if children}<div class="control">{@render children()}</div>{/if}
  </div>
  {#if below}<div class="below">{@render below()}</div>{/if}
</div>

<style>
  .row {
    background: var(--surface);
    border: 1px solid var(--stroke);
    border-radius: 6px;
    padding: 12px 16px;
  }
  .head {
    display: flex;
    align-items: center;
    gap: 16px;
    min-height: 36px;
  }
  .text {
    flex: 1;
    min-width: 0;
  }
  .desc {
    color: var(--text-2);
    font-size: 12px;
    margin-top: 2px;
  }
  .note {
    color: var(--caution);
    font-size: 12px;
    margin-top: 4px;
  }
  .control {
    flex-shrink: 0;
  }
  .below {
    margin-top: 12px;
    padding-top: 12px;
    border-top: 1px solid var(--stroke);
  }
</style>
