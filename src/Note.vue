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

function note_number(item) {
  const index = notes.value.findIndex((note) => note.id === item.id)
  return String((index < 0 ? 0 : index) + 1).padStart(3, '0')
}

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
    <aside class="notes__side" aria-label="笔记列表">
      <header class="notes__side-head">
        <h1 class="ef-pair notes__side-title">
          <span class="ef-eyebrow slash">Notes</span>
          <span>笔记</span>
        </h1>
        <span class="ef-field notes__count">{{ filtered_notes.length }} / {{ notes.length }} 篇</span>
      </header>

      <label class="ef-search notes__search">
        <input
          type="search"
          placeholder="搜索标题"
          aria-label="搜索笔记"
          v-model="search"
        >
      </label>

      <div class="notes__side-actions">
        <button class="ef-btn go notes__new" type="button" @click="new_note">
          新建笔记
        </button>
        <button
          class="ef-btn notes__import"
          type="button"
          :disabled="importing"
          :aria-busy="importing ? 'true' : 'false'"
          @click="import_notes"
        >
          {{ importing ? '导入中…' : '导入笔记' }}
        </button>
      </div>

      <ul class="notes__list">
        <li
          v-for="item in filtered_notes"
          :key="item.id"
          class="notes__item"
          :class="{ 'is-active': item.id === active_id }"
        >
          <button
            class="notes__item-open"
            type="button"
            :title="item.title"
            :aria-current="item.id === active_id ? 'true' : undefined"
            @click="load_note(item)"
          >
            <span class="ef-tag" :class="{ 'is-current': item.id === active_id }">
              No.{{ note_number(item) }}
            </span>
            <span class="notes__item-title">{{ item.title }}</span>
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
              stroke-linecap="square"
              stroke-linejoin="miter"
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

      <div v-if="loading" class="notes__empty notes__empty--loading" role="status">
        <p>正在读取笔记…</p>
        <div class="ef-progress is-unknown" role="progressbar" aria-label="正在读取笔记">
          <span class="ef-eyebrow slash">Loading</span>
          <span class="ef-field">请稍候</span>
          <i></i>
        </div>
      </div>
      <p v-else-if="filtered_notes.length === 0" class="notes__empty">
        {{
          search.trim()
            ? '没有匹配的笔记，换个关键词再试试。'
            : '还没有笔记。新建或导入的笔记会加密保存在本机，列在这里。'
        }}
      </p>
    </aside>

    <section class="notes__main" aria-label="编辑笔记">
      <header class="notes__head">
        <input
          ref="title_input"
          class="notes__title"
          type="text"
          placeholder="笔记标题"
          aria-label="笔记标题"
          maxlength="200"
          v-model="title"
          @input="status = ''"
        >

        <div class="notes__toolbar">
          <div class="notes__meta">
            <p
              v-if="error"
              class="ef-notice ef-in-wipe notes__notice"
              role="alert"
              data-flag="注意"
            >
              {{ error }}
            </p>
            <p v-else-if="status" class="notes__status" role="status">
              <span class="ef-state">{{ status }}</span>
            </p>
            <ul v-else class="ef-facts ef-field notes__facts" aria-label="当前笔记统计">
              <li>{{ notes.length }} 篇</li>
              <li>{{ content.length }} 字</li>
            </ul>
          </div>

          <div class="notes__toolbar-actions">
            <button
              class="ef-btn notes__export"
              type="button"
              :disabled="exporting || saving"
              :aria-busy="exporting ? 'true' : 'false'"
              @click="export_note"
            >
              {{ exporting ? '导出中…' : '导出' }}
            </button>
            <button
              class="ef-btn go notes__save"
              type="button"
              :disabled="saving"
              :aria-busy="saving ? 'true' : 'false'"
              @click="save_note"
            >
              {{ saving ? '保存中…' : '保存' }}
            </button>
          </div>
        </div>
      </header>

      <div class="notes__editor">
        <label class="notes__pane notes__pane--input">
          <span class="ef-eyebrow slash notes__pane-label">Markdown</span>
          <textarea
            class="notes__input"
            placeholder="用 Markdown 记录你的想法…"
            aria-label="Markdown 正文"
            spellcheck="false"
            v-model="content"
            @input="status = ''"
            @keydown.ctrl.s.prevent="save_note"
            @keydown.meta.s.prevent="save_note"
          ></textarea>
        </label>

        <div class="notes__pane notes__pane--preview">
          <span class="ef-eyebrow slash notes__pane-label">Preview</span>
          <article class="notes__preview ef-prose" aria-label="预览" v-html="rendered"></article>
        </div>
      </div>
    </section>
  </div>
