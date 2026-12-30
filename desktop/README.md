# Pot · Windows x64 便携版 0.3.1

完整解压到可写目录，运行 pot.exe。需要 Windows 10/11 和 WebView2 Runtime。请保留 WebView2Loader.dll、Pot.portable 和 uninstall.exe。测试版未签名。

首次启动显示独立偏好设置。以后可通过托盘、翻译窗齿轮或再次运行 pot.exe 打开。关闭设置后仍在托盘运行。若其他版本占用快捷键，先从托盘退出它们。

## 翻译服务

新装仅启用必应。所有启用的服务会并行收到原文。只使用 AI 时请手动关闭其他服务。

- 「服务设置 → 添加内置服务」可搜索 29 个预设。免密钥入口有必应、谷歌、DeepL 网页版、腾讯交互翻译、Yandex、Lingva、在线 ECDICT、必应词典和剑桥词典。网页接口可能限流、变更或需要特定网络。Lingva 可切换站点。
- 其他翻译预设包括 DeepL API、百度通用与领域翻译、有道智云、腾讯云、火山、阿里云、彩云小译和小牛翻译。部分需要同时填应用 ID 和密钥。
- AI 预设包括 OpenAI Responses 与 Chat、DeepSeek、通义千问、Claude、Gemini 原生与兼容接口、智谱 GLM、Z.ai、Kimi 和 MiniMax。按服务商的实际可用模型调整。直连各家 API，不使用 Saladict 的登录、积分、代理或订阅额度。OpenAI 使用 API Key，单独计费。
- 「自定义服务」可重复添加。支持 OpenAI Chat Completions、Responses、Claude Messages、Gemini、DeepLX 和 JSON POST。填写完整接口地址，例如 https://example.org/v1/chat/completions。地址中不含账号、查询参数或片段。本机接口可用 HTTP，其他地址使用 HTTPS。Gemini 原生地址可在路径中写 {model}。
- JSON 例子为 {"q":"{text}","source":"{source}","target":"{target}"}，若响应为 {"data":[{"text":"你好"}]}，结果路径填 /data/0/text。支持可选 Bearer 或 X-API-Key 认证。不要在模板或提示词里写密钥。
- 「测试连接」只发送 hello，可能消耗服务额度。「保存并启用」会检查配置格式，保存后下次翻译时调用。可在列表调整顺序、开关，点击名称编辑或移除。更换接口地址或协议需重填密钥。
- 拖动卡片标题排序，右侧可折叠、停用。正文超出 4 或 5 行时可展开，无需再次请求。星标将原文和该卡片的结果保存在生词本，可搜索、朗读或隐藏释义自测。历史记录默认关闭。

## 流式翻译与数据导出

- OpenAI Chat、Responses 及 Claude Messages 可开启「流式显示译文」。新添加的兼容内置预设默认开启，自定义服务可手动打开。不支持流式的网关可关闭此项。只缓存或记录完整结果，失败不自动重发。
- 「常规设置 → 导出配置」保存偏好、快捷键、服务顺序和配置，排除密钥栏、历史和生词。自定义请求体和提示词随配置导出。只导入信任的 JSON 文件。确认合并会更新备份中的内置服务，保留原有自定义实例和备份之外的服务。新增自定义实例、Lingva 和缺密钥的服务需手动确认并启用。恢复快捷键为可选项。
- 「生词本」可搜索后导出当前结果。CSV 为 UTF-8，含时间、来源、原文与释义。Anki 文本自动合并相同原文的不同释义，在 Anki 中导入 TXT，选择基础卡片类型、制表符分隔、允许 HTML，两列分别对应正面和背面。
- 导出文件在 pot.exe 旁的 PotExports 目录，卸载后保留。导出时不向任何服务发送内容。

## 便携与卸载

偏好、快捷键、历史、生词和 WebView2 缓存保存在 pot.exe 同级的 PotData。移机前先退出 Pot，再复制整个文件夹。API Key 存在当前电脑的 Windows 凭据管理器，换电脑或用户后需要重填。同一电脑复制 PotData 的副本共享这份配置的密钥。0.2 及更早版本的数据不自动导入或清除，建议解压到新目录。

先从托盘退出 Pot，再运行 uninstall.exe。确认卸载后，选择「否」保留数据和凭据，选择「是」清除本份配置的 PotData 数据及本机对应密钥。取消不会删除任何内容。卸载器按清单移除随包文件，保留外层文件夹与无关文件。请勿把其他文件存入 PotData/WebView。不会移除系统 WebView2 或旧版登录记录。

## 快捷键与数据

| 默认按键 | 用途 |
|---|---|
| Alt+Q | 划词翻译。Windows UI Automation 读取选区，密码框或不支持的程序改为空白输入框 |
| Alt+W | 输入翻译。Enter 提交，Shift+Enter 换行 |
| Alt+E | 在鼠标所在屏幕框选，Windows OCR 提取文字。仅取字，不自动发送 |
| Alt+R | 框选识别后把文字发给已启用的翻译服务 |
| Esc | 隐藏翻译窗口或取消框选 |

截图取字需要 Windows 对应语言的 OCR 组件，使用系统用户语言。截图不写入磁盘。历史记录默认关闭，开启后在 WebView 本机存储保留最多 1000 条并限制总长度，可搜索与删除。输入实时翻译默认关闭。网页接口、凭据、取词、多屏、系统朗读、OCR 和卸载需要 Windows 实机验证。

## 开发

新版本位于 desktop/，仓库根目录为原版参考。使用 Node.js 22.18+、Rust stable 与 [Tauri 2 系统依赖](https://v2.tauri.app/start/prerequisites/)。

```sh
npm ci
npm test
npm run build
npm run tauri -- dev
# 便携包使用 MinGW-w64 和 Python 3
cargo test --manifest-path src-tauri/Cargo.toml -p pot-services
cargo build --manifest-path src-tauri/Cargo.toml --target x86_64-pc-windows-gnu --features custom-protocol --release --locked
python windows/package.py
```

可选 UI 回归在安装 Python、Playwright 和 Chromium 后运行 `python tests/windows_ui.py`。该测试模拟桌面 IPC、服务、账号状态和框选，不会向真实服务发送请求。

翻译服务设计和图标参考 Pot 及 https://github.com/allentown521/saladict/tree/92b00b49acaa11a8b0ecfd3ac25a3fcc2f2f08fc ，均为 GPL-3.0 项目。商标属于各自权利人。

可选组件来自 [@openai/codex 0.180.0-win32-x64](https://registry.npmjs.org/@openai/codex/-/codex-0.180.0-win32-x64.tgz)。将包内 vendor/x86_64-pc-windows-msvc 的内容按原结构放到 pot.exe 旁的 codex/ 下，附带上游 Apache-2.0 LICENSE、NOTICE。启动时检查 codex.exe 的固定摘要。更新时须重新验证登录、app-server 协议与隔离模式。不要提交二进制组件或认证数据。

[需求和验收](../docs/Pot.md) · [GPL-3.0](../LICENSE)。沿用上游 Pot 图标和服务标识。交互参考 [Saladict](https://github.com/allentown521/saladict/tree/92b00b49acaa11a8b0ecfd3ac25a3fcc2f2f08fc/src/window/Translate)。本版不包含旧版插件宿主、完整服务列表、持久化词库、Anki 或自动更新。
