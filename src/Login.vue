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
import { ref } from 'vue';
import { invoke } from '@tauri-apps/api/core';

const emit = defineEmits(['unlock', 'forget']);
const passwd = ref('');
const submitting = ref(false);
const error = ref('');

function errorMessage(err) {
  if (typeof err === 'string') return err;
  if (err && typeof err.message === 'string') return err.message;
  return '解锁失败，请稍后重试';
}

async function unlock() {
  if (submitting.value) return;

  error.value = '';
  if (passwd.value.trim().length === 0) {
    error.value = '请输入主密码';
    return;
  }

  submitting.value = true;
  try {
    await invoke('unlock_vault', {
      request: { masterPassword: passwd.value },
    });
    passwd.value = '';
    emit('unlock');
  } catch (err) {
    error.value = errorMessage(err);
  } finally {
    submitting.value = false;
  }
}
</script>

<template>
  <form class="unlock" novalidate @submit.prevent="unlock">
    <span class="unlock__seal" aria-hidden="true">密</span>

    <header class="unlock__head">
      <img class="unlock__mark" src="/icon.svg" alt="">
      <h1 class="unlock__title">CrypticNote</h1>
      <p class="unlock__lead">输入主密码解锁你的加密笔记本</p>
    </header>

    <div class="field">
      <label class="field__label" for="login-passwd">主密码</label>
      <input
        id="login-passwd"
        class="field__input"
        :class="{ 'field__input--error': error }"
        type="password"
        autocomplete="current-password"
        placeholder="主密码"
        autofocus
        v-model="passwd"
      >
    </div>

    <p v-if="error" class="unlock__message" role="alert">
      {{ error }}
    </p>

    <div class="unlock__actions">
      <button class="seal-button" type="submit" :disabled="submitting">
        {{ submitting ? '解锁中…' : '解锁' }}
      </button>
    </div>

    <button class="unlock__forget" type="button" @click="emit('forget')">
      忘记密码？通过安全问题恢复
    </button>
  </form>
</template>

<style scoped>
.unlock {
  position: relative;
  width: 100%;
  max-width: 460px;
  min-width: 0;
  margin: auto;
  padding: 8px 4px 24px;
  color: var(--ink);
  animation: unlock-in 0.5s ease both;
}

@keyframes unlock-in {
  from {
    opacity: 0;
    transform: translateY(8px);
  }

  to {
    opacity: 1;
    transform: none;
  }
}

/* 朱砂闲章 */
.unlock__seal {
  position: absolute;
  top: -14px;
  right: 6px;
  display: grid;
  place-items: center;
  width: 46px;
  height: 46px;
  font-family: "KaiTi", "STKaiti", "Songti SC", serif;
  font-size: 24px;
  line-height: 1;
  color: var(--seal);
  border: 2px solid var(--seal);
  border-radius: 10px;
  box-shadow: inset 0 0 0 2px rgba(168, 52, 42, 0.25);
  opacity: 0.8;
  transform: rotate(-6deg);
  pointer-events: none;
  -webkit-user-select: none;
  user-select: none;
  -webkit-touch-callout: none;
}

.unlock__head {
  margin-bottom: 24px;
}

.unlock__mark {
  display: block;
  width: 64px;
  height: 64px;
  margin-bottom: 10px;
  border-radius: 16px;
  filter: drop-shadow(0 2px 5px rgba(90, 30, 24, 0.16));
}

.unlock__title {
  margin: 0;
  font-size: 30px;
  font-weight: 600;
  letter-spacing: 0.16em;
  line-height: 1.5;
}

/* 一笔墨痕 */
.unlock__head::after {
  content: "";
  display: block;
  width: 148px;
  height: 3px;
  margin-top: 12px;
  border-radius: 2px;
  background: linear-gradient(
    90deg,
    rgba(42, 41, 36, 0.85),
    rgba(42, 41, 36, 0.18) 82%,
    transparent
  );
}

.unlock__lead {
  margin: 6px 0 0;
  font-size: 14px;
  letter-spacing: 0.04em;
  color: var(--ink-soft);
}

