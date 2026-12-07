# FXSearch · After Effects 原生搜索与已用效果定位插件

> 用来替代 Video Copilot 的 FXConsole，在快速搜索并添加效果 / `.ffx` 预设的基础上，增加了**查找与定位已用效果**以及**中文拼音搜索**功能。

原生 **64-bit Rust AEGP (`.aex`) 插件**，无需后台常驻进程或 CEP 扩展，轻量快速，仅支持 Windows 64 位。

---

## 界面预览

<table>
  <tr>
    <td align="center" width="50%">
      <img src="image/image%2001.png" alt="FXSearch 添加效果与预设" />
      <br /><sub><b>⚡ 搜索并添加效果 / 预设（支持双语与拼音）</b></sub>
    </td>
    <td align="center" width="50%">
      <img src="image/image%2002.png" alt="查找已用效果" />
      <br /><sub><b>🎯 查找全工程已用效果并一键定位</b></sub>
    </td>
  </tr>
</table>

<p align="center">
  <img src="image/image%2003.png" alt="设置界面" width="520" />
  <br /><sub><b>⚙ 支持中英切换、自定义快捷键与默认扫描范围</b></sub>
</p>

---

## 安装方式

请前往 [**Releases 页面**](https://github.com/CG-Bai/FXSearch-AE/releases) 下载最新版本：

### 方式一：安装包一键安装（推荐）

1. 下载最新的 `FXSearch_Installer_v*.exe` 并运行。
2. 安装程序会自动检测本机已安装的 After Effects 版本，勾选目标版本点击 **一键安装** 即可（支持自定义目录与后续一键卸载）。
3. 重启 After Effects 即可生效。

<p align="center">
  <img src="image/image%2004.png" alt="FXSearch 安装程序" width="460" />
  <br /><sub><b>📦 FXSearch 一键安装 / 卸载程序</b></sub>
</p>

> 提示：由于安装包未购买商业代码签名证书，Windows 可能会弹出 SmartScreen 提示，点击 **「更多信息」→「仍要运行」** 即可。

### 方式二：手动安装

1. 下载 `FXSearch.aex`，复制到：
   ```text
   C:\Program Files\Adobe\Adobe After Effects <版本>\Support Files\Plug-ins\FXLab\
   ```
2. 重启 After Effects 后即可生效（同时会在 AE 顶部菜单 **`窗口 (Window)`** 下注册 `FXSearch` 等菜单项）。

> 快捷键冲突提示：如果你同时安装了 Video Copilot 的 `FXConsole.aex`，两者默认热键均为 `Ctrl + Space`。你可以在呼出 `FXSearch` 后点击右上角 `⚙` 将快捷键切换为 `Shift + Space` / `Alt + Space` / `` Ctrl + ` ``，或暂时移出原版 `FXConsole.aex`。

---

## 核心功能与快捷键（仅在 AE 进程内生效，无全局热键）

| 快捷键 | 功能说明 |
| :--- | :--- |
| `Ctrl + Space` | 在 AE 鼠标光标位置呼出 **FXSearch**（添加效果 / `.ffx` 动画预设） |
| `Ctrl + Shift + Space` | 直达呼出 **「🎯 查找已用效果」** 模式 |
| `Tab` | 在「⚡ FXSearch · 添加」与「🎯 查找已用效果」之间切换（或在搜索框输入 `@` 直达） |
| `Alt + C` / `Ctrl + Tab` | 在「查找已用效果」模式下切换 **范围：全工程所有合成（默认） ⇄ 仅当前合成** |
| `↑` / `↓` / `PgUp` / `PgDn` | 上下移动列表选中项（支持鼠标滚轮与悬停） |
| `Enter` | 添加效果/预设到选中图层（未选中层时自动新建调整图层）；或在「查找已用效果」下**自动打开对应嵌套子合成、选中图层并展开效果属性** |
| `Alt + Enter` | 添加模式：强制新建调整图层并添加；已用效果模式：直接在列表中开关该效果 `fx` |
| `Alt + 1..9` | 快速执行当前列表第 1~9 项 |
| `Alt + F` | 在添加模式下切换筛选：全部 / 仅插件效果 / 仅 `.ffx` 预设 |
| `Ctrl + S` | 收藏 / 取消收藏当前效果或预设（`★` 置顶排序） |
| `Esc` | 关闭搜索悬浮窗并将焦点无缝归还给 AE |

---

## 从源码构建

需要 Windows 64 位环境，安装 [Rust](https://www.rust-lang.org/) 与 Visual Studio MSVC C++ 构建工具，在项目根目录运行：

```powershell
.\build_release.ps1
```

构建完成后，成品插件与安装包会生成在 `dist/` 目录中。
