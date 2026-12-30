# Pot · Windows x64 个人测试版 0.2.0

解压整个 ZIP 后运行 pot.exe。保留 WebView2Loader.dll 和附带目录。Windows 10/11 需有 WebView2 Runtime。应用无代码签名。名称沿用 Pot，配置与上游分开，原型内部标识保留以兼容已有偏好。

首次启动会打开独立偏好设置窗口。以后可从托盘「偏好设置」、翻译窗齿轮或再次运行程序打开。关闭设置不退出，退出请用托盘菜单。若原版或旧测试版也在运行，可能占用快捷键。到「快捷键设置」修改，或先退出其他版本。

## 配置翻译服务

默认只启用必应。所有启用的服务并行接收原文。Google、必应和在线 ECDICT 依赖各自网络服务，可用性可能变化。Ollama 默认关闭。使用下列任一方式均无需本地模型。

- **OpenAI API Key**　两个包都可用。服务设置 → OpenAI → API Key。指定支持 Responses API 的模型，输入密钥，点「验证并启用」。通过 api.openai.com 的模型查询验证访问权限，密钥写入 Windows 凭据管理器。验证不能保证剩余额度或模型支持翻译。API 独立计费。
- **用 ChatGPT 登录**　选择文件名带 ChatGPT 的 ZIP，其中含 OpenAI 官方 Codex CLI。服务设置 → 登录 ChatGPT → 使用 ChatGPT 登录，在默认浏览器完成授权后返回。需要账号有 Codex 访问权限和额度。官方客户端管理本机登录状态，使用 Pot 专用的 CODEX_HOME。可在同页退出。翻译使用独立临时会话，禁用内置工具和环境访问。测试功能，每次启动辅助进程可能慢于 API。
- 两个开关相互独立。授权成功会启用所选服务。只想发送给 OpenAI 时请关闭必应等其他服务。没有 Pot 账号，也不需要向 Pot 提供 ChatGPT 密码。
- 卡片标题栏可拖动排序，右侧可折叠、停用。停用后在设置中恢复。正文按 4 或 5 行预览，展开不再请求。可朗读、复制、回译或重试。朗读语言是本地估计，必要时手选原文语言。

## 快捷键与数据

| 默认按键 | 用途 |
|---|---|
| Alt+Q | 划词翻译。Windows UI Automation 读取选区，密码框或不支持的程序改为空白输入框 |
| Alt+W | 输入翻译。Enter 提交，Shift+Enter 换行 |
| Alt+E | 在鼠标所在屏幕框选，Windows OCR 提取文字。仅取字，不自动发送 |
| Alt+R | 框选识别后把文字发给已启用的翻译服务 |
| Esc | 隐藏翻译窗口或取消框选 |

截图取字需要 Windows 对应语言的 OCR 组件，使用系统用户语言。截图不写入磁盘。历史记录默认关闭，开启后在 WebView 本机存储保留最多 1000 条并限制总长度，可搜索与删除。输入实时翻译默认关闭。网页接口、授权、取词、多屏、系统朗读和 OCR 需要 Windows 实机验证。

## 开发

新版本位于 desktop/，仓库根目录为原版参考。使用 Node.js 22.18+、Rust stable 与 [Tauri 2 系统依赖](https://v2.tauri.app/start/prerequisites/)。

```sh
npm ci
npm test
npm run build
npm run tauri -- dev
npm run tauri -- build --no-bundle
```

可选 UI 回归在安装 Python、Playwright 和 Chromium 后运行 `python tests/windows_ui.py`。该测试模拟桌面 IPC、服务、账号状态和框选，不会发起真实授权。

可选组件来自 [@openai/codex 0.180.0-win32-x64](https://registry.npmjs.org/@openai/codex/-/codex-0.180.0-win32-x64.tgz)。将包内 vendor/x86_64-pc-windows-msvc 的内容按原结构放到 pot.exe 旁的 codex/ 下，附带上游 Apache-2.0 LICENSE、NOTICE。启动时检查 codex.exe 的固定摘要。更新时须重新验证登录、app-server 协议与隔离模式。不要提交二进制组件或认证数据。

[需求和验收](../docs/Pot.md) · [GPL-3.0](../LICENSE)。沿用上游 Pot 图标和服务标识。交互参考 [Saladict](https://github.com/allentown521/saladict/tree/92b00b49acaa11a8b0ecfd3ac25a3fcc2f2f08fc/src/window/Translate)。本版不包含旧版插件宿主、完整服务列表、持久化词库、Anki 或自动更新。
