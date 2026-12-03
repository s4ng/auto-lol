<script lang="ts">
  import type { Champion, Config, PerPosition } from "$lib/ipc";
  import { matches } from "$lib/hangul";
  import ChampIcon from "./ChampIcon.svelte";

  let {
    config,
    champions,
    onsave,
  }: {
    config: Config;
    champions: Champion[];
    onsave: (next: Config) => void;
  } = $props();

  type Mode = "picks" | "bans";
  type Pos = keyof PerPosition;

  const POSITIONS: { key: Pos; label: string }[] = [
    { key: "top", label: "탑" },
    { key: "jungle", label: "정글" },
    { key: "middle", label: "미드" },
    { key: "bottom", label: "원딜" },
    { key: "utility", label: "서폿" },
    { key: "default", label: "공통" },
  ];

  let mode = $state<Mode>("picks");
  let pos = $state<Pos>("top");
  let query = $state("");
  let dragFrom = $state<number | null>(null);

  const byId = $derived(new Map(champions.map((c) => [c.id, c])));
  const list = $derived(config.champSelect[mode][pos]);
  const results = $derived(
    champions.filter((c) => !list.includes(c.id) && matches(query, c.name, c.alias)),
  );

  function update(next: number[]) {
    const cfg: Config = $state.snapshot(config) as Config;
    cfg.champSelect[mode][pos] = next;
    onsave(cfg);
  }

  const add = (id: number) => update([...list, id]);
  const remove = (i: number) => update(list.filter((_, j) => j !== i));
  function move(from: number, to: number) {
    if (to < 0 || to >= list.length || from === to) return;
    const next = [...list];
    const [item] = next.splice(from, 1);
    next.splice(to, 0, item);
    update(next);
  }

  const count = (m: Mode, p: Pos) => config.champSelect[m][p].length;
  const name = (id: number) => byId.get(id)?.name ?? `#${id}`;
</script>

<div class="wrap">
  <div class="bar">
    <div class="seg">
      <button class:on={mode === "picks"} onclick={() => (mode = "picks")}>픽</button>
      <button class:on={mode === "bans"} onclick={() => (mode = "bans")}>밴</button>
    </div>
    <div class="seg">
      {#each POSITIONS as p (p.key)}
        <button class:on={pos === p.key} onclick={() => (pos = p.key)}>
          {p.label}
          {#if count(mode, p.key)}<small>{count(mode, p.key)}</small>{/if}
        </button>
      {/each}
    </div>
  </div>

  <section class="card">
    <div class="label">
      {POSITIONS.find((p) => p.key === pos)?.label}
      {mode === "picks" ? "픽" : "밴"} 우선순위 — 드래그하거나 화살표로 순서 변경
    </div>
    {#if list.length === 0}
      <p class="muted">비어 있습니다. 아래에서 챔피언을 눌러 추가하세요.</p>
    {:else}
      <ol class="chosen">
        {#each list as id, i (id)}
          <li
            draggable="true"
            class:dragging={dragFrom === i}
            ondragstart={() => (dragFrom = i)}
            ondragend={() => (dragFrom = null)}
            ondragover={(e) => e.preventDefault()}
            ondrop={(e) => {
              e.preventDefault();
              if (dragFrom !== null) move(dragFrom, i);
              dragFrom = null;
            }}
          >
            <span class="rank">{i + 1}</span>
            <ChampIcon {id} name={name(id)} size={32} />
            <span class="name">{name(id)}</span>
            <span class="actions">
              <button title="위로" disabled={i === 0} onclick={() => move(i, i - 1)}>▲</button>
              <button title="아래로" disabled={i === list.length - 1} onclick={() => move(i, i + 1)}
                >▼</button
              >
              <button title="삭제" class="del" onclick={() => remove(i)}>✕</button>
            </span>
          </li>
        {/each}
      </ol>
    {/if}
    <p class="muted small">
      {pos === "default"
        ? "포지션 목록이 비었거나 모두 사용할 수 없을 때 이 목록을 씁니다. 블라인드 픽처럼 포지션이 없을 때도 씁니다."
        : "이 목록을 먼저 쓰고, 모두 사용할 수 없으면 공통 목록을 씁니다."}
    </p>
  </section>

  <section class="card pool">
    <input
      class="search"
      type="search"
      placeholder="챔피언 검색 (예: 럼블, ㄹㅂ, rumble)"
      bind:value={query}
    />
    {#if champions.length === 0}
      <p class="muted">
        챔피언 목록이 아직 없습니다. 롤 클라이언트에 한 번 연결되면 자동으로 받아옵니다.
      </p>
    {:else}
      <div class="grid">
        {#each results as c (c.id)}
          <button class="champ" onclick={() => add(c.id)} title="{c.name} 추가">
            <ChampIcon id={c.id} name={c.name} size={44} />
            <span>{c.name}</span>
          </button>
        {:else}
          <p class="muted full">검색 결과가 없습니다.</p>
        {/each}
      </div>
    {/if}
  </section>
</div>

<style>
  .wrap {
    display: flex;
    flex-direction: column;
    gap: 12px;
    min-height: 0;
    flex: 1;
  }
  .bar {
    display: flex;
    gap: 12px;
    flex-wrap: wrap;
  }
  .seg {
    display: flex;
    border: 1px solid var(--line);
    border-radius: 8px;
    overflow: hidden;
  }
  .seg button {
    background: transparent;
    border: 0;
    color: var(--muted);
    padding: 6px 12px;
    cursor: pointer;
    font: inherit;
  }
  .seg button + button {
    border-left: 1px solid var(--line);
  }
  .seg button.on {
    background: var(--accent-bg);
    color: var(--text);
  }
  .seg small {
    color: var(--accent);
    margin-left: 2px;
  }
  .chosen {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .chosen li {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 4px 8px;
    border-radius: 6px;
    background: var(--bg);
    cursor: grab;
  }
  .chosen li.dragging {
    opacity: 0.4;
  }
  .rank {
    width: 18px;
    color: var(--muted);
    text-align: right;
  }
  .name {
    flex: 1;
  }
  .actions button {
    background: transparent;
    border: 1px solid var(--line);
    color: var(--muted);
    border-radius: 4px;
    width: 26px;
    height: 24px;
    cursor: pointer;
  }
  .actions button:disabled {
    opacity: 0.3;
    cursor: default;
  }
  .actions .del:hover {
    color: var(--warn);
    border-color: var(--warn);
  }
  .pool {
    flex: 1;
    min-height: 160px;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .search {
    background: var(--bg);
    border: 1px solid var(--line);
    color: var(--text);
    border-radius: 6px;
    padding: 8px 10px;
    font: inherit;
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(72px, 1fr));
    gap: 6px;
    overflow-y: auto;
    min-height: 0;
  }
  .champ {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 4px;
    background: transparent;
    border: 1px solid transparent;
    border-radius: 6px;
    padding: 6px 2px;
    color: var(--text);
    cursor: pointer;
    font: inherit;
    font-size: 11px;
  }
  .champ:hover {
    border-color: var(--accent);
    background: var(--accent-bg);
  }
  .champ span {
    max-width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .muted {
    color: var(--muted);
    margin: 4px 0;
  }
  .small {
    font-size: 12px;
    margin-top: 8px;
  }
  .full {
    grid-column: 1 / -1;
  }
</style>
