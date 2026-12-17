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
import { onMounted, ref } from "vue";
import { invoke } from "@tauri-apps/api/core";
import Title from "./Title.vue";
import Login from "./Login.vue";
import Forget from "./Forget.vue";
import Note from "./Note.vue";
import New from "./New.vue";
import { useWindowState } from "./useWindowState";
import { wireTheme } from "./assets/fx.js";

// 0 -- Login
// 1 -- Note
// 2 -- Forget
// 3 -- New
const page = ref(3)
// 从找回密码流程带过来的已验证答案；普通创建流程为 null
const reset_answers = ref(null)

const { maximized } = useWindowState()

function open_forget() {
  reset_answers.value = null
  page.value = 2
}

function on_new_passwd(answers) {
  if (!Array.isArray(answers) || answers.length === 0) return
  reset_answers.value = answers
  page.value = 3
}

function on_finished() {
  reset_answers.value = null
  page.value = 1
}

onMounted(async () => {
  wireTheme()

  try {
    if (await invoke("vault_exists")) {
      page.value = 0
    }
  } catch {
    // 非 Tauri 环境或读取失败时停留在创建页
  }
})
</script>

<template>
  <div class="app-shell" :class="{ 'app-shell--maximized': maximized }">
    <div class="ef-tri ef-in-sweep" aria-hidden="true"><i></i><i></i><i></i></div>
    <Title :page="page" />
    <main class="container">
      <Login v-if="page === 0" @unlock="() => page = 1" @forget="open_forget"></Login>
      <Forget v-if="page === 2" @back="() => page = 0" @new_passwd="on_new_passwd"></Forget>
      <Note v-if="page === 1"></Note>
      <New v-if="page === 3" :reset-answers="reset_answers" @finished="on_finished"></New>
    </main>
  </div>
</template>

<style>
/* 全局外壳与滚动条：颜色、字体、部件全部来自 src/assets/endfield.css */
html,
body,
#app {
  height: 100%;
}

.app-shell {
  position: relative;
  display: flex;
  flex-direction: column;
  width: 100%;
  height: 100%;
  min-height: 0;
  overflow: hidden;
  isolation: isolate;
  /* 兼容 Android 边到边显示：为状态栏、刘海与导航栏预留安全区 */
  padding: env(safe-area-inset-top, 0px) env(safe-area-inset-right, 0px)
    env(safe-area-inset-bottom, 0px) env(safe-area-inset-left, 0px);
  background: transparent;
}

.app-shell > .ef-tri {
  flex: 0 0 auto;
}

.container {
  position: relative;
  z-index: 1;
  display: flex;
  flex: 1;
  flex-direction: column;
  align-items: stretch;
  min-height: 0;
  padding: clamp(1rem, 3.6vw, 2.25rem) clamp(1rem, 4vw, 2.5rem);
  overflow: auto;
  overscroll-behavior: contain;
  -webkit-overflow-scrolling: touch;
  scrollbar-width: thin;
  scrollbar-color: var(--ef-rule) transparent;
}

.container::-webkit-scrollbar {
  width: 10px;
  height: 10px;
}

.container::-webkit-scrollbar-track {
  background: transparent;
}

.container::-webkit-scrollbar-thumb {
  background: var(--ef-rule);
  border: 2px solid transparent;
  background-clip: content-box;
}

.container::-webkit-scrollbar-thumb:hover {
  background: var(--ef-ink-2);
  border: 2px solid transparent;
  background-clip: content-box;
}

/* 表单输入的统一外观（新建 / 找回 / 解锁共用） */
.field {
  display: flex;
  flex-direction: column;
  gap: 0.35rem;
  min-width: 0;
  margin: 0;
}

.field__label {
  font-family: var(--ef-font-ui);
  font-size: var(--ef-t-field);
  font-weight: 600;
  line-height: 1.5;
  color: var(--ef-ink-2);
}

.field__input {
  width: 100%;
  min-width: 0;
  min-height: 44px;
  padding: 0.55rem 0.7rem;
  font-family: var(--ef-font-ui);
  font-size: 1rem;
  line-height: 1.5;
  color: var(--ef-ink);
  background: var(--ef-panel);
  border: 1px solid var(--ef-rule);
  border-radius: 0;
  outline: none;
  -webkit-appearance: none;
  appearance: none;
  transition: border-color 0.15s;
}

.field__input::placeholder {
  color: var(--ef-ink-2);
  opacity: 0.7;
}

@media (hover: hover) and (pointer: fine) {
  .field__input:hover {
    border-color: var(--ef-ink-2);
  }
}

.field__input:focus-visible {
  border-color: var(--ef-ink);
  outline: 2px solid var(--ef-trace);
  outline-offset: -1px;
}

/* 出错只加重边框并配黄旗提示，不用红色 */
.field__input--error,
.field__input--error:focus-visible {
  border-color: var(--ef-ink);
  background: var(--ef-paper);
}

.field__input:-webkit-autofill {
  -webkit-text-fill-color: var(--ef-ink);
  -webkit-box-shadow: 0 0 0 1000px var(--ef-panel) inset;
}

@media (max-width: 560px) {
  .container {
    padding: 1rem;
  }
}

@media (max-height: 560px) {
  .container {
    padding-top: 0.85rem;
    padding-bottom: 0.85rem;
  }
}

@media (pointer: coarse) {
  .container::-webkit-scrollbar {
    width: 0;
  }
}
</style>
