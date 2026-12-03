<script lang="ts">
  import { championIconUrl } from "$lib/ipc";

  let { id, name = "", size = 40 }: { id: number; name?: string; size?: number } = $props();
  let failed = $state(false);
</script>

{#if failed}
  <span class="fallback" style:width="{size}px" style:height="{size}px" title={name}>
    {name.slice(0, 1) || "?"}
  </span>
{:else}
  <img
    src={championIconUrl(id)}
    alt={name}
    title={name}
    width={size}
    height={size}
    loading="lazy"
    onerror={() => (failed = true)}
  />
{/if}

<style>
  img,
  .fallback {
    border-radius: 6px;
    flex-shrink: 0;
    border: 1px solid var(--line);
  }
  .fallback {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    background: var(--line);
    color: var(--muted);
    font-size: 14px;
  }
</style>
