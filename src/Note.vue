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
import { computed, nextTick, onMounted, ref } from 'vue';
import { invoke, isTauri } from '@tauri-apps/api/core';
import { ask, open, save } from '@tauri-apps/plugin-dialog';

const search = ref('')
const notes = ref([])
const active_id = ref(null)
const title = ref('')
const content = ref('')
const loading = ref(false)
const saving = ref(false)
const importing = ref(false)
const exporting = ref(false)
const error = ref('')
const status = ref('')
const title_input = ref(null)

const filtered_notes = computed(() => {
  const keyword = search.value.trim().toLowerCase()
  if (!keyword) return notes.value
  return notes.value.filter((item) => item.title.toLowerCase().includes(keyword))
})

const message = computed(() => error.value || status.value)
const message_class = computed(() =>
  error.value ? 'notes__status--error' : 'notes__status--success'
)

function errorMessage(err) {
  if (typeof err === 'string') return err
  if (err && typeof err.message === 'string') return err.message
  return '操作失败，请稍后重试'
}

async function refresh_notes() {
  loading.value = true
  try {
    const list = await invoke('list_notes')
    notes.value = Array.isArray(list) ? list : []
  } catch (err) {
    error.value = errorMessage(err)
  } finally {
    loading.value = false
  }
}

async function new_note() {
  active_id.value = null
  title.value = ''
  content.value = ''
  error.value = ''
  status.value = ''
  await nextTick()
  title_input.value?.focus()
}

async function load_note(item) {
  error.value = ''
  status.value = ''
  try {
    const body = await invoke('read_note', { request: { id: item.id } })
    active_id.value = item.id
    title.value = item.title
    content.value = typeof body === 'string' ? body : ''
  } catch (err) {
    error.value = errorMessage(err)
  }
}

async function delete_note(item) {
  const message = `确定删除笔记“${item.title}”吗？删除后无法恢复。`
  let confirmed = false
  try {
    confirmed = isTauri()
      ? await ask(message, {
          title: '删除笔记',
          kind: 'warning',
          okLabel: '删除',
          cancelLabel: '取消',
        })
      : window.confirm(message)
  } catch {
    confirmed = false
  }
  if (!confirmed) return

  error.value = ''
  status.value = ''
  try {
    await invoke('delete_note', { request: { id: item.id } })
    if (active_id.value === item.id) {
      active_id.value = null
      title.value = ''
      content.value = ''
    }
    await refresh_notes()
    status.value = '笔记已删除'
  } catch (err) {
    error.value = errorMessage(err)
  }
}

async function save_note() {
  if (saving.value) return false

  error.value = ''
  status.value = ''

  if (title.value.trim().length === 0) {
    error.value = '笔记标题不能为空'
    title_input.value?.focus()
    return false
  }

  saving.value = true
  try {
    const saved = await invoke('save_note', {
      request: {
        id: active_id.value,
        title: title.value.trim(),
        body: content.value,
      },
    })
    active_id.value = saved.id
    title.value = saved.title
    await refresh_notes()
    status.value = '已加密保存'
    return true
  } catch (err) {
    error.value = errorMessage(err)
    return false
  } finally {
    saving.value = false
  }
}

async function import_notes() {
  if (importing.value) return

  error.value = ''
  status.value = ''

  if (!isTauri()) {
    error.value = '导入功能仅在桌面应用中可用'
    return
  }

  let selected = null
  try {
    selected = await open({
      title: '导入笔记',
      multiple: true,
      directory: false,
      filters: [
        { name: 'Markdown 或文本笔记', extensions: ['md', 'markdown', 'txt'] },
      ],
    })
  } catch (err) {
    error.value = errorMessage(err)
    return
  }

  if (!selected) return
  const paths = Array.isArray(selected) ? selected : [selected]
  if (paths.length === 0) return

  importing.value = true
  try {
    const imported = await invoke('import_notes', { request: { paths } })
    await refresh_notes()
    const count = Array.isArray(imported) ? imported.length : 0
    status.value = `已加密导入 ${count} 篇笔记`
  } catch (err) {
    error.value = errorMessage(err)
  } finally {
    importing.value = false
  }
}