</template>

<style scoped>
.notes {
  display: grid;
  grid-template-columns: minmax(220px, 280px) minmax(0, 1fr);
  width: 100%;
  height: 100%;
  min-height: 400px;
  color: var(--ef-ink);
}

.notes__side {
  display: flex;
  flex-direction: column;
  gap: 0.75rem;
  min-width: 0;
  min-height: 0;
  padding-right: 1.25rem;
  border-right: 1px solid var(--ef-rule);
}

.notes__main {
  display: flex;
  flex-direction: column;
  gap: 0.75rem;
  min-width: 0;
  min-height: 0;
  padding-left: 1.25rem;
}

.notes__side-head {
  display: flex;
  align-items: baseline;
  justify-content: space-between;
  gap: 0.5rem;
}

.notes__side-title {
  display: flex;
  margin: 0;
}

.notes__side-title > :last-child {
  font-size: 1.375rem;
}

.notes__count {
  white-space: nowrap;
}

.notes__search {
  width: 100%;
}

.notes__search input::placeholder {
  color: var(--ef-ink-2);
  opacity: 0.7;
}

.notes__side-actions {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 0.5rem;
}

.notes__side-actions .ef-btn {
  justify-content: center;
  width: 100%;
  min-height: 40px;
  padding: 0.45rem calc(0.65rem + 0.5rem * var(--ef-cut-k)) 0.45rem 0.65rem;
  font-size: 0.85rem;
}

.notes__list {
  flex: 1;
  min-height: 0;
  margin: 0;
  padding: 0;
  overflow-x: hidden;
  overflow-y: auto;
  list-style: none;
  border-top: 1px solid var(--ef-rule);
  scrollbar-width: thin;
  scrollbar-color: var(--ef-rule) transparent;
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
  background: var(--ef-rule);
  background-clip: content-box;
  border: 2px solid transparent;
}

.notes__item {
  position: relative;
  display: flex;
  align-items: center;
  gap: 0.2rem;
  border-bottom: 1px solid var(--ef-rule);
  transition: background-color 0.15s ease;
}

.notes__item::before {
  content: '';
  position: absolute;
  inset: 0 auto 0 0;
  width: 4px;
  background: var(--ef-trace);
  transform: scaleY(0);
  transform-origin: top;
  transition: transform 0.2s var(--ef-snap);
}

.notes__item.is-active,
.notes__item:focus-within {
  background: var(--ef-paper);
}

.notes__item.is-active::before,
.notes__item:focus-within::before {
  transform: none;
}

.notes__item-open {
  display: flex;
  flex: 1;
  align-items: center;
  gap: 0.55rem;
  min-width: 0;
  min-height: 40px;
  padding: 0.55rem 0.35rem 0.55rem 0.65rem;
  font-family: var(--ef-font-ui);
  font-size: var(--ef-t-ui);
  font-weight: 500;
  line-height: 1.45;
  text-align: left;
  color: var(--ef-ink);
  background: transparent;
  border: 0;
  border-radius: 0;
  cursor: pointer;
  transition: transform 0.25s var(--ef-snap);
}

.notes__item-open:focus-visible {
  outline-offset: -2px;
}

.notes__item-open .ef-tag {
  flex: none;
}

