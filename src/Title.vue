<script setup>
import { useWindowState } from "./useWindowState";

const { appWindow, maximized, focused, syncMaximized } = useWindowState();

async function minimize() {
  await appWindow?.minimize();
}

async function toggleMaximize() {
  if (!appWindow) return;

  await appWindow.toggleMaximize();
  await syncMaximized();
}

async function close() {
  await appWindow?.close();
}
</script>

<template>
  <header
    class="titlebar"
    :class="{ 'titlebar--blurred': !focused }"
    data-tauri-drag-region="deep"
  >
    <div class="titlebar__brand">
      <svg
        class="titlebar__mark"
        viewBox="0 0 16 16"
        fill="none"
        stroke="currentColor"
        stroke-width="1.2"
        stroke-linecap="round"
        stroke-linejoin="round"
        aria-hidden="true"
        focusable="false"
      >
        <rect x="3" y="7" width="10" height="7" rx="2" />
        <path d="M5.5 7V5a2.5 2.5 0 0 1 5 0v2" />
        <circle cx="8" cy="10.5" r="1" fill="currentColor" stroke="none" />
      </svg>
      <span class="titlebar__title">CrypticNote</span>
    </div>

    <div class="titlebar__controls">
      <button
        class="titlebar__button"
        type="button"
        aria-label="Minimize"
        title="Minimize"
        @click="minimize"
      >
        <svg viewBox="0 0 12 12" aria-hidden="true" focusable="false">
          <path d="M2.5 6.5h7" />
        </svg>
      </button>

      <button
        class="titlebar__button"
        type="button"
        :aria-label="maximized ? 'Restore' : 'Maximize'"
        :title="maximized ? 'Restore' : 'Maximize'"
        @click="toggleMaximize"
      >
        <svg
          v-if="!maximized"
          viewBox="0 0 12 12"
          aria-hidden="true"
          focusable="false"
        >
          <rect x="2.5" y="2.5" width="7" height="7" rx="1" />
        </svg>
        <svg v-else viewBox="0 0 12 12" aria-hidden="true" focusable="false">
          <path d="M4.5 3.5h3a1 1 0 0 1 1 1v3" />
          <rect x="2.5" y="4.5" width="5" height="5" rx="1" />
        </svg>
      </button>

      <button
        class="titlebar__button titlebar__button--close"
        type="button"
        aria-label="Close"
        title="Close"
        @click="close"
      >
        <svg viewBox="0 0 12 12" aria-hidden="true" focusable="false">
          <path d="m3 3 6 6M9 3 3 9" />
        </svg>
      </button>
    </div>
  </header>
</template>

<style scoped>
.titlebar {
  --tb-fg: #57534a;
  --tb-border: rgba(74, 64, 46, 0.22);
  --tb-hover: rgba(42, 41, 36, 0.07);
  --tb-active: rgba(42, 41, 36, 0.12);
  --tb-accent: #a8342a;

  position: relative;
  z-index: 10;
  display: flex;
  flex: 0 0 auto;
  align-items: center;
  justify-content: space-between;
  height: 38px;
  padding-left: 14px;
  color: var(--tb-fg);
  background: linear-gradient(
    to bottom,
    rgba(255, 253, 246, 0.72),
    rgba(239, 230, 210, 0.55)
  );
  border-bottom: 1px solid var(--tb-border);
  user-select: none;
  -webkit-user-select: none;
  cursor: default;
}

.titlebar--blurred {
  --tb-fg: #a49c8c;
}

.titlebar__brand {
  display: flex;
  align-items: center;
  gap: 8px;
  min-width: 0;
  height: 100%;
}

.titlebar__mark {
  width: 16px;
  height: 16px;
  flex: 0 0 auto;
  color: var(--tb-accent);
}

.titlebar__title {
  overflow: hidden;
  font-size: 13px;
  font-weight: 600;
  letter-spacing: 0.16em;
  white-space: nowrap;
  text-overflow: ellipsis;
}

.titlebar__controls {
  display: flex;
  align-items: center;
  gap: 2px;
  height: 100%;
  padding-right: 6px;
}

.titlebar__button {
  display: grid;
  place-items: center;
  width: 42px;
  height: 28px;
  margin: 0;
  padding: 0;
  color: inherit;
  background: transparent;
  border: 0;
  border-radius: 8px;
  box-shadow: none;
  cursor: default;
  transition:
    background-color 120ms ease,
    color 120ms ease;
}

.titlebar__button:hover {
  background: var(--tb-hover);
}

.titlebar__button:active {
  background: var(--tb-active);
}

.titlebar__button:focus-visible {
  outline: 1px solid var(--tb-accent);
  outline-offset: -2px;
}

.titlebar__button svg {
  width: 12px;
  height: 12px;
  fill: none;
  stroke: currentColor;
  stroke-width: 1.1;
  stroke-linecap: round;
  stroke-linejoin: round;
  pointer-events: none;
}

.titlebar__button--close:hover {
  color: #fbf6ea;
  background: #a8342a;
}

.titlebar__button--close:active {
  color: #fbf6ea;
  background: #8c2a22;
}
</style>
