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
import { onMounted, ref } from 'vue';
import { invoke } from '@tauri-apps/api/core';

const emit = defineEmits(['back', 'new_passwd'])

const questions = ref(['', '', ''])
const answers = ref(['', '', ''])

const loading = ref(false)
const submitting = ref(false)
const error = ref('')

function errorMessage(err) {
  if (typeof err === 'string') return err;
  if (err && typeof err.message === 'string') return err.message;
  return '验证失败，请稍后重试';
}

onMounted(load_questions)

async function load_questions() {
  loading.value = true;
  try {
    const list = await invoke('security_questions');
    if (Array.isArray(list) && list.length > 0) {
      questions.value = [0, 1, 2].map((index) =>
        typeof list[index] === 'string' ? list[index] : ''
      );
    }
  } catch (err) {
    error.value = errorMessage(err);
  } finally {
    loading.value = false;
  }
}

async function check_and_reset() {
  if (submitting.value) return;

  error.value = '';
  const submitted = answers.value.map((answer) => answer.trim());
  for (let i = 0; i < submitted.length; i += 1) {
    if (!submitted[i]) {
      error.value = `第 ${i + 1} 个安全问题的答案不能为空`;
      return;
    }
  }

  submitting.value = true;
  try {
    await invoke('verify_security_answers', {
      request: { answers: submitted },
    });
    emit('new_passwd', submitted);
    answers.value = ['', '', ''];
  } catch (err) {
    error.value = errorMessage(err);
  } finally {
    submitting.value = false;
  }
}
</script>

<template>
  <form class="recover" novalidate @submit.prevent="check_and_reset">
    <span class="recover__seal" aria-hidden="true">密</span>

    <button class="recover__back" type="button" @click="emit('back')">
      ← 返回解锁
    </button>

    <header class="recover__head">
      <h1 class="recover__title">找回密码</h1>
      <p class="recover__lead">回答安全问题以验证身份，通过后可重设主密码</p>
    </header>

    <section class="recover__section">
      <h2 class="recover__heading">
        安全问题
        <span class="recover__note">答案不区分大小写，多余空格会被忽略</span>
      </h2>

      <div v-for="(question, index) in questions" :key="index" class="qa">
        <span class="qa__legend">问题 {{ index + 1 }}</span>
        <span class="qa__question">{{ question || `第 ${index + 1} 个安全问题` }}</span>
        <div class="field">
          <label class="field__label" :for="`recover-answer-${index}`">答案</label>
          <input
            :id="`recover-answer-${index}`"
            class="field__input"
            :class="{ 'field__input--error': error }"
            type="text"
            autocomplete="off"
            placeholder="答案"
            v-model="answers[index]"
          >
        </div>
      </div>
    </section>

    <p v-if="error" class="recover__message" role="alert">
      {{ error }}
    </p>

    <div class="recover__actions">
      <button class="seal-button" type="submit" :disabled="submitting || loading">
        {{ submitting ? '验证中…' : '验证并重置密码' }}
      </button>
    </div>
  </form>
</template>

<style scoped>
.recover {
  position: relative;
  width: 100%;
  max-width: 520px;
  min-width: 0;
  margin: auto;
  padding: 8px 4px 24px;
  color: var(--ink);
  animation: recover-in 0.5s ease both;
}

@keyframes recover-in {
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
.recover__seal {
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

.recover__back {
  display: inline-flex;
  align-items: center;
  margin: 0 0 14px -6px;
  padding: 3px 6px;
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
  .recover__back:hover {
    color: var(--seal);
  }
}

.recover__back:focus-visible {
  outline: 2px solid var(--seal);
  outline-offset: 2px;
}

.recover__head {
  margin-bottom: 24px;
}

.recover__title {
  margin: 0;
  font-size: 30px;
  font-weight: 600;
  letter-spacing: 0.16em;
  line-height: 1.5;
}

/* 一笔墨痕 */
.recover__head::after {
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

.recover__lead {
  margin: 6px 0 0;
  font-size: 14px;
  letter-spacing: 0.04em;
  color: var(--ink-soft);
}

.recover__section {
  margin-bottom: 18px;
}

.recover__heading {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 6px 10px;
  margin: 0 0 8px;
  font-size: 17px;
  font-weight: 600;
  letter-spacing: 0.14em;
  color: var(--ink);
}

.recover__heading::before {
  content: "";
  width: 6px;
  height: 18px;
  border-radius: 3px;
  background: var(--seal);
  opacity: 0.85;
}

.recover__note {
  font-size: 12.5px;
  font-weight: 400;
  letter-spacing: 0.06em;
  color: var(--ink-faint);
}

.qa {
  display: flex;
  flex-direction: column;
  gap: 2px;
  min-width: 0;
  margin: 12px 0 0;
  padding: 12px 16px 8px;
  background: rgba(255, 253, 246, 0.38);
  border: 1px solid var(--rule);
  border-left: 3px solid rgba(168, 52, 42, 0.55);
  border-radius: 10px;
}

.qa__legend {
  font-size: 12px;
  letter-spacing: 0.22em;
  color: var(--seal);
}

.qa__question {
  font-size: 15.5px;
  line-height: 1.6;
  letter-spacing: 0.02em;
  color: var(--ink);
  word-break: break-word;
  overflow-wrap: anywhere;
}

.field {
  display: flex;
  flex-direction: column;
  gap: 2px;
  padding: 6px 0 2px;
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

.recover__message {
  margin: 10px 0 0;
  font-size: 13.5px;
  letter-spacing: 0.04em;
  color: var(--seal);
}

.recover__actions {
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

@media (max-width: 640px) {
  .recover__seal {
    display: none;
  }

  .recover__title {
    font-size: 24px;
  }
}

@media (pointer: coarse) {
  .recover__back {
    min-height: 44px;
    margin-left: 0;
    padding: 8px 10px;
  }

  .seal-button {
    min-height: 48px;
  }
}
</style>
