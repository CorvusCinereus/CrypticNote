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
  <form class="recover ef-panel" novalidate @submit.prevent="check_and_reset">
    <button class="ef-btn small recover__back" type="button" @click="emit('back')">
      返回解锁
    </button>

    <header class="recover__head">
      <p class="ef-eyebrow slash">Recover</p>
      <h1 class="recover__title">找回密码</h1>
      <p class="recover__lead">
        回答安全问题以验证身份，通过后可重设主密码。
      </p>
    </header>

    <section class="recover__section" aria-labelledby="recover-questions">
      <h2 id="recover-questions" class="ef-pair recover__heading">
        <span class="ef-eyebrow">Security Questions</span>
        <span>安全问题</span>
      </h2>
      <p class="ef-field recover__note">答案不区分大小写，多余空格会被忽略</p>

      <div v-for="(question, index) in questions" :key="index" class="qa">
        <div class="qa__head">
          <span class="ef-tag">0{{ index + 1 }}</span>
          <span class="qa__question">{{ question || `第 ${index + 1} 个安全问题` }}</span>
        </div>
        <div class="field qa__field">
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

    <p v-if="error" class="ef-notice ef-in-wipe recover__message" role="alert" data-flag="注意">
      {{ error }}
    </p>

    <div class="recover__actions">
      <button
        class="ef-btn go recover__submit"
        type="submit"
        :disabled="submitting || loading"
        :aria-busy="submitting ? 'true' : 'false'"
      >
        {{ submitting ? '验证中…' : '验证并重置密码' }}
      </button>
    </div>
  </form>
</template>

<style scoped>
.recover {
  width: 100%;
  max-width: 680px;
  margin: auto;
  padding: clamp(1.25rem, 3.5vw, 2.25rem);
  color: var(--ef-ink);
}

.recover__back {
  margin-bottom: 1.5rem;
}

.recover__head {
  padding-bottom: 1.35rem;
  border-bottom: 1px solid var(--ef-ink);
}

.recover__title {
  margin: 0.35rem 0 0;
  font-family: var(--ef-font-ui);
  font-size: clamp(1.75rem, 4vw, var(--ef-t-h1));
  font-weight: 800;
  line-height: 1.2;
  letter-spacing: 0;
}

.recover__lead {
  max-width: var(--ef-measure);
  margin: 0.6rem 0 0;
  font-family: var(--ef-font-text);
  font-size: var(--ef-t-ui);
  line-height: 1.75;
  color: var(--ef-ink-2);
}

.recover__section {
  padding-top: 1.5rem;
}

.recover__heading {
  margin: 0;
  display: flex;
}

.recover__heading > :last-child {
  font-size: 1.125rem;
}

.recover__note {
  margin: 0.4rem 0 0;
}

.qa {
  display: grid;
  grid-template-columns: minmax(0, 1.25fr) minmax(0, 1fr);
  gap: 0.75rem 1.25rem;
  align-items: end;
  margin-top: 1rem;
  padding-top: 1rem;
  border-top: 1px solid var(--ef-rule);
}

.qa__head {
  display: flex;
  align-items: baseline;
  gap: 0.7rem;
  min-width: 0;
  padding-bottom: 0.15rem;
}

.qa__question {
  font-family: var(--ef-font-text);
  font-size: 1rem;
  line-height: 1.7;
  color: var(--ef-ink);
  word-break: break-word;
  overflow-wrap: anywhere;
}

.qa__field {
  min-width: 0;
}

.recover__message {
  margin-top: 1.1rem;
  font-size: 0.875rem;
  line-height: 1.6;
}

.recover__actions {
  display: flex;
  justify-content: flex-end;
  margin-top: 1.25rem;
}

.recover__submit {
  justify-content: center;
  min-width: 13rem;
  min-height: 44px;
}

@media (max-width: 560px) {
  .qa {
    grid-template-columns: minmax(0, 1fr);
    gap: 0.6rem;
  }

  .recover__actions .recover__submit {
    width: 100%;
    min-width: 0;
  }

  .recover__back {
    margin-bottom: 1rem;
  }
}

@media (pointer: coarse) {
  .recover__back {
    min-height: 44px;
  }

  .recover__submit {
    min-height: 48px;
  }
}
</style>