.notes__item-title {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.notes__item.is-active .notes__item-title {
  font-weight: 700;
}

.notes__item-delete {
  display: grid;
  flex: none;
  place-items: center;
  width: 32px;
  height: 32px;
  padding: 0;
  color: var(--ef-ink-2);
  background: transparent;
  border: 0;
  border-radius: 0;
  cursor: pointer;
  opacity: 0.65;
  transition:
    color 0.15s ease,
    background-color 0.15s ease,
    opacity 0.15s ease;
}

.notes__item:focus-within .notes__item-delete,
.notes__item.is-active .notes__item-delete {
  opacity: 1;
}

.notes__item-delete:focus-visible {
  color: var(--ef-danger);
  outline-color: var(--ef-danger);
  outline-offset: -2px;
  opacity: 1;
}

.notes__item-delete svg {
  display: block;
  width: 16px;
  height: 16px;
}

@media (hover: hover) and (pointer: fine) {
  .notes__item:hover {
    background: var(--ef-paper);
  }

  .notes__item:hover::before {
    transform: none;
  }

  .notes__item:hover .notes__item-open {
    transform: translateX(6px);
  }

  .notes__item:hover .notes__item-delete {
    opacity: 1;
  }

  .notes__item-delete:hover {
    color: var(--ef-danger);
    background: var(--ef-chip);
  }
}

.notes__empty {
  margin: 0.4rem 0 0;
  font-size: 0.8125rem;
  line-height: 1.7;
  color: var(--ef-ink-2);
}

.notes__empty p {
  margin: 0 0 0.5rem;
}

.notes__empty .ef-progress {
  gap: 0.25rem 0.5rem;
}

.notes__head {
  display: flex;
  flex-direction: column;
  gap: 0.5rem;
}

.notes__title {
  width: 100%;
  padding: 0.15rem 0 0.45rem;
  font-family: var(--ef-font-ui);
  font-size: clamp(1.5rem, 3vw, 2rem);
  font-weight: 800;
  line-height: 1.2;
  letter-spacing: 0;
  color: var(--ef-ink);
  background: transparent;
  border: 0;
  border-bottom: 1px solid var(--ef-ink);
  border-radius: 0;
  outline: none;
}

.notes__title::placeholder {
  color: var(--ef-ink-2);
  opacity: 0.55;
}

.notes__title:focus-visible {
  outline: 2px solid var(--ef-trace);
  outline-offset: 2px;
}

.notes__toolbar {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 0.5rem 0.75rem;
  min-height: 40px;
}

.notes__meta {
  display: flex;
  flex: 1;
  align-items: center;
  min-width: 0;
}

.notes__facts {
  margin: 0;
}

.notes__notice {
  margin: 0;
  padding: 0.35rem 0.6rem;
  font-size: 0.8125rem;
  line-height: 1.55;
}

.notes__status {
  margin: 0;
  min-width: 0;
  font-size: 0.8125rem;
  line-height: 1.55;
}

.notes__status .ef-state {
  font-size: 0.75rem;
  line-height: 1.55;
  white-space: normal;
}

.notes__toolbar-actions {
  display: flex;
  flex: none;
  flex-wrap: wrap;
  align-items: center;
  gap: 0.5rem;
  margin-left: auto;
}

.notes__toolbar-actions .ef-btn {
  justify-content: center;
  min-height: 38px;
  padding: 0.4rem calc(1.05rem + 0.5rem * var(--ef-cut-k)) 0.4rem 0.85rem;
  font-size: 0.875rem;
}

.notes__editor {
  display: grid;
  flex: 1;
  grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);
  gap: 1rem;
  min-height: 240px;
}

.notes__pane {
  display: flex;
  flex-direction: column;
  min-width: 0;
  min-height: 0;
  padding: 0.75rem 0.9rem 0.9rem;
  background: var(--ef-panel);
  border: 1px solid var(--ef-rule);
}

.notes__pane-label {
  display: block;
  flex: none;
  margin-bottom: 0.45rem;
  color: var(--ef-ink-2);
}

.notes__pane--input:focus-within {
  border-color: var(--ef-ink);
  outline: 2px solid var(--ef-trace);
  outline-offset: -1px;
}

.notes__input {
  flex: 1;
  width: 100%;
  min-height: 0;
  padding: 0;
  resize: none;
  font-family: var(--ef-font-mono);
  font-size: 0.9rem;
  line-height: 1.75;
  color: var(--ef-ink);
  background: transparent;
  border: 0;
  border-radius: 0;
  outline: none;
  scrollbar-width: thin;
  scrollbar-color: var(--ef-rule) transparent;
}

.notes__input::placeholder {
  color: var(--ef-ink-2);
  opacity: 0.7;
}

.notes__preview {
  flex: 1;
  min-height: 0;
  max-width: none;
  overflow-y: auto;
  font-family: var(--ef-font-text);
  font-size: var(--ef-t-body);
  font-weight: 400;
  line-height: 1.85;
  word-break: break-word;
  overflow-wrap: anywhere;
  scrollbar-width: thin;
  scrollbar-color: var(--ef-rule) transparent;
}

.notes__preview :deep(> :first-child) {
  margin-top: 0;
}

.notes__preview :deep(> :last-child) {
  margin-bottom: 0;
}

.notes__preview :deep(p) {
  margin: 0 0 0.85em;
}

.notes__preview :deep(h1),
.notes__preview :deep(h2),
.notes__preview :deep(h3),
.notes__preview :deep(h4),
.notes__preview :deep(h5),
.notes__preview :deep(h6) {
  margin: 1.4em 0 0.55em;
  font-family: var(--ef-font-ui);
  font-weight: 700;
  line-height: 1.35;
  color: var(--ef-ink);
}

