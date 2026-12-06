<script lang="ts">
  import { onMount } from "svelte";
  import type { Champion, Config } from "$lib/ipc";
  import { matches } from "$lib/hangul";
  import { POSITIONS, type Pos } from "$lib/lol";
  import ChampIcon from "./ChampIcon.svelte";
  import Icon from "./Icon.svelte";

  type Mode = "picks" | "bans";

  let {
    config,
    champions,
    onsave,
  }: {
    config: Config;
    champions: Champion[];
    onsave: (next: Config) => void;
  } = $props();

  const enabled = $derived({
    picks: config.champSelect.pickEnabled,
    bans: config.champSelect.banEnabled,
  });

  let chosen = $state<Mode>("picks");
  // 꺼진 쪽은 고를 수 없다. 고른 쪽이 꺼지면 켜진 쪽을 보여 준다.
  const mode = $derived<Mode>(enabled[chosen] ? chosen : chosen === "picks" ? "bans" : "picks");
  const other = $derived<Mode>(mode === "picks" ? "bans" : "picks");
  let pos = $state<Pos>("top");
  let query = $state("");
  let dragFrom = $state<number | null>(null);
  let dragOver = $state<number | null>(null);
  let searchEl = $state<HTMLInputElement>();
  /** 방금 뺀 챔피언 (되돌리기용) */
  let removed = $state<{ id: number; index: number; mode: Mode; pos: Pos } | null>(null);
  let undoTimer: ReturnType<typeof setTimeout> | undefined;

  const byId = $derived(new Map(champions.map((c) => [c.id, c])));
  const list = $derived(config.champSelect[mode][pos]);
  const otherList = $derived(new Set(config.champSelect[other][pos]));
  const results = $derived(
    champions.filter((c) => !list.includes(c.id) && matches(query, c.name, c.alias)),
  );
  const modeLabel = $derived(mode === "picks" ? "픽" : "밴");
  const otherLabel = $derived(mode === "picks" ? "밴" : "픽");
  const posLabel = $derived(POSITIONS.find((p) => p.key === pos)?.label ?? "");

  onMount(() => {
    searchEl?.focus();
    return () => clearTimeout(undoTimer);
  });

  function write(m: Mode, p: Pos, next: number[]) {
    const cfg: Config = $state.snapshot(config) as Config;
    cfg.champSelect[m][p] = next;
    onsave(cfg);
  }
  const update = (next: number[]) => write(mode, pos, next);

  function add(id: number) {
    update([...list, id]);
    query = "";
    searchEl?.focus();
  }
  function remove(i: number) {
    removed = { id: list[i], index: i, mode, pos };
    update(list.filter((_, j) => j !== i));
    clearTimeout(undoTimer);
    undoTimer = setTimeout(() => (removed = null), 5000);
  }
  function undo() {
    if (!removed) return;
    const { id, index, mode: m, pos: p } = removed;
    const cur = config.champSelect[m][p].filter((x) => x !== id);
    cur.splice(Math.min(index, cur.length), 0, id);
    write(m, p, cur);
    removed = null;
    clearTimeout(undoTimer);
  }
  function move(from: number, to: number) {
    if (to < 0 || to >= list.length || from === to) return;
    const next = [...list];
    const [item] = next.splice(from, 1);
    next.splice(to, 0, item);
    update(next);
  }

  /** 목록 줄 키보드: Alt+↑/↓ 순서 바꾸기, Delete 빼기 */
  function rowKey(e: KeyboardEvent, i: number) {
    const li = e.currentTarget as HTMLElement;
    if (e.altKey && (e.key === "ArrowUp" || e.key === "ArrowDown")) {
      e.preventDefault();
      const to = e.key === "ArrowUp" ? i - 1 : i + 1;
      move(i, to);
      // 순서가 바뀐 뒤에도 같은 챔피언에 포커스를 둔다
      requestAnimationFrame(() =>
        (li.parentElement?.children[Math.max(0, Math.min(to, list.length - 1))] as HTMLElement)?.focus(),
      );
    } else if (e.key === "Delete" || e.key === "Backspace") {
      e.preventDefault();
      remove(i);
    }
  }

  function searchKey(e: KeyboardEvent) {
    if (e.key === "Enter" && query && results.length > 0) {
      e.preventDefault();
      add(results[0].id);
    }
  }

  const count = (p: Pos) => config.champSelect[mode][p].length;
  const name = (id: number) => byId.get(id)?.name ?? `#${id}`;
</script>

