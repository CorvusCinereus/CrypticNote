# CrypticNote

CrypticNote 是一个基于 Tauri 2 与 Vue 3 构建的本地加密笔记本桌面应用：主密码与三个安全问题共同保护同一把随机数据密钥，笔记标题和正文均在写入磁盘前加密，界面采用终末地工业风格（浅色与深色两套主题）。

## 功能特性

- **本地加密存储**：笔记标题与正文使用 AES-256-GCM 加密，密文与认证信息写入本地 `vault.json`，磁盘上不保存笔记明文。
- **主密码解锁**：主密码通过 Argon2id（内存 19 MiB、2 次迭代，OWASP 推荐的最低参数）派生密钥包装数据密钥；主密码本身不会被保存。
- **安全问题找回密码**：创建笔记本时需设置恰好 3 个安全问题。答案经规范化（折叠空白、忽略大小写）后分别用 Argon2id 加盐哈希保存；重置密码时会重新验证全部答案，并用新主密码与新安全问题重新包装同一把数据密钥，已保存的笔记不会丢失。
- **Markdown 笔记**：支持标题、段落、列表、引用、代码块、行内代码、链接、粗体、斜体、删除线与分割线的编辑和实时预览。
- **笔记管理**：支持新建、编辑、删除笔记与标题搜索；快捷键 `Ctrl/Cmd + S` 保存。
- **导入与导出**：可将笔记导出为无需密码即可阅读的明文 Markdown 文件；导入的 Markdown / 文本笔记会用当前解锁笔记本的数据密钥加密后存入 `vault.json`，之后只能通过 CrypticNote 解锁阅读。
- **终末地工业风格界面**：提供纸白浅色与墨黑暗色两套完整主题，默认跟随系统，可通过标题栏“深浅色”按钮手动切换并记住选择。无边框透明窗口搭配自绘深色命令栏、切角按钮与黄黑强调色；界面字体（Saira 与 Noto Sans SC）随应用自托管，离线也能正常显示。
- **中文界面**：界面文案与错误提示均为中文。
- **触屏适配**：在触屏设备上隐藏桌面窗口控制按钮，常用操作保持至少 44–48px 的点击区域。

## 技术栈

