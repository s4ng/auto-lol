<script lang="ts">
  // Windows 11 토글 스위치 모양. 상태 글자(켬/끔)를 왼쪽에 둔다.
  let {
    checked,
    label,
    disabled = false,
    onchange,
  }: {
    checked: boolean;
    label: string;
    disabled?: boolean;
    onchange: (on: boolean) => void;
  } = $props();
</script>

<button
  type="button"
  role="switch"
  aria-checked={checked}
  aria-label={label}
  {disabled}
  onclick={() => onchange(!checked)}
>
  <span class="state">{checked ? "켬" : "끔"}</span>
  <span class="track" class:on={checked}><span class="knob"></span></span>
</button>

<style>
  button {
    display: inline-flex;
    align-items: center;
    gap: 12px;
    background: none;
    border: 0;
    padding: 0;
    color: var(--text);
    font: inherit;
    cursor: pointer;
  }
  button:disabled {
    cursor: default;
    opacity: 0.4;
  }
  .state {
    min-width: 1.5em;
    text-align: right;
  }
  .track {
    position: relative;
    width: 40px;
    height: 20px;
    box-sizing: border-box;
    border-radius: 10px;
    border: 1px solid var(--text-2);
    transition: background 0.1s;
  }
  .knob {
    position: absolute;
    top: 50%;
    left: 4px;
    width: 12px;
    height: 12px;
    border-radius: 50%;
    background: var(--text-2);
    transform: translateY(-50%);
    transition: left 0.12s ease-out;
  }
  .track.on {
    background: var(--accent);
    border-color: var(--accent);
  }
  .track.on .knob {
    left: 22px;
    background: var(--on-accent);
  }
  button:not(:disabled):hover .track:not(.on) {
    background: var(--hover);
  }
  button:focus-visible {
    outline: none;
  }
  button:focus-visible .track {
    outline: 2px solid var(--text);
    outline-offset: 2px;
  }
</style>
