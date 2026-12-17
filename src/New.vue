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

const questions = ref([
  { question: '', answer: '' },
  { question: '', answer: '' },
  { question: '', answer: '' },
])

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

  for (let i = 0; i < questions.value.length; i += 1) {
    const { question = '', answer = '' } = questions.value[i] ?? {}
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
    const securityQuestions = questions.value.map(({ question, answer }) => ({
      question,
      answer,
    }))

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
    questions.value = [
      { question: '', answer: '' },
      { question: '', answer: '' },
      { question: '', answer: '' },
    ]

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
  <form class="vault ef-panel" novalidate @submit.prevent="create">
    <header class="vault__head">
      <p class="ef-eyebrow slash">{{ is_reset ? 'Reset Vault' : 'New Vault' }}</p>
      <h1 class="vault__title">{{ is_reset ? '重设主密码' : '创建你的加密笔记本' }}</h1>
      <div class="ef-tri vault__tri" aria-hidden="true"><i></i><i></i><i></i></div>
      <p class="vault__lead">
        {{ is_reset ? '身份已验证，设置新的主密码与安全问题。' : '设置主密码与恢复方式，之后无法跳过此步骤。' }}
      </p>
    </header>

    <section class="vault__section" aria-labelledby="new-password">
      <h2 id="new-password" class="ef-pair vault__heading">
        <span class="ef-eyebrow">Master Password</span>
        <span>主密码</span>
      </h2>

      <div class="vault__grid">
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
          <span v-if="mismatch" class="ef-state is-alert vault__hint">
            两次输入的主密码不一致
          </span>
        </div>
      </div>
    </section>

    <section class="vault__section" aria-labelledby="new-questions">
      <h2 id="new-questions" class="ef-pair vault__heading">
        <span class="ef-eyebrow">Security Questions</span>
        <span>安全问题</span>
      </h2>
      <p class="ef-field vault__note">用于找回密码</p>

      <fieldset
        v-for="(item, index) in questions"
        :key="index"
        class="qa"
      >
        <legend class="ef-eyebrow slash qa__legend">Question 0{{ index + 1 }}</legend>
        <div class="vault__grid qa__grid">
          <div class="field">
            <label class="field__label" :for="`question-${index + 1}`">问题</label>
            <input
              :id="`question-${index + 1}`"
              class="field__input"
              type="text"
              maxlength="200"
              placeholder="问题"
              v-model="item.question"
            >
          </div>
          <div class="field">
            <label class="field__label" :for="`answer-${index + 1}`">答案</label>
            <input
              :id="`answer-${index + 1}`"
              class="field__input"
              type="text"
              maxlength="200"
              autocomplete="off"
              placeholder="答案"
              v-model="item.answer"
            >
          </div>
        </div>
      </fieldset>
    </section>

    <p v-if="error" class="ef-notice ef-in-wipe vault__message" role="alert" data-flag="注意">
      {{ error }}
    </p>
    <p v-else-if="success" class="vault__done" role="status">
      <span class="ef-state">{{ is_reset ? '已重置' : '已创建' }}</span>
      <span>{{ success }}</span>
    </p>

    <div class="vault__actions">
      <button
        v-if="!finished"
        class="ef-btn go vault__submit"
        type="submit"
        :disabled="submitting"
        :aria-busy="submitting ? 'true' : 'false'"
      >
        {{ submit_label }}
      </button>
      <button
        v-else
        class="ef-btn go vault__submit"
        type="button"
        @click="emit('finished')"
      >
        开始使用
      </button>
    </div>
  </form>
</template>

<style scoped>
.vault {
  width: 100%;
  max-width: 760px;
  margin: 0 auto;
  padding: clamp(1.25rem, 3.5vw, 2.25rem);
  color: var(--ef-ink);
}

.vault__title {
  margin: 0.35rem 0 0;
  font-family: var(--ef-font-ui);
  font-size: clamp(1.75rem, 4vw, 2.5rem);
  font-weight: 800;
  line-height: 1.22;
  letter-spacing: 0;
}

.vault__tri {
  margin: 0.9rem 0;
}

.vault__lead {
  max-width: var(--ef-measure);
  margin: 0;
  font-family: var(--ef-font-text);
  font-size: var(--ef-t-ui);
  line-height: 1.75;
  color: var(--ef-ink-2);
}

.vault__section {
  margin-top: 1.9rem;
}

.vault__heading {
  margin: 0;
  display: flex;
}

.vault__heading > :last-child {
  font-size: 1.125rem;
}

.vault__note {
  margin: 0.35rem 0 0;
}

.vault__grid {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 0.9rem 1.1rem;
  align-items: start;
  margin-top: 0.9rem;
}

.vault__hint {
  align-self: flex-start;
  margin-top: 0.15rem;
}

.qa {
  min-width: 0;
  margin: 1.15rem 0 0;
  padding: 1rem 0 0;
  border: 0;
  border-top: 1px solid var(--ef-rule);
}

.qa__legend {
  padding: 0;
  margin-bottom: 0.15rem;
  color: var(--ef-ink-2);
}

.qa__grid {
  margin-top: 0.55rem;
}

.vault__message {
  margin-top: 1.35rem;
  font-size: 0.875rem;
  line-height: 1.6;
}

.vault__done {
  display: flex;
  flex-wrap: wrap;
  align-items: baseline;
  gap: 0.5rem 0.65rem;
  margin: 1.35rem 0 0;
  font-size: var(--ef-t-ui);
  line-height: 1.6;
  color: var(--ef-ink-2);
}

.vault__actions {
  display: flex;
  justify-content: flex-end;
  margin-top: 1.35rem;
}

.vault__submit {
  justify-content: center;
  min-width: 12rem;
  min-height: 44px;
}

@media (max-width: 640px) {
  .vault__grid {
    grid-template-columns: minmax(0, 1fr);
  }

  .vault__actions .vault__submit {
    width: 100%;
    min-width: 0;
  }
}

@media (pointer: coarse) {
  .vault__submit {
    min-height: 48px;
  }
}
</style>