async function export_note() {
  if (exporting.value || saving.value) return

  error.value = ''
  status.value = ''

  if (!isTauri()) {
    error.value = '导出功能仅在桌面应用中可用'
    return
  }

  if (title.value.trim().length === 0) {
    error.value = '笔记标题不能为空'
    title_input.value?.focus()
    return
  }

  const safe_name =
    title.value
      .trim()
      .replace(/[\\/:*?"<>|]/g, '_')
      .slice(0, 80) || '笔记'

  let target = null
  try {
    target = await save({
      title: '导出笔记',
      defaultPath: `${safe_name}.md`,
      filters: [{ name: 'Markdown 笔记', extensions: ['md'] }],
    })
  } catch (err) {
    error.value = errorMessage(err)
    return
  }
  if (!target) return

  // 先保存当前编辑内容，再从加密笔记本中解密导出，确保导出的就是当前版本。
  if (!(await save_note())) return

  exporting.value = true
  try {
    await invoke('export_note', {
      request: {
        id: active_id.value,
        path: target,
      },
    })
    status.value = '已导出明文笔记，无需密码即可读取'
  } catch (err) {
    error.value = errorMessage(err)
  } finally {
    exporting.value = false
  }
}

// ---- Markdown 实时预览（先转义 HTML，再按块级/行内规则渲染） ----

const ESCAPE_MAP = {
  '&': '&amp;',
  '<': '&lt;',
  '>': '&gt;',
  '"': '&quot;',
  "'": '&#39;',
}

function escape_html(value) {
  return String(value).replace(/[&<>"']/g, (ch) => ESCAPE_MAP[ch])
}

function render_emphasis(text) {
  return text
    .replace(/\*\*([^*]+)\*\*/g, '<strong>$1</strong>')
    .replace(/__([^_]+)__/g, '<strong>$1</strong>')
    .replace(/~~([^~]+)~~/g, '<del>$1</del>')
    .replace(/(^|[^*])\*([^*\n]+)\*/g, '$1<em>$2</em>')
    .replace(/(^|[^_])_([^_\n]+)_/g, '$1<em>$2</em>')
}

function render_inline(raw) {
  const tokens = []
  const stash = (html) => {
    tokens.push(html)
    return `\u0000${tokens.length - 1}\u0000`
  }

  let out = escape_html(raw).replace(/`([^`]+)`/g, (_, code) =>
    stash(`<code>${code}</code>`)
  )

  out = out.replace(
    /\[([^\]]+)\]\((https?:\/\/[^\s)]+)\)/g,
    (_, label, url) =>
      stash(
        `<a href="${url}" target="_blank" rel="noopener noreferrer">${render_emphasis(label)}</a>`
      )
  )

  out = render_emphasis(out)
  return out.replace(/\u0000(\d+)\u0000/g, (_, index) => tokens[Number(index)])
}

function render_markdown(source) {
  const lines = String(source ?? '')
    .replace(/\u0000/g, '')
    .replace(/\r\n?/g, '\n')
    .split('\n')
  const html = []
  let paragraph = []
  let list = null

  const flush_paragraph = () => {
    if (paragraph.length === 0) return
    html.push(`<p>${paragraph.map(render_inline).join('<br>')}</p>`)
    paragraph = []
  }

  const close_list = () => {
    if (!list) return
    html.push(`</${list}>`)
    list = null
  }

  for (let i = 0; i < lines.length; i += 1) {
    const line = lines[i]

    if (/^```/.test(line)) {
      flush_paragraph()
      close_list()
      const code = []
      i += 1
      while (i < lines.length && !/^```/.test(lines[i])) {
        code.push(lines[i])
        i += 1
      }
      html.push(`<pre><code>${escape_html(code.join('\n'))}</code></pre>`)
      continue
    }

    if (line.trim() === '') {
      flush_paragraph()
      close_list()
      continue
    }

    if (/^\s*(---+|\*\*\*+|___+)\s*$/.test(line)) {
      flush_paragraph()
      close_list()
      html.push('<hr>')
      continue
    }

    const heading = line.match(/^(#{1,6})\s+(.*)$/)
    if (heading) {
      flush_paragraph()
      close_list()
      const level = heading[1].length
      html.push(`<h${level}>${render_inline(heading[2])}</h${level}>`)
      continue
    }

    const quote = line.match(/^>\s?(.*)$/)
    if (quote) {
      flush_paragraph()
      close_list()
      html.push(`<blockquote>${render_inline(quote[1])}</blockquote>`)
      continue
    }

    const ul_item = line.match(/^\s*[-*+]\s+(.*)$/)
    const ol_item = line.match(/^\s*\d+[.)]\s+(.*)$/)
    if (ul_item || ol_item) {
      flush_paragraph()
      const kind = ul_item ? 'ul' : 'ol'
      if (list !== kind) {
        close_list()
        html.push(`<${kind}>`)
        list = kind
      }
      html.push(`<li>${render_inline((ul_item || ol_item)[1])}</li>`)
      continue
    }

    paragraph.push(line)
  }

  flush_paragraph()
  close_list()
  return html.join('')
}

const rendered = computed(() => render_markdown(content.value))

onMounted(refresh_notes)
</script>

<template>
  <div class="notes">
    <aside class="notes__side">
      <input
        class="notes__search-input"
        type="search"
        placeholder="搜索笔记"
        v-model="search"
      >
      <button class="seal-button notes__new" type="button" @click="new_note">
        新建笔记
      </button>
      <button
        class="notes__secondary"
        type="button"
        :disabled="importing"
        @click="import_notes"
      >
        {{ importing ? '导入中…' : '导入笔记' }}
      </button>

      <ul class="notes__list">
        <li
          v-for="item in filtered_notes"
          :key="item.id"
          class="notes__item"
          :class="{ 'notes__item--active': item.id === active_id }"
        >
          <button
            class="notes__item-title"
            type="button"
            :title="item.title"
            @click="load_note(item)"
          >
            {{ item.title }}
          </button>
          <button
            class="notes__item-delete"
            type="button"
            title="删除笔记"
            :aria-label="`删除笔记 ${item.title}`"
            @click.stop="delete_note(item)"
          >
            <svg
              viewBox="0 0 24 24"
              fill="none"
              stroke="currentColor"
              stroke-width="1.6"
              stroke-linecap="round"
              stroke-linejoin="round"
              aria-hidden="true"
            >
              <path d="M4 7h16" />
              <path d="M9 7V5a1 1 0 0 1 1-1h4a1 1 0 0 1 1 1v2" />
              <path d="M6.5 7l.8 11.2a1 1 0 0 0 1 .8h7.4a1 1 0 0 0 1-.8L17.5 7" />
              <path d="M10 11v4.5M14 11v4.5" />
            </svg>
          </button>
        </li>
      </ul>

      <p v-if="loading" class="notes__empty">正在读取笔记…</p>
      <p v-else-if="filtered_notes.length === 0" class="notes__empty">
        {{ search.trim() ? '没有匹配的笔记' : '还没有笔记' }}
      </p>
    </aside>

    <section class="notes__main">
      <input
        ref="title_input"
        class="notes__title"
        type="text"
        placeholder="笔记标题"
        maxlength="200"
        v-model="title"
        @input="status = ''"
      >

      <div class="notes__toolbar">
        <span class="notes__status" :class="message_class" role="status">
          {{ message }}
        </span>
        <div class="notes__toolbar-actions">
          <button
            class="notes__secondary notes__export"
            type="button"
            :disabled="exporting || saving"
            @click="export_note"
          >
            {{ exporting ? '导出中…' : '导出' }}
          </button>
          <button
            class="seal-button notes__save"
            type="button"
            :disabled="saving"
            @click="save_note"
          >
            {{ saving ? '保存中…' : '保存' }}
          </button>
        </div>
      </div>

      <div class="notes__editor">
        <textarea
          class="notes__input"
          placeholder="用 Markdown 记录你的想法…"
          spellcheck="false"
          v-model="content"
          @input="status = ''"
          @keydown.ctrl.s.prevent="save_note"
          @keydown.meta.s.prevent="save_note"
        ></textarea>
        <article class="notes__preview" v-html="rendered"></article>
      </div>
    </section>
  </div>
</template>

<style scoped>
.notes {
  display: grid;
  grid-template-columns: minmax(220px, 280px) minmax(0, 1fr);
  gap: 28px;
  width: 100%;
  height: 100%;
  min-height: 400px;
  color: var(--ink);
  animation: notes-in 0.45s ease both;
}

@keyframes notes-in {
  from {
    opacity: 0;
    transform: translateY(8px);
  }

  to {
    opacity: 1;
    transform: none;
  }
}

.notes__side {
  display: flex;
  flex-direction: column;
  gap: 12px;
  min-height: 0;
  min-width: 0;
}

.notes__search-input {
  width: 100%;
  padding: 8px 12px;
  font-family: inherit;
  font-size: 15px;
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

.notes__search-input::placeholder {
  color: var(--ink-faint);
}

@media (hover: hover) and (pointer: fine) {
  .notes__search-input:hover {
    border-color: rgba(42, 41, 36, 0.42);
  }
}

.notes__search-input:focus {
  background: rgba(255, 253, 246, 0.85);
  border-color: var(--seal);
  box-shadow: 0 0 0 3px rgba(168, 52, 42, 0.12);
}

.notes__new {
  width: 100%;
}

.notes__secondary {
  width: 100%;
  padding: 8px 20px;
  font-family: inherit;
  font-size: 14px;
  letter-spacing: 0.16em;
  text-indent: 0.16em;
  color: var(--ink-soft);
  background: rgba(255, 253, 246, 0.4);
  border: 1px solid var(--rule-strong);
  border-radius: 12px;
  cursor: pointer;
  transition:
    color 0.16s ease,
    border-color 0.16s ease,
    background-color 0.16s ease,
    transform 0.12s ease;
}

@media (hover: hover) and (pointer: fine) {
  .notes__secondary:hover {
    color: var(--seal);
    background: rgba(255, 253, 246, 0.72);
    border-color: rgba(168, 52, 42, 0.45);
  }
}

.notes__secondary:active {
  transform: translateY(1px);
}

.notes__secondary:disabled {
  opacity: 0.6;
  cursor: not-allowed;
}

.notes__secondary:focus-visible {
  outline: 2px solid var(--seal);
  outline-offset: 2px;
}

.notes__list {
  flex: 1;
  min-height: 0;
  margin: 0;
  padding: 2px 2px 2px 0;
  list-style: none;
  overflow-y: auto;
}

.notes__list::-webkit-scrollbar,
.notes__input::-webkit-scrollbar,
.notes__preview::-webkit-scrollbar {
  width: 8px;
}

.notes__list::-webkit-scrollbar-track,
.notes__input::-webkit-scrollbar-track,
.notes__preview::-webkit-scrollbar-track {
  background: transparent;
}

.notes__list::-webkit-scrollbar-thumb,
.notes__input::-webkit-scrollbar-thumb,
.notes__preview::-webkit-scrollbar-thumb {
  background: rgba(112, 98, 74, 0.26);
  background-clip: content-box;
  border: 2px solid transparent;
  border-radius: 999px;
}

.notes__item {
  display: flex;
  align-items: center;
  gap: 4px;
  margin-bottom: 4px;
  padding: 2px 4px 2px 2px;
  border-left: 3px solid transparent;
  border-radius: 9px;
  transition:
    background-color 0.16s ease,
    border-color 0.16s ease;
}

@media (hover: hover) and (pointer: fine) {
  .notes__item:hover {
    background: rgba(255, 253, 246, 0.5);
  }
}

.notes__item--active {
  background: rgba(168, 52, 42, 0.08);
  border-left-color: var(--seal);
}

.notes__item-title {
  flex: 1;
  min-width: 0;
  padding: 7px 8px;
  font-family: inherit;
  font-size: 15px;
  line-height: 1.5;
  text-align: left;
  color: var(--ink);
  background: transparent;
  border: 0;
  border-radius: 6px;
  cursor: pointer;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.notes__item-title:focus-visible,
.notes__item-delete:focus-visible,
.notes__search-input:focus-visible {
  outline: 2px solid var(--seal);
  outline-offset: 2px;
}

.notes__item-delete {
  display: grid;
  flex: none;
  place-items: center;
  width: 28px;
  height: 28px;
  padding: 0;
  color: var(--ink-faint);
  background: transparent;
  border: 0;
  border-radius: 7px;
  cursor: pointer;
  opacity: 0.55;
  transition:
    color 0.16s ease,
    background-color 0.16s ease,
    opacity 0.16s ease;
}

@media (hover: hover) and (pointer: fine) {
  .notes__item:hover .notes__item-delete {
    opacity: 1;
  }

  .notes__item-delete:hover {
    color: var(--seal);
    background: rgba(168, 52, 42, 0.1);
  }
}

.notes__item--active .notes__item-delete {
  opacity: 1;
}

.notes__item-delete svg {
  display: block;
  width: 16px;
  height: 16px;
}

.notes__empty {
  margin: 8px 0 0;
  font-size: 13px;
  letter-spacing: 0.06em;
  color: var(--ink-faint);
  text-align: center;
}

.notes__main {
  display: flex;
  flex-direction: column;
  gap: 10px;
  min-width: 0;
  min-height: 0;
}

.notes__title {
  width: 100%;
  padding: 4px 2px 6px;
  font-family: inherit;
  font-size: 26px;
  font-weight: 600;
  letter-spacing: 0.08em;
  line-height: 1.4;
  color: var(--ink);
  background: transparent;
  border: 0;
  border-bottom: 1px solid var(--rule);
  outline: none;
  transition: border-color 0.18s ease;
}

.notes__title::placeholder {
  color: var(--ink-faint);
  font-weight: 400;
}

.notes__title:focus {
  border-bottom-color: var(--seal);
}

.notes__toolbar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  min-height: 38px;
}

.notes__status {
  min-width: 0;
  font-size: 13px;
  letter-spacing: 0.06em;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.notes__status--error {
  color: var(--seal);
}

.notes__status--success {
  color: #476a4d;
}

.notes__editor {
  display: grid;
  flex: 1;
  grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);
  gap: 18px;
  min-height: 240px;
}

.notes__input,
.notes__preview {
  min-height: 0;
  padding: 14px 16px;
  overflow-y: auto;
  background: rgba(255, 253, 246, 0.45);
  border: 1px solid var(--rule);
  border-radius: 12px;
}

.notes__input {
  width: 100%;
  resize: none;
  font-family: "SFMono-Regular", "Cascadia Code", "Consolas", "Noto Sans Mono CJK SC",
    "Noto Sans Mono", "Droid Sans Mono", monospace;
  font-size: 14.5px;
  line-height: 1.8;
  color: var(--ink);
  outline: none;
  transition:
    border-color 0.18s ease,
    background-color 0.18s ease,
    box-shadow 0.18s ease;
}

.notes__input::placeholder {
  color: var(--ink-faint);
}

.notes__input:focus {
  background: rgba(255, 253, 246, 0.8);
  border-color: var(--seal);
  box-shadow: 0 0 0 3px rgba(168, 52, 42, 0.1);
}

.notes__preview {
  line-height: 1.8;
  word-break: break-word;
  overflow-wrap: anywhere;
}

.notes__preview :deep(> :first-child) {
  margin-top: 0;
}

.notes__preview :deep(> :last-child) {
  margin-bottom: 0;
}

.notes__preview :deep(p) {
  margin: 0 0 10px;
}

.notes__preview :deep(h1),
.notes__preview :deep(h2),
.notes__preview :deep(h3),
.notes__preview :deep(h4),
.notes__preview :deep(h5),
.notes__preview :deep(h6) {
  margin: 18px 0 10px;
  font-weight: 600;
  letter-spacing: 0.08em;
  line-height: 1.5;
  color: var(--ink);
}

.notes__preview :deep(h1) {
  padding-bottom: 6px;
  font-size: 23px;
  border-bottom: 1px solid var(--rule);
}

.notes__preview :deep(h2) {
  font-size: 20px;
}

.notes__preview :deep(h3) {
  font-size: 18px;
}

.notes__preview :deep(h4),
.notes__preview :deep(h5),
.notes__preview :deep(h6) {
  font-size: 16px;
}

.notes__preview :deep(a) {
  color: var(--seal);
  text-decoration: underline;
  text-underline-offset: 3px;
}

.notes__preview :deep(strong) {
  font-weight: 600;
}

.notes__preview :deep(em) {
  font-style: italic;
}

.notes__preview :deep(del) {
  color: var(--ink-faint);
}

.notes__preview :deep(code) {
  padding: 1px 6px;
  font-family: "SFMono-Regular", "Cascadia Code", "Consolas", "Noto Sans Mono CJK SC",
    "Noto Sans Mono", "Droid Sans Mono", monospace;
  font-size: 0.88em;
  background: var(--paper-shade);
  border: 1px solid var(--rule);
  border-radius: 5px;
}

.notes__preview :deep(pre) {
  margin: 0 0 12px;
  padding: 12px 14px;
  overflow-x: auto;
  background: rgba(42, 41, 36, 0.06);
  border: 1px solid var(--rule);
  border-radius: 9px;
}

.notes__preview :deep(pre code) {
  padding: 0;
  font-size: 13.5px;
  line-height: 1.7;
  background: transparent;
  border: 0;
  white-space: pre;
}

.notes__preview :deep(blockquote) {
  margin: 0 0 12px;
  padding: 4px 14px;
  color: var(--ink-soft);
  background: rgba(255, 253, 246, 0.35);
  border-left: 3px solid rgba(168, 52, 42, 0.45);
}

.notes__preview :deep(ul),
.notes__preview :deep(ol) {
  margin: 0 0 12px;
  padding-left: 1.4em;
}

.notes__preview :deep(li) {
  margin: 2px 0;
}

.notes__preview :deep(hr) {
  margin: 16px 0;
  border: 0;
  border-top: 1px dashed var(--rule-strong);
}

/* 印章式按钮 */
.seal-button {
  padding: 9px 26px;
  font-family: inherit;
  font-size: 15px;
  letter-spacing: 0.22em;
  text-indent: 0.22em;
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

.notes__toolbar-actions {
  display: flex;
  flex: none;
  align-items: center;
  gap: 10px;
}

.notes__save {
  flex: none;
}

.notes__export {
  width: auto;
  padding: 9px 20px;
  font-size: 15px;
}

@media (max-width: 1100px) {
  .notes {
    grid-template-columns: minmax(180px, 220px) minmax(0, 1fr);
    gap: 20px;
    height: auto;
    min-height: 0;
  }

  .notes__side {
    min-height: auto;
  }

  .notes__list {
    flex: none;
    max-height: 50vh;
  }

  .notes__editor {
    flex: none;
    grid-template-columns: 1fr;
    min-height: 0;
  }

  .notes__input {
    min-height: 260px;
  }

  .notes__preview {
    min-height: 180px;
  }
}

@media (max-width: 760px) {
  .notes {
    grid-template-columns: 1fr;
    gap: 16px;
  }

  .notes__list {
    max-height: 30vh;
  }

  .notes__title {
    font-size: 21px;
  }
}

@media (max-width: 560px) {
  .notes__input {
    min-height: 200px;
  }

  .notes__preview {
    min-height: 140px;
  }
}

/* Android / 触屏设备：增大触控目标与输入字号，避免输入时页面缩放 */
@media (pointer: coarse) {
  .notes__search-input,
  .notes__input {
    font-size: 16px;
  }

  .notes__item-title {
    padding: 10px 8px;
  }

  .notes__item-delete {
    width: 38px;
    height: 38px;
    opacity: 0.8;
  }

  .seal-button,
  .notes__secondary {
    min-height: 48px;
  }
}
</style>