- [Tauri 2](https://tauri.app/)（Rust 后端）
- [Vue 3](https://vuejs.org/) + [Vite](https://vite.dev/)（前端）
- 终末地风格样式与动效（`src/assets/endfield.css`、`fx.js`、`contours/`）
- [Saira](https://fonts.google.com/specimen/Saira) 与 [Noto Sans SC](https://fonts.google.com/noto/specimen/Noto+Sans+SC) 可变字体（通过 `@fontsource-variable/saira`、`@fontsource-variable/noto-sans-sc` 自托管）
- `argon2`、`aes-gcm`、`zeroize`、`rand`、`base64`、`serde` 等 Rust crate

## 环境要求

- [Bun](https://bun.sh/)
- [Rust](https://www.rust-lang.org/tools/install)（使用 edition 2024，建议安装较新的稳定版工具链）
- 对应平台的 [Tauri 2 系统依赖](https://tauri.app/start/prerequisites/)（Linux 需安装 WebKitGTK 等开发包；Windows 需 WebView2；macOS 需 Xcode Command Line Tools）

## 快速开始

安装前端依赖：

```bash
bun install
```

启动完整桌面应用（Vite 开发服务器 + Rust 后端）：

```bash
bun run tauri dev
```

仅启动浏览器前端（非 Tauri 环境无法调用后端命令，仅供界面调试）：

```bash
bun run dev
```

构建发行版安装包：

```bash
bun run tauri build
```

仅构建前端静态资源到 `dist/`：

```bash
bun run build
```

## 测试

Rust 单元测试位于 `src-tauri/src/vault.rs`，在 `src-tauri/` 目录下运行：

```bash
cd src-tauri
cargo test
```

运行单个测试（将 `<name>` 替换为测试函数名）：

```bash
cargo test <name>
```

## 数据与安全说明

- 加密笔记本保存在 Tauri 的应用数据目录下的 `vault.json` 中（Linux 通常为 `~/.local/share/com.corvuscinereus.crypticnote/vault.json`，其他平台路径由 Tauri 决定）。
- 写入采用临时文件 + 权限 `0600`（Unix）+ `fsync` + 原子重命名的方式，降低数据损坏与权限泄露风险。
- 主密码不会被存储；忘记主密码时只能通过预先设置的安全问题答案恢复。请务必妥善保管主密码与安全问题答案。
- 安全问题的问题文本以明文保存（找回密码时需要在解锁前展示），答案仅保存 Argon2id 哈希。
- 敏感内存缓冲区使用 `zeroize` / `Zeroizing` 在使用后清除。
- 兼容旧版 v1 加密笔记本：v1 文件仍可解锁；但 v1 没有恢复密钥包装，重置密码后会被重建为新的空 v2 笔记本。

## 项目结构

```text
.
├── index.html                 # Vite 页面入口（终末地变体属性、主题预设与字体色值）
├── package.json               # 前端依赖与脚本
├── vite.config.js             # Vite 配置（固定端口 1420，适配 Tauri）
├── public/
│   ├── icon.svg               # 应用图标（切角方块 + 黄色挂锁）
│   └── licenses/              # 自托管字体许可证（Saira-OFL.txt、NotoSansSC-OFL.txt）
├── src/                       # Vue 3 前端
│   ├── main.js                # 前端入口（引入字体与终末地样式）
│   ├── App.vue                # 页面切换与全局布局
│   ├── Title.vue              # 自定义无边框命令栏（深浅色切换与窗口控制）
│   ├── Login.vue              # 解锁页
│   ├── New.vue                # 创建笔记本 / 重置主密码页
│   ├── Forget.vue             # 安全问题找回密码页
│   ├── Note.vue               # 笔记列表、编辑与 Markdown 预览
│   ├── useWindowState.js      # 窗口状态与标题栏控制
│   └── assets/
│       ├── endfield.css       # 终末地风格 token、部件与动效
│       ├── fx.js              # 主题切换等轻量交互脚本
│       └── contours/          # 等高线背景纹理
└── src-tauri/                 # Tauri / Rust 后端
    ├── src/lib.rs             # 注册 Tauri 命令与插件
    ├── src/main.rs            # 桌面应用入口
    ├── src/vault.rs           # 加密笔记本、密码、安全问题与笔记逻辑及测试
    ├── capabilities/default.json # 窗口与插件权限
    ├── tauri.conf.json        # Tauri 配置
    └── Cargo.toml             # Rust 依赖与包信息
```

## 许可证

Copyright (C) 2026 CorvusCinereus

本项目采用 **GNU General Public License v3.0 only（GPL-3.0-only）** 授权。完整许可证文本见项目根目录的 [LICENSE](LICENSE) 文件，也可访问 <https://www.gnu.org/licenses/gpl-3.0.html> 查看。

CrypticNote 是自由软件：你可以依据自由软件基金会发布的 GNU 通用公共许可证第 3 版条款重新分发和/或修改它（不包含任何“或任何更高版本”的授权）。本程序按“原样”提供，不附带任何明示或默示的担保，包括但不限于对适销性或特定用途适用性的默示担保。详情请参阅 GNU 通用公共许可证。

This program is free software: you can redistribute it and/or modify it under the terms of the GNU General Public License as published by the Free Software Foundation, version 3 of the License only. This program is distributed in the hope that it will be useful, but WITHOUT ANY WARRANTY; without even the implied warranty of MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU General Public License for more details.

### 第三方字体

界面使用的 Saira 与 Noto Sans SC 字体均以 **SIL Open Font License 1.1** 授权，许可证全文随应用一同分发：

- Saira：见 [`public/licenses/Saira-OFL.txt`](public/licenses/Saira-OFL.txt)
- Noto Sans SC：见 [`public/licenses/NotoSansSC-OFL.txt`](public/licenses/NotoSansSC-OFL.txt)
