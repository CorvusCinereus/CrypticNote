// CrypticNote - 本地优先的加密笔记本
// Copyright (C) 2026 CorvusCinereus
//
// This file is part of CrypticNote.
//
// CrypticNote is free software: you can redistribute it and/or modify
// it under the terms of the GNU General Public License as published by
// the Free Software Foundation, version 3 of the License.
//
// CrypticNote is distributed in the hope that it will be useful,
// but WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
// GNU General Public License for more details.
//
// You should have received a copy of the GNU General Public License
// along with CrypticNote.  If not, see <https://www.gnu.org/licenses/>.

import { onBeforeUnmount, onMounted, ref } from "vue";
import { isTauri } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";

export const appWindow = isTauri() ? getCurrentWindow() : null;

// 单窗口应用：状态放在模块级，供标题栏与外壳共用。
const maximized = ref(false);
const focused = ref(true);

export async function syncMaximized() {
  if (!appWindow) return;

  try {
    maximized.value = await appWindow.isMaximized();
  } catch {
    // Ignore: the window may be closing.
  }
}

export function useWindowState() {
  let unlistenResized = null;
  let unlistenFocus = null;

  onMounted(async () => {
    if (!appWindow) return;

    await syncMaximized();

    try {
      focused.value = await appWindow.isFocused();
    } catch {
      // Ignore: keep the default focused state.
    }

    unlistenResized = await appWindow.onResized(syncMaximized);
    unlistenFocus = await appWindow.onFocusChanged(({ payload }) => {
      focused.value = payload;
    });
  });

  onBeforeUnmount(() => {
    unlistenResized?.();
    unlistenFocus?.();
  });

  return { appWindow, maximized, focused, syncMaximized };
}
