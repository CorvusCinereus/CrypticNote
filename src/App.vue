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
    <Title />
    <main class="container">
      <Login v-if="page === 0" @unlock="() => page = 1" @forget="open_forget"></Login>
      <Forget v-if="page === 2" @back="() => page = 1" @new_passwd="on_new_passwd"></Forget>
      <Note v-if="page === 1"></Note>
      <New v-if="page === 3" :reset-answers="reset_answers" @finished="on_finished"></New>
    </main>
  </div>
</template>

<style>
:root {
  color-scheme: light;

  /* 水墨 · 信纸 */
  --ink: #2a2924;
  --ink-soft: #6d675b;
  --ink-faint: #a49c8c;
  --paper: #f7f2e4;
  --paper-shade: #efe6d2;
  --rule: rgba(112, 98, 74, 0.16);
  --rule-strong: rgba(112, 98, 74, 0.34);
  --margin-line: rgba(168, 52, 42, 0.38);
  --seal: #a8342a;
  --seal-deep: #8c2a22;
  --app-border: rgba(74, 64, 46, 0.3);

  font-family: "Songti SC", "STSong", "Noto Serif SC", "Noto Serif CJK SC",
    "Source Han Serif SC", "SimSun", "KaiTi", "STKaiti", serif;
  font-size: 16px;
  line-height: 1.75;
  font-weight: 400;
  color: var(--ink);
  background-color: transparent;

  font-synthesis: none;
  text-rendering: optimizeLegibility;
  -webkit-font-smoothing: antialiased;
  -moz-osx-font-smoothing: grayscale;
  -webkit-text-size-adjust: 100%;
  text-size-adjust: 100%;
}

* {
  box-sizing: border-box;
  -webkit-tap-highlight-color: transparent;
}

button,
a,
input,
textarea {
  touch-action: manipulation;
}

html,
body,
#app {
  height: 100%;
  height: 100dvh;
  background: transparent;
}

body {
  margin: 0;
  overflow: hidden;
  overscroll-behavior: none;
}

.app-shell {
  position: relative;
  display: flex;
  flex-direction: column;
  width: 100%;
  height: 100%;
  overflow: hidden;
  isolation: isolate;
  /* 兼容 Android 边到边显示：为状态栏、刘海与导航栏预留安全区 */
  padding: env(safe-area-inset-top, 0px) env(safe-area-inset-right, 0px)
    env(safe-area-inset-bottom, 0px) env(safe-area-inset-left, 0px);
  border-radius: 14px;
  background-color: var(--paper);
  /* 宣纸肌理：柔光、纤维与陈纸的暖色沉淀 */
  background-image:
    radial-gradient(120% 90% at 12% -10%, rgba(255, 253, 246, 0.95), transparent 58%),
    radial-gradient(90% 70% at 92% 108%, rgba(196, 180, 148, 0.35), transparent 70%),
    repeating-linear-gradient(0deg, rgba(120, 106, 82, 0.035) 0 1px, transparent 1px 3px),
    repeating-linear-gradient(90deg, rgba(120, 106, 82, 0.03) 0 1px, transparent 1px 4px);
  border: 1px solid var(--app-border);
  box-shadow:
    inset 0 1px 0 rgba(255, 255, 255, 0.45),
    inset 0 0 80px rgba(122, 104, 68, 0.14);
}

.app-shell--maximized {
  border-radius: 0;
}

/* 淡墨晕染 */
.app-shell::before {
  content: "";
  position: absolute;
  top: 0;
  right: 0;
  bottom: 0;
  left: 0;
  z-index: 0;
  pointer-events: none;
  background:
    radial-gradient(42% 30% at 96% 4%, rgba(42, 41, 36, 0.12), transparent 72%),
    radial-gradient(38% 26% at 4% 98%, rgba(42, 41, 36, 0.1), transparent 74%),
    radial-gradient(22% 18% at 88% 88%, rgba(168, 52, 42, 0.06), transparent 70%);
  filter: blur(10px);
}

.container {
  position: relative;
  z-index: 1;
  display: flex;
  flex: 1;
  flex-direction: column;
  align-items: flex-start;
  min-height: 0;
  padding: 64px 56px 64px 96px;
  overflow: auto;
  overscroll-behavior: contain;
  -webkit-overflow-scrolling: touch;
  /* 信纸：横格线与左侧朱线 */
  background-image:
    repeating-linear-gradient(to bottom, transparent 0 31px, var(--rule) 31px 32px),
    linear-gradient(
      to right,
      transparent 63px,
      var(--margin-line) 63px 64.5px,
      transparent 64.5px
    );
  background-attachment: local;
}

.container::-webkit-scrollbar {
  width: 10px;
}

.container::-webkit-scrollbar-track {
  background: transparent;
}

.container::-webkit-scrollbar-thumb {
  background: rgba(112, 98, 74, 0.28);
  background-clip: content-box;
  border: 3px solid transparent;
  border-radius: 999px;
}

.container::-webkit-scrollbar-thumb:hover {
  background: rgba(112, 98, 74, 0.45);
  background-clip: content-box;
}

::selection {
  color: var(--ink);
  background: rgba(168, 52, 42, 0.18);
}

@media (max-width: 560px) {
  .container {
    padding: 28px 16px 32px 48px;
    background-image:
      repeating-linear-gradient(to bottom, transparent 0 31px, var(--rule) 31px 32px),
      linear-gradient(
        to right,
        transparent 35px,
        var(--margin-line) 35px 36.5px,
        transparent 36.5px
      );
  }
}

@media (max-height: 560px) {
  .container {
    padding-top: 24px;
    padding-bottom: 24px;
  }
}

/* Android / 触屏设备：全屏无圆角、使用系统字体回退与触控细节 */
@media (pointer: coarse) {
  :root {
    font-synthesis: weight style;
  }

  .app-shell {
    border: 0;
    border-radius: 0;
  }

  .app-shell::before {
    filter: none;
  }

  .container::-webkit-scrollbar {
    width: 0;
  }
}
</style>
