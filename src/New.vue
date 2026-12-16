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
import { computed, ref } from 'vue';
import { invoke } from '@tauri-apps/api/core';

const passwd = ref('')
const confirm_passwd = ref('')

const safe_question1 = ref('')
const safe_answer1 = ref('')

const safe_question2 = ref('')
const safe_answer2 = ref('')

const safe_question3 = ref('')
const safe_answer3 = ref('')

const submitting = ref(false)
const error = ref('')
const success = ref('')
const finished = ref(false)

const props = defineProps({
  resetAnswers: { type: Array, default: null },
})

const emit = defineEmits(['finished'])

const is_reset = computed(
  () => Array.isArray(props.resetAnswers) && props.resetAnswers.length > 0
)

const submit_label = computed(() => {
  if (submitting.value) return is_reset.value ? '重置中…' : '创建中…'
  return is_reset.value ? '重置并保存' : '创建笔记本'
})

const mismatch = computed(
  () => confirm_passwd.value.length > 0 && passwd.value !== confirm_passwd.value
)

function validate() {
  if (passwd.value.trim().length === 0) return '主密码不能为空'
  if (passwd.value !== confirm_passwd.value) return '两次输入的主密码不一致'

  const questions = [
    [safe_question1.value, safe_answer1.value],
    [safe_question2.value, safe_answer2.value],
    [safe_question3.value, safe_answer3.value],
  ]

  for (let i = 0; i < questions.length; i += 1) {
    const [question, answer] = questions[i]
    if (!question.trim()) return `第 ${i + 1} 个安全问题不能为空`
    if (!answer.trim()) return `第 ${i + 1} 个安全问题的答案不能为空`
    if (question.trim().length > 200) return `第 ${i + 1} 个安全问题不能超过 200 个字符`
    if (answer.trim().length > 200) return `第 ${i + 1} 个安全问题的答案不能超过 200 个字符`
  }

  return ''
}

function errorMessage(err) {
  if (typeof err === 'string') return err
  if (err && typeof err.message === 'string') return err.message
  return '保存失败，请稍后重试'
}

async function create() {
  if (submitting.value) return

  error.value = ''
  success.value = ''

  const message = validate()
  if (message) {
    error.value = message
    return
  }

  submitting.value = true

  try {
    const securityQuestions = [
      { question: safe_question1.value, answer: safe_answer1.value },
      { question: safe_question2.value, answer: safe_answer2.value },
      { question: safe_question3.value, answer: safe_answer3.value },
    ]

    if (is_reset.value) {
      await invoke('reset_vault', {
        request: {
          answers: props.resetAnswers,
          masterPassword: passwd.value,
          securityQuestions,
        },
      })
    } else {
      await invoke('create_vault', {
        request: {
          masterPassword: passwd.value,
          securityQuestions,
        },
      })
    }

    passwd.value = ''
    confirm_passwd.value = ''
    safe_question1.value = ''
    safe_answer1.value = ''
    safe_question2.value = ''
    safe_answer2.value = ''
    safe_question3.value = ''
    safe_answer3.value = ''

    success.value = is_reset.value
      ? '主密码已重置，请妥善保管新的主密码'
      : '加密笔记本已创建，请妥善保管主密码'
    finished.value = true
  } catch (err) {
    error.value = errorMessage(err)
  } finally {
    submitting.value = false
  }
}
</script>