<div class="wrap" class:ban={mode === "bans"}>
  <div class="bar">
    <div class="seg" role="group" aria-label="목록 종류">
      <button
        class:on={mode === "picks"}
        aria-pressed={mode === "picks"}
        disabled={!enabled.picks}
        title={enabled.picks ? undefined : "대시보드에서 자동 픽을 켜면 고를 수 있습니다"}
        onclick={() => (chosen = "picks")}
      >
        <Icon name="pick" />픽
      </button>
      <button
        class="ban-btn"
        class:on={mode === "bans"}
        aria-pressed={mode === "bans"}
        disabled={!enabled.bans}
        title={enabled.bans ? undefined : "대시보드에서 자동 밴을 켜면 고를 수 있습니다"}
        onclick={() => (chosen = "bans")}
      >
        <Icon name="ban" />밴
      </button>
    </div>
    <div class="seg" role="group" aria-label="포지션">
      {#each POSITIONS as p (p.key)}
        <button
          class:on={pos === p.key}
          aria-pressed={pos === p.key}
          aria-label="{p.label}, {count(p.key)}개"
          onclick={() => (pos = p.key)}
        >
          <Icon name="pos-{p.key}" />
          {p.label}
          {#if count(p.key)}<small>{count(p.key)}</small>{/if}
        </button>
      {/each}
    </div>
  </div>

  <section>
    <div class="section-head">
      <h2>{posLabel} <span class="mode">{modeLabel}</span> 순서</h2>
      <span class="hint">
        {pos === "default"
          ? "포지션 목록을 다 쓸 수 없거나 포지션이 없을 때(블라인드) 씁니다."
          : "위에서부터 선택됩니다. 다 쓸 수 없으면 공통 목록으로 넘어갑니다."}
      </span>
    </div>

    {#if removed}
      <div class="undo" role="status">
        <span>{name(removed.id)}을(를) 뺐습니다.</span>
        <button class="link" onclick={undo}>되돌리기</button>
      </div>
    {/if}

    {#if list.length === 0}
      <p class="empty">
        아래에서 챔피언을 눌러 추가하세요. 검색창에서 Enter를 누르면 첫 결과가 들어갑니다.
      </p>
    {:else}
      <ol
        class="chosen"
        role="listbox"
        aria-label="{posLabel} {modeLabel} 순서. Alt+위아래 화살표로 순서를 바꾸고 Delete로 뺍니다."
      >
        {#each list as id, i (id)}
          <li
            role="option"
            aria-selected="false"
            tabindex="0"
            draggable="true"
            class:dragging={dragFrom === i}
            class:over={dragOver === i && dragFrom !== i}
            onkeydown={(e) => rowKey(e, i)}
            ondragstart={() => (dragFrom = i)}
            ondragend={() => {
              dragFrom = null;
              dragOver = null;
            }}
            ondragover={(e) => {
              e.preventDefault();
              dragOver = i;
            }}
            ondrop={(e) => {
              e.preventDefault();
              if (dragFrom !== null) move(dragFrom, i);
              dragFrom = null;
              dragOver = null;
            }}
          >
            <span class="rank">{i + 1}</span>
            <ChampIcon {id} name={name(id)} size={28} />
            <span class="name">{name(id)}</span>
            <span class="actions">
              <button aria-label="위로" title="위로 (Alt+↑)" disabled={i === 0} onclick={() => move(i, i - 1)}>
                <Icon name="up" size={14} />
              </button>
              <button
                aria-label="아래로"
                title="아래로 (Alt+↓)"
                disabled={i === list.length - 1}
                onclick={() => move(i, i + 1)}
              >
                <Icon name="down" size={14} />
              </button>
              <button aria-label="빼기" title="빼기 (Delete)" class="del" onclick={() => remove(i)}>
                <Icon name="close" size={14} />
              </button>
            </span>
          </li>
        {/each}
      </ol>
    {/if}
  </section>

  <section class="pool">
    <input
      bind:this={searchEl}
      class="search"
      type="search"
      aria-label="챔피언 검색"
      placeholder="챔피언 검색 (럼블, ㄹㅂ, rumble) · Enter로 추가"
      bind:value={query}
      onkeydown={searchKey}
    />
    {#if champions.length === 0}
      <p class="empty">
        챔피언 목록이 아직 없습니다. 롤 클라이언트에 한 번 연결되면 자동으로 받아옵니다.
      </p>
    {:else}
      <div class="grid">
        {#each results as c, i (c.id)}
          {@const dup = otherList.has(c.id)}
          <button
            class="champ"
            class:first={query && i === 0}
            class:dup
            onclick={() => add(c.id)}
            title={dup ? `${c.name}: 이 포지션 ${otherLabel} 목록에도 있습니다` : `${c.name} 추가`}
          >
            <span class="face">
              <ChampIcon id={c.id} name={c.name} size={40} />
              {#if dup}<span class="badge" class:ban={other === "bans"}>{otherLabel}</span>{/if}
            </span>
            <span class="cname">{c.name}</span>
          </button>
        {:else}
          <p class="empty full">'{query}'에 맞는 챔피언이 없습니다.</p>
        {/each}
      </div>
    {/if}
  </section>
</div>

<style>
  .wrap {
    display: flex;
    flex-direction: column;
    gap: 16px;
    min-height: 0;
    flex: 1;
    /* 이 화면의 강조색: 픽은 금색, 밴은 빨강 */
    --mode: var(--accent);
    --mode-soft: var(--accent-soft);
  }
  .wrap.ban {
    --mode: var(--ban);
    --mode-soft: var(--ban-soft);
  }
  .bar {
    display: flex;
    gap: 12px;
    flex-wrap: wrap;
  }
  /* 세그먼트: 고른 칸만 밝은 면으로 (탭의 짧은 막대와 역할이 달라 면으로 구분) */
  .seg {
    display: flex;
    gap: 2px;
    padding: 2px;
    background: var(--surface);
    border: 1px solid var(--stroke);
    border-radius: 6px;
  }
  .seg button {
    display: flex;
    align-items: center;
    gap: 6px;
    background: none;
    border: 0;
    border-radius: 4px;
    color: var(--text-2);
    padding: 4px 12px;
    cursor: pointer;
  }
  .seg button:hover:not(:disabled):not(.on) {
    background: var(--hover);
    color: var(--text);
  }
  .seg button.on {
    background: var(--surface-2);
    color: var(--text);
    font-weight: 600;
  }
  .seg button.on :global(.icon) {
    color: var(--mode);
  }
  .seg button:disabled {
    color: var(--text-3);
    opacity: 0.5;
    cursor: not-allowed;
  }
  .seg small {
    color: var(--text-3);
    font-weight: 400;
  }
  .section-head {
    display: flex;
    align-items: baseline;
    gap: 12px;
    margin-bottom: 8px;
  }
  .section-head h2 {
    margin: 0;
  }
  .mode {
    color: var(--mode);
  }
  .hint {
    color: var(--text-3);
    font-size: 12px;
  }
  .empty {
    color: var(--text-3);
    margin: 0;
    padding: 12px 16px;
    border: 1px dashed var(--stroke-2);
    border-radius: 6px;
  }
  .undo {
    display: flex;
    align-items: center;
    gap: 12px;
    margin-bottom: 8px;
    padding: 6px 12px;
    background: var(--surface-2);
    border-radius: 4px;
    color: var(--text-2);
    font-size: 12px;
  }
  .link {
    background: none;
    border: 0;
    padding: 0;
    color: var(--accent);
    font-size: 12px;
    font-weight: 600;
    cursor: pointer;
  }
  .chosen {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .chosen li {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 6px 8px 6px 12px;
    background: var(--surface);
    border: 1px solid var(--stroke);
    border-radius: 6px;
    cursor: grab;
  }
  .wrap.ban .chosen li {
    background: var(--ban-soft);
    border-color: var(--ban-line);
  }
  .wrap.ban .chosen li :global(img) {
    filter: grayscale(0.7);
  }
  .chosen li.dragging {
    opacity: 0.4;
  }
  .chosen li.over {
    outline: 1px dashed var(--mode);
    outline-offset: 1px;
  }
  .rank {
    width: 16px;
    color: var(--text-3);
    text-align: right;
    font-variant-numeric: tabular-nums;
  }
  .name {
    flex: 1;
  }
  .actions {
    display: flex;
    gap: 2px;
  }
  .actions button {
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
  .actions button:hover:not(:disabled) {
    background: var(--hover);
    color: var(--text);
  }
  .actions button:disabled {
    opacity: 0.4;
    cursor: default;
  }
  .actions .del:hover {
    color: var(--critical);
  }
  .pool {
    flex: 1;
    min-height: 180px;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .search {
    background: var(--surface);
    border: 1px solid var(--stroke-2);
    border-bottom-color: var(--text-3);
    border-radius: 4px;
    padding: 6px 10px;
  }
  .search:focus {
    outline: none;
    border-bottom: 2px solid var(--accent);
    padding-bottom: 5px;
  }
  /* Windows 입력창처럼 아래쪽 금색 선이 포커스 표시 (금색 대비 8:1) */
  .search:focus-visible {
    outline: none;
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(68px, 1fr));
    gap: 2px;
    overflow-y: auto;
    min-height: 0;
  }
  .champ {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 4px;
    background: none;
    border: 1px solid transparent;
    border-radius: 6px;
    padding: 8px 2px 6px;
    color: var(--text-2);
    cursor: pointer;
    font-size: 12px;
  }
  .champ:hover {
    background: var(--hover);
    color: var(--text);
  }
  /* Enter를 누르면 들어갈 챔피언 */
  .champ.first {
    border-color: var(--mode);
    background: var(--mode-soft);
    color: var(--text);
  }
  .champ.dup .face :global(img) {
    opacity: 0.45;
  }
  .face {
    position: relative;
  }
  .badge {
    position: absolute;
    right: -4px;
    top: -4px;
    padding: 0 4px;
    border-radius: 3px;
    background: var(--accent);
    color: var(--on-accent);
    font-size: 10px;
    line-height: 14px;
    font-weight: 600;
  }
  .badge.ban {
    background: var(--ban);
  }
  .cname {
    max-width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .full {
    grid-column: 1 / -1;
  }
</style>