.notes__preview :deep(h1) {
  padding-bottom: 0.4em;
  font-size: 1.5rem;
  border-bottom: 1px solid var(--ef-rule);
}

.notes__preview :deep(h2) {
  margin-top: 1.5em;
  padding-top: 0.8em;
  font-size: 1.25rem;
  border-top: 1px solid var(--ef-rule);
}

.notes__preview :deep(h3) {
  font-size: 1.075rem;
}

.notes__preview :deep(h4),
.notes__preview :deep(h5),
.notes__preview :deep(h6) {
  font-size: 1rem;
}

.notes__preview :deep(a) {
  color: var(--ef-ink);
  text-decoration: underline;
  text-decoration-color: var(--ef-signal);
  text-decoration-thickness: 0.4em;
  text-underline-offset: -0.18em;
  text-decoration-skip-ink: none;
}

:global(:root[data-theme='dark']) .notes__preview :deep(a) {
  text-decoration-thickness: 1.5px;
  text-underline-offset: 0.25em;
}

@media (prefers-color-scheme: dark) {
  :global(:root:not([data-theme])) .notes__preview :deep(a) {
    text-decoration-thickness: 1.5px;
    text-underline-offset: 0.25em;
  }
}

.notes__preview :deep(strong) {
  font-weight: 700;
}

.notes__preview :deep(em) {
  font-style: italic;
}

.notes__preview :deep(del) {
  color: var(--ef-ink-2);
}

.notes__preview :deep(code) {
  padding: 0.1em 0.35em;
  font-family: var(--ef-font-mono);
  font-size: 0.86em;
  background: var(--ef-paper);
  border: 1px solid var(--ef-rule);
  border-radius: 0;
}

.notes__preview :deep(pre) {
  margin: 0 0 1em;
  padding: 0.8rem 1rem;
  overflow-x: auto;
  background: var(--ef-paper);
  border: 1px solid var(--ef-rule);
  border-radius: 0;
}

.notes__preview :deep(pre code) {
  padding: 0;
  font-size: 0.85rem;
  line-height: 1.7;
  background: transparent;
  border: 0;
  white-space: pre;
}

.notes__preview :deep(blockquote) {
  margin: 1em 0;
  padding: 0.1em 0 0.1em 1rem;
  color: var(--ef-ink-2);
  border-left: 3px solid var(--ef-ink);
}

.notes__preview :deep(ul),
.notes__preview :deep(ol) {
  margin: 0 0 0.9em;
  padding-left: 1.4em;
}

.notes__preview :deep(li) {
  margin: 0.15em 0;
}

.notes__preview :deep(hr) {
  margin: 1.35rem 0;
  border: 0;
  border-top: 1px solid var(--ef-rule);
}

@media (max-width: 1100px) {
  .notes {
    grid-template-columns: minmax(180px, 220px) minmax(0, 1fr);
    height: auto;
    min-height: 0;
  }

  .notes__side {
    min-height: auto;
  }

  .notes__list {
    flex: none;
    max-height: 48vh;
  }

  .notes__editor {
    flex: none;
    grid-template-columns: minmax(0, 1fr);
    min-height: 0;
  }

  .notes__input {
    min-height: 220px;
  }

  .notes__preview {
    min-height: 180px;
    max-height: 40vh;
  }
}

@media (max-width: 760px) {
  .notes {
    grid-template-columns: minmax(0, 1fr);
    gap: 1.1rem;
  }

  .notes__side {
    padding-right: 0;
    padding-bottom: 1rem;
    border-right: 0;
    border-bottom: 1px solid var(--ef-rule);
  }

  .notes__main {
    padding-left: 0;
  }

  .notes__list {
    max-height: 30vh;
  }

  .notes__title {
    font-size: 1.4rem;
  }
}

@media (max-width: 560px) {
  .notes__pane {
    padding: 0.65rem 0.75rem 0.75rem;
  }

  .notes__input {
    min-height: 180px;
  }

  .notes__preview {
    min-height: 140px;
  }
}

@media (pointer: coarse) {
  .notes__item-open {
    min-height: 44px;
  }

  .notes__item-delete {
    width: 44px;
    height: 44px;
    opacity: 0.85;
  }

  .notes__item:active::before {
    transform: none;
  }

  .notes__item:active .notes__item-open {
    transform: translateX(6px);
  }

  .notes__side-actions .ef-btn,
  .notes__toolbar-actions .ef-btn {
    min-height: 48px;
  }
}
</style>