<template>
  <form class="letter" novalidate @submit.prevent="create">
    <span class="letter__seal" aria-hidden="true">密</span>

    <header class="letter__head">
      <h1 class="letter__title">{{ is_reset ? '重设主密码' : '创建你的加密笔记本' }}</h1>
      <p class="letter__lead">
        {{ is_reset ? '身份已验证，设置新的主密码与安全问题' : '设置主密码与恢复方式，之后无法跳过此步骤' }}
      </p>
    </header>

    <section class="letter__section">
      <h2 class="letter__heading">主密码</h2>

      <div class="field">
        <label class="field__label" for="passwd">主密码</label>
        <input
          id="passwd"
          class="field__input"
          type="password"
          autocomplete="new-password"
          placeholder="输入主密码"
          v-model="passwd"
        >
      </div>

      <div class="field">
        <label class="field__label" for="confirm-passwd">确认主密码</label>
        <input
          id="confirm-passwd"
          class="field__input"
          :class="{ 'field__input--error': mismatch }"
          type="password"
          autocomplete="new-password"
          placeholder="再次输入主密码"
          v-model="confirm_passwd"
        >
        <span v-if="mismatch" class="field__hint">两次输入的主密码不一致</span>
      </div>
    </section>

    <section class="letter__section">
      <h2 class="letter__heading">
        安全问题
        <span class="letter__note">用于找回密码</span>
      </h2>

      <fieldset class="qa">
        <legend class="qa__legend">问题一</legend>
        <div class="qa__fields">
          <div class="field">
            <label class="field__label" for="question-1">问题</label>
            <input id="question-1" class="field__input" type="text" placeholder="问题" v-model="safe_question1">
          </div>
          <div class="field">
            <label class="field__label" for="answer-1">答案</label>
            <input id="answer-1" class="field__input" type="text" autocomplete="off" placeholder="答案" v-model="safe_answer1">
          </div>
        </div>
      </fieldset>

      <fieldset class="qa">
        <legend class="qa__legend">问题二</legend>
        <div class="qa__fields">
          <div class="field">
            <label class="field__label" for="question-2">问题</label>
            <input id="question-2" class="field__input" type="text" placeholder="问题" v-model="safe_question2">
          </div>
          <div class="field">
            <label class="field__label" for="answer-2">答案</label>
            <input id="answer-2" class="field__input" type="text" autocomplete="off" placeholder="答案" v-model="safe_answer2">
          </div>
        </div>
      </fieldset>

      <fieldset class="qa">
        <legend class="qa__legend">问题三</legend>
        <div class="qa__fields">
          <div class="field">
            <label class="field__label" for="question-3">问题</label>
            <input id="question-3" class="field__input" type="text" placeholder="问题" v-model="safe_question3">
          </div>
          <div class="field">
            <label class="field__label" for="answer-3">答案</label>
            <input id="answer-3" class="field__input" type="text" autocomplete="off" placeholder="答案" v-model="safe_answer3">
          </div>
        </div>
      </fieldset>
    </section>

    <p v-if="error" class="letter__message letter__message--error" role="alert">
      {{ error }}
    </p>
    <p v-else-if="success" class="letter__message letter__message--success" role="status">
      {{ success }}
    </p>

    <div class="letter__actions">
      <button v-if="!finished" class="seal-button" type="submit" :disabled="submitting">
        {{ submit_label }}
      </button>
      <button v-else class="seal-button" type="button" @click="emit('finished')">
        开始使用
      </button>
    </div>
  </form>
</template>

<style scoped>
.letter {
  position: relative;
  width: 100%;
  max-width: 640px;
  min-width: 0;
  padding: 8px 4px 24px;
  color: var(--ink);
  animation: letter-in 0.5s ease both;
}

@keyframes letter-in {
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
.letter__seal {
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

.letter__head {
  margin-bottom: 26px;
}

.letter__title {
  margin: 0;
  font-size: 30px;
  font-weight: 600;
  letter-spacing: 0.16em;
  line-height: 1.5;
}

/* 一笔墨痕 */
.letter__head::after {
  content: "";
  display: block;
  width: 148px;
  height: 3px;
  margin-top: 14px;
  border-radius: 2px;
  background: linear-gradient(
    90deg,
    rgba(42, 41, 36, 0.85),
    rgba(42, 41, 36, 0.18) 82%,
    transparent
  );
}

.letter__lead {
  margin: 6px 0 0;
  font-size: 14px;
  letter-spacing: 0.04em;
  color: var(--ink-soft);
}

.letter__section {
  margin-bottom: 22px;
}

.letter__heading {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 6px 10px;
  margin: 26px 0 6px;
  font-size: 17px;
  font-weight: 600;
  letter-spacing: 0.14em;
  color: var(--ink);
}

.letter__heading::before {
  content: "";
  width: 6px;
  height: 18px;
  border-radius: 3px;
  background: var(--seal);
  opacity: 0.85;
}

.letter__note {
  font-size: 12.5px;
  font-weight: 400;
  letter-spacing: 0.06em;
  color: var(--ink-faint);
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
  padding: 7px 12px;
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

.field__hint {
  font-size: 12.5px;
  letter-spacing: 0.06em;
  color: var(--seal);
}

.qa {
  min-width: 0;
  margin: 6px 0 14px;
  padding: 0;
  border: 0;
}

.qa__legend {
  padding: 0;
  font-size: 13px;
  letter-spacing: 0.22em;
  color: var(--seal);
}

.qa__fields {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 0 28px;
}

.letter__message {
  margin: 0 0 10px;
  font-size: 13.5px;
  letter-spacing: 0.04em;
}

.letter__message--error {
  color: var(--seal);
}

.letter__message--success {
  color: #476a4d;
}

.letter__actions {
  display: flex;
  justify-content: flex-end;
  margin-top: 12px;
}

/* 印章式按钮 */
.seal-button {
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
  .letter__seal {
    display: none;
  }

  .letter__title {
    font-size: 24px;
  }
}

@media (max-width: 560px) {
  .qa__fields {
    grid-template-columns: 1fr;
  }
}

@media (max-width: 560px), (pointer: coarse) {
  .letter__actions .seal-button {
    width: 100%;
  }
}

@media (pointer: coarse) {
  .seal-button {
    min-height: 48px;
  }
}
</style>
