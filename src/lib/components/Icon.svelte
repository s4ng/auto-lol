<script lang="ts" module>
  // 앱에서 쓰는 선 아이콘 (16×16, 1.5px 선). 자체 제작이며 외부 아이콘 세트를 쓰지 않는다.
  // 포지션 아이콘은 롤 공식 아이콘이 아닌 미니맵 모양을 본뜬 자체 디자인이다.
  export type IconName =
    | "accept"
    | "check"
    | "spinner"
    | "pick"
    | "ban"
    | "warn"
    | "close"
    | "up"
    | "down"
    | "chevron"
    | "download"
    | "pos-top"
    | "pos-jungle"
    | "pos-middle"
    | "pos-bottom"
    | "pos-utility"
    | "pos-default";
</script>

<script lang="ts">
  let { name, size = 16 }: { name: IconName; size?: number } = $props();
</script>

<svg
  class="icon"
  width={size}
  height={size}
  viewBox="0 0 16 16"
  aria-hidden="true"
  fill="none"
  stroke="currentColor"
  stroke-width="1.5"
  stroke-linecap="round"
  stroke-linejoin="round"
>
  {#if name === "accept"}
    <circle cx="8" cy="8" r="6.25" />
    <path d="M5.3 8.2l1.8 1.8 3.6-3.8" />
  {:else if name === "check"}
    <path d="M3.5 8.4l3 3 6-6.6" stroke-width="2" />
  {:else if name === "spinner"}
    <!-- 3/4 원호. 회전은 쓰는 쪽에서 준다 -->
    <path d="M8 2.5a5.5 5.5 0 1 1-5.5 5.5" stroke-width="2" />
  {:else if name === "pick"}
    <circle cx="8" cy="5.6" r="2.6" />
    <path d="M3.2 13.6c.7-2.5 2.6-3.8 4.8-3.8s4.1 1.3 4.8 3.8" />
  {:else if name === "ban"}
    <circle cx="8" cy="8" r="6.25" />
    <path d="M3.6 3.6l8.8 8.8" />
  {:else if name === "warn"}
    <path d="M8 2.4l6.1 10.8H1.9z" />
    <path d="M8 6.6v2.8" />
    <path d="M8 11.4v.1" />
  {:else if name === "close"}
    <path d="M4.5 4.5l7 7M11.5 4.5l-7 7" />
  {:else if name === "up"}
    <path d="M4 10l4-4 4 4" />
  {:else if name === "down"}
    <path d="M4 6l4 4 4-4" />
  {:else if name === "chevron"}
    <path d="M6 4l4 4-4 4" />
  {:else if name === "download"}
    <path d="M8 2.5v7.5" />
    <path d="M4.8 6.8L8 10l3.2-3.2" />
    <path d="M2.75 10.75v1.75c0 .55.45 1 1 1h8.5c.55 0 1-.45 1-1v-1.75" />
  {:else if name.startsWith("pos-")}
    <!-- 미니맵 테두리 + 포지션 표시 -->
    <rect x="1.75" y="1.75" width="12.5" height="12.5" rx="2" stroke-width="1" opacity="0.45" />
    <g fill="currentColor" stroke="none">
      {#if name === "pos-top"}
        <path d="M1.75 3.75a2 2 0 0 1 2-2h7.5v2.5h-7v7h-2.5z" />
      {:else if name === "pos-bottom"}
        <path d="M14.25 12.25a2 2 0 0 1-2 2h-7.5v-2.5h7v-7h2.5z" />
      {:else if name === "pos-middle"}
        <path d="M3.4 10.8l7.4-7.4 1.8 1.8-7.4 7.4z" />
      {:else if name === "pos-jungle"}
        <path d="M8 3.2c2.6 1.9 3.4 4.8 0 9.6-3.4-4.8-2.6-7.7 0-9.6z" />
      {:else if name === "pos-utility"}
        <path d="M7 4h2v3h3v2H9v3H7V9H4V7h3z" />
      {:else}
        <path d="M4 4h3.25v3.25H4zM8.75 4H12v3.25H8.75zM4 8.75h3.25V12H4zM8.75 8.75H12V12H8.75z" />
      {/if}
    </g>
  {/if}
</svg>

<style>
  .icon {
    flex-shrink: 0;
    display: block;
  }
</style>
