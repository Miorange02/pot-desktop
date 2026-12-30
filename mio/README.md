# Mio · Windows x64 阅读翻译原型

在 Windows 10/11 上解压整个压缩包，保持 mio.exe 和 WebView2Loader.dll 同目录，双击 mio.exe。需要 Microsoft Edge WebView2 Runtime。程序启动后驻留托盘，不自动显示窗口。此为未签名的开发预览版。

**隐私提示**　首次使用默认启用 Bing。按 Alt+Q 会将选区原文发送给微软翻译。只想在本机处理时，先按 Alt+W 打开空白窗，进入右上角服务设置，停用 Bing，再启用本机 Ollama。填入已安装的模型名。两者同时启用时会并行接收原文。

| 操作 | 效果 |
|---|---|
| Alt+Q | 读取当前控件选区并翻译。密码框、无选区、超长内容或不支持取词的应用回到空白输入框 |
| Alt+W | 打开输入框。Enter 翻译，Shift+Enter 换行 |
| 切换目标语言 | 仅对当前内容手动纠正方向。下次快捷键重新自动判断 |
| 窗口右上角 | 管理服务、置顶、隐藏 |
| 服务栏 | 复制全文、单独重试、折叠、停用该服务。停用跨次生效，可在服务设置恢复 |
| 展开全文 | 超过 5 行时展开，不会再次请求 |
| Esc 或点击他处 | 隐藏。置顶时失焦保留。隐藏 3 分钟后尝试释放窗口 |
| 托盘菜单 | 查看快捷键注册状态，退出程序 |

Windows 取词使用 UI Automation TextPattern，不模拟复制，不自动读取剪贴板。部分应用只支持手动输入。翻译文本与缓存仅在窗口内存中，服务开关与模型名称保存在本机。Bing 使用网页接口，可用性可能变化。Ollama 连接 127.0.0.1:11434，模型须自行安装。

本轮仅实现主流程。词典、云端 AI、OCR、插件、历史与可配置快捷键尚未接入。非 Windows 平台当前仅提供输入路径，未验证。

## 源码运行

从分支 mio-rewrite 的 mio 目录运行命令。仓库根目录仍是旧版 Pot。需要 Node.js 22.18+ 或 24、Rust stable 和 [Tauri 2 系统依赖](https://v2.tauri.app/start/prerequisites/)。

```sh
npm ci
npm test
npm run build
npm run tauri -- dev
npm run tauri -- build --no-bundle
```

[需求与验收计划](../docs/Mio.md) · [GPL-3.0](../LICENSE) · Bing 请求格式参考 [Saladict](https://github.com/allentown521/saladict/blob/92b00b49acaa11a8b0ecfd3ac25a3fcc2f2f08fc/src/services/translate/bing/index.jsx)。