.field {
  display: flex;
  flex-direction: column;
  gap: 2px;
  padding: 8px 0 2px;
}

.field__label {
  font-size: 12.5px;
  letter-spacing: 0.18em;
  color: var(--ink-soft);
}

.field__input {
  width: 100%;
  padding: 9px 12px;
  font-family: inherit;
  font-size: 16px;
  line-height: 1.6;
  color: var(--ink);
  background: rgba(255, 253, 246, 0.55);
  border: 1px solid var(--rule-strong);
  border-radius: 10px;
  outline: none;
  -webkit-appearance: none;
  appearance: none;
  transition:
    border-color 0.18s ease,
    background-color 0.18s ease,
    box-shadow 0.18s ease;
}

.field__input::placeholder {
  color: var(--ink-faint);
}

@media (hover: hover) and (pointer: fine) {
  .field__input:hover {
    border-color: rgba(42, 41, 36, 0.42);
  }
}

.field__input:focus {
  background: rgba(255, 253, 246, 0.85);
  border-color: var(--seal);
  box-shadow: 0 0 0 3px rgba(168, 52, 42, 0.12);
}

.field__input--error,
.field__input--error:focus {
  border-color: var(--seal-deep);
  box-shadow: 0 0 0 3px rgba(168, 52, 42, 0.16);
}

.field__input:-webkit-autofill {
  -webkit-text-fill-color: var(--ink);
  -webkit-box-shadow: 0 0 0 1000px var(--paper) inset;
}

.unlock__message {
  margin: 10px 0 0;
  font-size: 13.5px;
  letter-spacing: 0.04em;
  color: var(--seal);
}

.unlock__actions {
  margin-top: 18px;
}

/* 印章式按钮 */
.seal-button {
  width: 100%;
  padding: 10px 30px;
  font-family: inherit;
  font-size: 16px;
  letter-spacing: 0.24em;
  text-indent: 0.24em;
  color: #fbf6ea;
  background: linear-gradient(160deg, #b53a2f, var(--seal-deep));
  border: 1px solid #7d241d;
  border-radius: 12px;
  box-shadow:
    inset 0 0 0 3px rgba(251, 246, 234, 0.32),
    0 2px 6px rgba(90, 30, 24, 0.22);
  cursor: pointer;
  transition:
    transform 0.12s ease,
    filter 0.18s ease,
    box-shadow 0.18s ease;
}

@media (hover: hover) and (pointer: fine) {
  .seal-button:hover {
    filter: brightness(1.06);
    box-shadow:
      inset 0 0 0 3px rgba(251, 246, 234, 0.4),
      0 3px 10px rgba(90, 30, 24, 0.28);
  }
}

.seal-button:active {
  transform: translateY(1px);
  filter: brightness(0.96);
}

.seal-button:disabled {
  opacity: 0.65;
  cursor: not-allowed;
}

.seal-button:focus-visible {
  outline: 2px solid var(--seal);
  outline-offset: 3px;
}

.unlock__forget {
  display: block;
  margin: 16px auto 0;
  padding: 4px 6px;
  font-family: inherit;
  font-size: 13px;
  letter-spacing: 0.08em;
  color: var(--ink-soft);
  background: transparent;
  border: 0;
  border-radius: 6px;
  cursor: pointer;
  transition: color 0.18s ease;
}

@media (hover: hover) and (pointer: fine) {
  .unlock__forget:hover {
    color: var(--seal);
    text-decoration: underline;
    text-underline-offset: 4px;
  }
}

.unlock__forget:focus-visible {
  outline: 2px solid var(--seal);
  outline-offset: 2px;
}

@media (max-width: 640px) {
  .unlock__seal {
    display: none;
  }

  .unlock__title {
    font-size: 24px;
  }
}

@media (pointer: coarse) {
  .seal-button {
    min-height: 48px;
  }

  .unlock__forget {
    display: flex;
    align-items: center;
    justify-content: center;
    min-height: 44px;
    margin-top: 10px;
    padding: 8px 12px;
  }
}
</style>
