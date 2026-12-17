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
    <section class="unlock__intro" aria-label="CrypticNote">
      <p class="ef-eyebrow slash">Encrypted Notebook</p>
      <h1 class="ef-wordmark unlock__mark">
        <span class="solid ef-in-drive">CRYPTIC</span>
        <span
          class="hollow ef-in-drive"
          style="animation-delay: 140ms"
          aria-hidden="true"
        >NOTE</span>
      </h1>
      <p class="unlock__tag">
        <span class="ef-marker ef-in-stroke">本地优先的加密笔记本</span>
      </p>
      <p class="unlock__lead">
        笔记只在本机加密保存，没有网络账户，也不需要联网；输入主密码即可打开。
      </p>
      <ul class="ef-facts ef-field unlock__facts" aria-label="加密方式">
        <li>AES-256-GCM</li>
        <li>Argon2id</li>
        <li>本地存储</li>
      </ul>
    </section>

    <section class="ef-panel unlock__card" aria-labelledby="unlock-title">
      <header class="unlock__head">
        <h2 id="unlock-title" class="ef-pair unlock__title">
          <span class="ef-eyebrow slash">Unlock</span>
          <span>解锁笔记本</span>
        </h2>
        <p class="ef-field unlock__hint">输入主密码以继续</p>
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

      <p v-if="error" class="ef-notice ef-in-wipe unlock__message" role="alert" data-flag="注意">
        {{ error }}
      </p>

      <div class="unlock__actions">
        <button
          class="ef-btn go unlock__submit"
          type="submit"
          :disabled="submitting"
          :aria-busy="submitting ? 'true' : 'false'"
        >
          {{ submitting ? '解锁中…' : '解锁' }}
        </button>
      </div>

      <button class="ef-btn unlock__forget" type="button" @click="emit('forget')">
        忘记密码？通过安全问题恢复
      </button>
    </section>
  </form>
</template>

<style scoped>
.unlock {
  display: grid;
  grid-template-columns: minmax(0, 1fr) minmax(300px, 390px);
  gap: clamp(1.5rem, 4vw, 4rem);
  align-items: center;
  width: 100%;
  max-width: 1040px;
  margin: auto;
  padding: 0.75rem 0;
  color: var(--ef-ink);
}

.unlock__intro {
  min-width: 0;
}

.unlock__mark {
  --ef-wordmark: clamp(2.75rem, 6.5vw, 5.5rem);
  margin: 0.5rem 0 0;
}

.unlock__tag {
  margin: 1.35rem 0 0;
  font-family: var(--ef-font-ui);
  font-size: 1rem;
  line-height: 1.6;
}

.unlock__lead {
  max-width: 26rem;
  margin: 0.9rem 0 0;
  font-family: var(--ef-font-text);
  font-size: var(--ef-t-body);
  line-height: 1.8;
  color: var(--ef-ink-2);
}

.unlock__facts {
  margin-top: 1.5rem;
}

.unlock__card {
  padding: 1.4rem 1.4rem 1.35rem;
}

.unlock__head {
  margin-bottom: 1.1rem;
}

.unlock__title {
  margin: 0;
  display: flex;
}

.unlock__title > :last-child {
  font-size: 1.5rem;
}

.unlock__hint {
  margin: 0.45rem 0 0;
}

.unlock__message {
  margin-top: 0.9rem;
  font-size: 0.875rem;
  line-height: 1.6;
}

.unlock__actions {
  margin-top: 1.1rem;
}

.unlock__submit {
  justify-content: center;
  width: 100%;
  min-height: 44px;
  font-size: 0.95rem;
}

.unlock__forget {
  justify-content: center;
  width: 100%;
  min-height: 44px;
  margin-top: 0.6rem;
  padding-inline: 0.9rem;
  white-space: normal;
  text-align: center;
  line-height: 1.4;
}

@media (max-width: 860px) {
  .unlock {
    grid-template-columns: minmax(0, 1fr);
    gap: 1.5rem;
    align-content: center;
  }

  .unlock__mark {
    --ef-wordmark: clamp(2.5rem, 11vw, 4rem);
  }

  .unlock__lead {
    max-width: 34rem;
  }

  .unlock__facts {
    margin-top: 1rem;
  }
}

@media (max-width: 420px) {
  .unlock__lead {
    font-size: 1rem;
  }

  .unlock__card {
    padding: 1.2rem 1rem 1.1rem;
  }
}

@media (max-height: 520px) {
  .unlock {
    align-items: start;
  }
}

@media (pointer: coarse) {
  .unlock__submit,
  .unlock__forget {
    min-height: 48px;
  }
}
</style>
