<!--
  CrypticNote - 本地优先的加密笔记本
  Copyright (C) 2026 CorvusCinereus

  This file is part of CrypticNote.

  CrypticNote is free software: you can redistribute it and/or modify
  it under the terms of the GNU General Public License as published by
  the Free Software Foundation, version 3 of the License.

  CrypticNote is distributed in the hope that it will be useful,
  but WITHOUT ANY WARRANTY; without even the implied warranty of
  MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
  GNU General Public License for more details.

  You should have received a copy of the GNU General Public License
  along with CrypticNote.  If not, see <https://www.gnu.org/licenses/>.
-->

<script setup>
import { computed } from 'vue';
import { useWindowState } from "./useWindowState";

const props = defineProps({
  page: { type: Number, default: 0 },
});

const SECTIONS = {
  0: { en: 'Unlock', zh: '解锁' },
  1: { en: 'Notes', zh: '笔记' },
  2: { en: 'Recover', zh: '找回' },
  3: { en: 'Create', zh: '新建' },
};

const here = computed(() => SECTIONS[props.page] ?? SECTIONS[0]);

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
    class="ef-cmdbar titlebar"
    :class="{ 'titlebar--blurred': !focused }"
    data-tauri-drag-region="deep"
  >
    <div class="brand titlebar__brand">
      <span class="seal" aria-hidden="true">C</span>
      <span class="titlebar__name">CRYPTICNOTE</span>
    </div>

    <nav class="titlebar__nav" aria-label="当前页面">
      <span class="titlebar__here" aria-current="page">
        <small>{{ here.en }}</small>
        {{ here.zh }}
      </span>
    </nav>

    <div class="titlebar__util">
      <button
        class="titlebar__theme"
        type="button"
        data-theme-toggle
        aria-pressed="false"
        aria-label="切换深浅色"
        title="切换深浅色"
      >
        深浅色
      </button>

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
            <rect x="2.5" y="2.5" width="7" height="7" />
          </svg>
          <svg v-else viewBox="0 0 12 12" aria-hidden="true" focusable="false">
            <path d="M4.5 3.5h3a1 1 0 0 1 1 1v3" />
            <rect x="2.5" y="4.5" width="5" height="5" />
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
    </div>
  </header>
</template>

<style scoped>
/* 深色命令栏：两套主题下都是 #161616，当前分区是一小块黄色 */
.titlebar {
  flex: 0 0 auto;
  flex-wrap: nowrap;
  align-items: stretch;
  gap: 0 1rem;
  height: 44px;
  padding: 0 6px 0 14px;
  background: #161616;
  color: #ededed;
  user-select: none;
  -webkit-user-select: none;
  cursor: default;
}

.titlebar--blurred .titlebar__brand,
.titlebar--blurred .titlebar__nav {
  opacity: 0.6;
}

.titlebar__brand {
  flex: 0 1 auto;
  min-width: 0;
  height: auto;
  padding-block: 0;
  gap: 0.65rem;
  white-space: nowrap;
}

.titlebar__name {
  overflow: hidden;
  text-overflow: ellipsis;
}

.titlebar__nav {
  display: flex;
  align-items: stretch;
  min-width: 0;
  margin-right: auto;
}

.titlebar__here {
  display: flex;
  flex-direction: column;
  justify-content: center;
  min-height: 2.25rem;
  margin-block: auto;
  padding: 0.3rem calc(1.15rem + var(--ef-cut)) 0.3rem 0.8rem;
  color: var(--ef-on-signal);
  background: linear-gradient(
    -45deg,
    transparent calc(var(--ef-cut) + 2px),
    var(--ef-signal) calc(var(--ef-cut) + 2.5px)
  );
  font-family: var(--ef-font-ui);
  font-size: 0.875rem;
  font-weight: 600;
  line-height: 1.3;
  white-space: nowrap;
}

.titlebar__here small {
  font-size: 0.6rem;
  font-stretch: var(--ef-wider);
  font-weight: 500;
  letter-spacing: 0.1em;
  line-height: 1.3;
  text-transform: uppercase;
  opacity: 0.75;
}

.titlebar__util {
  display: flex;
  flex: none;
  align-items: stretch;
  gap: 0.25rem;
}

.titlebar__theme {
  padding: 0 0.75rem;
  font-family: var(--ef-font-ui);
  font-size: 0.75rem;
  font-weight: 600;
  letter-spacing: 0.08em;
  color: #b8b8b8;
  background: transparent;
  border: 0;
  border-radius: 0;
  cursor: pointer;
  transition:
    color 0.15s ease,
    background-color 0.15s ease;
}

@media (hover: hover) and (pointer: fine) {
  .titlebar__theme:hover {
    color: #ffffff;
    background: #232323;
  }
}

.titlebar__theme[aria-pressed='true'] {
  color: var(--ef-signal);
}

.titlebar__theme:focus-visible,
.titlebar__button:focus-visible {
  outline: 2px solid var(--ef-signal);
  outline-offset: -3px;
}

.titlebar__controls {
  display: flex;
  align-items: stretch;
  gap: 0;
  height: auto;
  padding-right: 0;
}

.titlebar__button {
  display: grid;
  place-items: center;
  width: 42px;
  height: 100%;
  min-height: 32px;
  margin: 0;
  padding: 0;
  color: #b8b8b8;
  background: transparent;
  border: 0;
  border-radius: 0;
  cursor: default;
  transition:
    background-color 0.15s ease,
    color 0.15s ease;
}

@media (hover: hover) and (pointer: fine) {
  .titlebar__button:hover {
    color: #ffffff;
    background: #232323;
  }

  .titlebar__button--close:hover {
    color: var(--ef-on-signal);
    background: var(--ef-signal);
  }
}

.titlebar__button:active {
  background: #2e2e2e;
}

.titlebar__button--close:active {
  color: var(--ef-on-signal);
  background: color-mix(in srgb, var(--ef-signal) 86%, #000);
}

.titlebar__button svg {
  width: 12px;
  height: 12px;
  fill: none;
  stroke: currentColor;
  stroke-width: 1.25;
  stroke-linecap: square;
  stroke-linejoin: miter;
  pointer-events: none;
}

@media (max-width: 520px) {
  .titlebar {
    gap: 0 0.5rem;
    padding-left: 10px;
  }

  .titlebar__name {
    display: none;
  }

  .titlebar__here {
    padding-left: 0.6rem;
    padding-right: calc(0.8rem + var(--ef-cut));
  }

  .titlebar__theme {
    padding: 0 0.5rem;
  }
}

/* Android / 触屏设备：隐藏桌面窗口控制按钮，仅保留应用标题栏与深浅切换 */
@media (pointer: coarse) {
  .titlebar {
    height: 46px;
    padding-left: 12px;
  }

  .titlebar__controls {
    display: none;
  }

  .titlebar__theme {
    min-width: 44px;
    min-height: 44px;
  }

  .titlebar__name {
    font-size: 0.95rem;
  }
}
</style>
