# Pot 开发约定与待决问题

用户已确认沿用 Pot 名称与图标。内部标识保留，避免覆盖上游配置。目标是在阅读中用一次快捷键看懂一句话、记住一个词，然后回到原文。优先考虑弹窗速度、结果易读、少打扰、低常驻开销。只供个人使用，无应用账号、广告、积分、遥测或自营翻译后台。

文档基于 66 题访谈及后续修订。**已定**表示产品要求，**建议**表示待验证的设计，**待定**表示尚需讨论。本文不代表功能已经实现。后续修订优先于首轮建议。

## 1. 先确定翻译方向（Q19–23）

**已定**　默认第一目标为简体中文，第二目标为英语，两者可改。外语译中，中文译英。中外文混排、PDF 断行、排版、标识符的处理交给服务方。传给服务的原文保持原样。手动指定翻译方向优先。一次快捷键不应额外把原文发给另一家做语种检测。

**Q21 已定**　分开处理两个问题。服务通常能识别来源语言，但 Bing 等接口在发请求前就要求给出目标语言。Pot 只需判断是否切换到第二目标，不必在本地准确分辨英语、法语、德语等所有语种。

1. 手动选定方向时直接采用。检查服务能力，不能强制源语言的服务要明确提示，不能假装支持。
2. 自动模式下，默认中英方向先看 Unicode 文字类别。只读扫描，不改变原文。含假名、谚文且上下文明确时优先判作外语。纯汉字含繁体先按中文处理。拉丁、希腊、西里尔、阿拉伯等文字无需互相区分，统一向中文翻译。
3. 汉字和拉丁词混用时，建议只做粗略方向选择。汉字与连续外文词组计数，不用英文字母数压过短中文句。平局优先第一目标。词组边界、阈值需用阅读样本校准。语义、断句、排版全留给服务方。
4. 需要明确目标的服务使用同一方向，源语言能用 auto 就用 auto。服务返回实际语种时可用于展示和发音。低置信度不自动重发。优先使用语言栏现有控件纠正，只在用户明确操作后重译。
5. 只含空白时不开网络请求。数字、标点、缩写和中日同形词需保留手动选择。未知时不要把推测显示为已检测出的确切语种。
6. 第一目标改为非中文、服务不支持 auto、指定词典需要确切语种时，优先用明确选择和服务能力。无法区分同一文字体系时建议手动指定，首版不引入独立模型。上述默认规则不能直接推广为通用语种分类器。

| 阅读样本 | 默认建议 | 需要验证的边界 |
|---|---|---|
| implement / mañana / Straße | → 简中 | 不强制标成英文，词典适用性另判 |
| 簡體與繁體 / 词根 | → 英语 | 繁简同属中文 |
| 今日は晴れ / 한국어 | → 简中 | 避免被汉字数量误导 |
| 这个 function 怎么用 | → 英语 | 原文不变，服务处理混排 |
| 手紙 / 大丈夫 / 東京 | 暂按中文 → 英语 | 可能来自日文，允许本次手改 |
| 2026 / C++ / URL | 方向不确定 | 不静默丢弃用户主动选中的内容 |

### Q21 实现选项

建议在 Svelte 前端的公共 TypeScript 函数中使用 JavaScript 内置 Unicode 属性正则，在分发给所有服务之前只判断一次。无需训练、推理、下载模型或添加第三方包。UTF-8、UTF-16 是字符的编码方式，文字类别来自 Unicode 属性。避免按字节、字符串长度或单一汉字区间判断。

```ts
const hasHan = /\p{Script=Han}/u.test(text)
const hasKana = /[\p{Script=Hiragana}\p{Script=Katakana}]/u.test(text)
const hasHangul = /\p{Script=Hangul}/u.test(text)
```

这些布尔值只能说明存在某类文字。它们不能证明整句话属于哪种语言。上例为讨论用特征，非最终路由实现。上线前测试 WebView2、WKWebView 和 WebKitGTK 的 Unicode 属性支持。若未来要在 Rust 内独立判断，可采用 Unicode Script 轻量表，无需引入语言模型。

**已定**　中日同形词默认按中文处理，误判时手动切换目标语言，本次查询有效。AI 与传统翻译共用方向。无独立模型、额外检测或自动重发。见 [原型实现](../desktop/src/reader.ts)。

**语言清单**　简中、繁中、英、日、韩、法、德、西、意、葡、俄、荷兰、波兰、乌克兰、越南、泰、印尼、马来、阿拉伯、印地、土耳其。每个适配器声明其实际支持的源、目标及自动识别能力。界面语言仅简中、英文。

## 2. 平台与范围（Q1–6、Q54–64）

- **已定**　在 Miorange02/pot-desktop 的独立分支 mio-rewrite 开发。master 和 personal 保持原样。分支起点为 personal 的 ae153d7，原有代码仍在，后续逐步替换。新程序使用独立应用标识、设置目录和数据库。旧配置与历史的一次性导入后置。
- Windows 10/11 优先开发验收，macOS、Linux 共用核心。取词、全局快捷键、屏幕捕获、OCR、发音、系统凭据分别适配。验证 macOS 权限和 Linux Wayland 桌面差异，遇到不支持的功能明确降级。
- 采用 Rust、Tauri 2、Svelte 5、TypeScript，避免大型 UI 库。先用原型测窗口开销。保留托盘，开机自启可选且默认关。短期复用窗口，默认闲置 3 分钟释放，置顶或正在交互时不释放。
- 允许复用 Pot 与 Saladict 的成熟实现，保留来源、版权声明和 GPL-3.0 许可。移植前单独核查第三方资源、词库、图标、插件及分发条款。Windows 程序名为 pot.exe。
- Windows 支持安装版与便携版。手动检查本 fork 的 GitHub Releases，禁止从上游更新覆盖。GitHub Actions 仅手动或发布时打包，分别验证平台产物。无后台自动更新、剪贴板轮询和外部 HTTP 监听服务。
- 设置覆盖常规、快捷键、翻译服务、外观、OCR 与发音、数据与隐私，插件入口放到服务管理。界面以 Saladict 为准。配置支持本地导入导出，默认排除密钥和历史，无云同步。

## 3. 操作流程与界面（Q7–12、Q24–34）

**已定**　只用全局快捷键主动唤起。普通选择、复制或鼠标移动均不触发翻译，不显示划词图标。窗口内部保留 Saladict 的正常点击、键盘和拖动交互。

- 默认智能快捷键，有选区则翻译，无选区则打开空白输入框。优先系统接口，必要时模拟复制并尽量恢复剪贴板，用户中途新复制的内容优先。禁止自动翻译旧剪贴板或上次选区。
- 可独立绑定划词、输入、截图翻译、截图取字、主动翻译剪贴板、历史记录、暂停快捷键。按键冲突要能修改。连续划词默认替换上一次查询，手动追加可选。Q12 原地替换只留需求记录，当前不开发。
- **第五组以 Saladict 桌面版为交互基准**。沿用原文区、语言栏、纵向服务卡、排序、服务切换、折叠、置顶、复制和朗读等布局与行为。使用同一组样本对照上游窗口检查焦点、位置、键盘、输入、滚动、明暗主题和多屏缩放。取消首轮提出的标签页、另做极简布局等方案。删去账号和推广入口。
- **仅新增两处行为**。① 每张卡片的折叠按钮旁增加关闭该服务按钮，不能误关整窗或删除配置。建议停止当前请求并停用实例，可在设置重开。是否跨次生效待确认。② 报错与长译文默认最多显示 4 或 5 个实际渲染行，建议统一 5 行。短内容完整展示，支持展开和收回。流式追加时尊重用户已展开状态，不能不断重折叠。展开前后复制完整译文。错误信息先脱敏。
- [界面对照源](https://github.com/allentown521/saladict/tree/92b00b49acaa11a8b0ecfd3ac25a3fcc2f2f08fc/src/window/Translate)包含窗口、SourceArea、LanguageArea 和 TargetArea。人机交互按此版本复核，网络检测、密钥存储和初始化方式单独优化。

### 展开详细内容怎么做（交互建议，待确认）

按服务卡片独立保存完整结果和显示状态。短结果保留原有收起、展开行为。长译文或长错误先预览 5 行，沿用标题栏折叠按钮在预览与全文之间切换，按钮提示随状态变为“展开全文”或“收起至 5 行”。旁边的关闭按钮只管停用服务。若需保留长结果完全收至标题的操作，另议三态或正文展开入口。

正文只用 CSS 限高，按实际排版行高计算，不能切断返回字符串或 Markdown。用溢出测量区分短文和长文，字体、窗口宽度和流式内容变化时合并到每帧最多一次测量。用户手动展开后保持到下次查询。展开、收起不调用翻译服务，不增加计费，复制始终取完整结果。词典结构化释义与例句的展示等第六组讨论。

## 4. 服务与调度（Q13–18、Q48–53）

**已定**　AI、Bing、词典是日常重点。Q13 全部列入交付范围。可添加与默认启用分别管理。

| 类别 | 需要支持 |
|---|---|
| 通用翻译 | Bing / Microsoft、Google、DeepL、百度、腾讯、有道、火山 |
| AI | OpenAI 兼容接口、DeepSeek、通义千问、Gemini、Claude、智谱、Kimi、MiniMax |
| 自定义 | 独立的自定义 HTTP 接口，支持非 OpenAI 协议 |
| 词典与扩展 | 词典服务，Pot 与 Saladict 插件，具体词库另议 |

- **默认 A**，一次并行请求所有已启用、可用且适合当前语言的实例。各自显示，先到先看，慢服务和错误互不阻塞。支持 B 按需点开、C 失败转备用。备用链显式配置，禁止静默添加供应商。默认安装时实际启用哪些实例待定。对每个启用的在线实例说明会收到原文、可能计费。
- AI 支持多实例、独立名称、地址、密钥、模型、提示词、流式输出和高级温度配置。默认无上下文记忆，不展示推理。自定义 HTTP 建议采用声明式方法、地址、请求头、请求体模板和响应字段路径，避免执行任意脚本。密钥以凭据引用注入。流式自定义格式范围待定。
- 以查询编号隔离结果，新查询取消旧任务，无法中止的响应不得更新 UI、历史、剪贴板。普通请求默认 8 秒，AI 分首字和流空闲超时。提供单服务重试，避免无限重试。关闭实例不影响其他结果。
- 支持系统代理、HTTP/SOCKS5 和直连，本机模型默认直连。完全离线模式只允许已确认离线的词典、OCR、语音、本地模型和缓存。禁用联网插件、在线回退和外部模型下载。空闲时不发请求。
- **Q18 待定**　当前按启用列表并行，不自动按字数选择 AI。后续结合词典、收藏和 Q46 讨论单词、短语、长句的适用服务。避免把背词工具扩成问答助手。

## 5. 阅读、识记与 OCR（Q35–47）

- **待定**　单词是核心场景。第六组与 Q18、Q46 一起定。候选包括音标、词性、释义、变形、发音、可折叠例句、可选下载离线词库、系统 TTS 和 AnkiConnect。需要确认词库来源、短语及屈折词查询、收藏是否保存上下文和导出字段。暂不做完整复习系统。
- **已定**　截图框选后可翻译或单独提取文字，识别结果可编辑、复制。支持多显示器。Windows OCR、macOS Vision、Linux 可选 Tesseract。缺少语言包时明确提示。默认不保留截图，优先内存裁剪传递。不做持续屏幕翻译、长截图、标注或图片原位覆盖。
- 历史用 SQLite，默认最近 1000 条，可关、搜索、删除、清空。收藏独立保存，可搜索、导出 CSV。清理历史不删除收藏。建议按一次查询聚合多服务结果。
- 内存缓存最近 200 条，可选持久缓存。按原文、方向、服务实例、模型、提示词和相关配置版本区分。重复并发请求合并，主动重译绕开缓存。失败和取消不写缓存。密钥不进入缓存键。明确区分历史、收藏和缓存的清理范围。

## 6. 上游核查与实现约束（Q14、Q50、Q58）

核查范围为 [Pot 个人分支 ae153d7](https://github.com/Miorange02/pot-desktop/tree/ae153d74bea56cd5e187322da79badc4e2c273af) 与 [Saladict 92b00b4](https://github.com/allentown521/saladict/tree/92b00b49acaa11a8b0ecfd3ac25a3fcc2f2f08fc)。以下是客户端源码观察，未实测外部服务可用性、费率或配额。

### 免密钥与免费

- [Pot Bing](https://github.com/Miorange02/pot-desktop/blob/ae153d74bea56cd5e187322da79badc4e2c273af/src/services/translate/bing/index.jsx)先取令牌再请求译文。[Saladict Bing](https://github.com/allentown521/saladict/blob/92b00b49acaa11a8b0ecfd3ac25a3fcc2f2f08fc/src/services/translate/bing/index.jsx)用一次 Edge 翻译请求，只传目标，让服务端识别来源，忽略手选来源。[Saladict 默认检测](https://github.com/allentown521/saladict/blob/92b00b49acaa11a8b0ecfd3ac25a3fcc2f2f08fc/src/utils/lang_detect.js#L293)仍选百度。Pot 应消除这个前置请求，验证服务是否可用及是否允许该用途。
- [Google](https://github.com/allentown521/saladict/blob/92b00b49acaa11a8b0ecfd3ac25a3fcc2f2f08fc/src/services/translate/google/index.jsx)使用网页接口。[DeepL](https://github.com/allentown521/saladict/blob/92b00b49acaa11a8b0ecfd3ac25a3fcc2f2f08fc/src/services/translate/deepl/index.jsx)区分网页、带密钥 API 和自定义 DeepLX。免用户填密钥的网页接口可能变更或限流。开箱即用是目标，不能保证永久免费。不能把第三方应用凭据打包进 Pot。
- [DeepSeek 云配置](https://github.com/allentown521/saladict/blob/92b00b49acaa11a8b0ecfd3ac25a3fcc2f2f08fc/src/services/translate/deepseek_cloud/Config.jsx)指向应用后台，[通用请求](https://github.com/allentown521/saladict/blob/92b00b49acaa11a8b0ecfd3ac25a3fcc2f2f08fc/src/services/translate/openai_compatible.js)经[会话客户端](https://github.com/allentown521/saladict/blob/92b00b49acaa11a8b0ecfd3ac25a3fcc2f2f08fc/src/lib/auth-client.ts)携带登录 Cookie。免自备密钥不代表脱离后台仍可免费使用。Pot 提供用户自己的 AI 接口，不接入沙拉账号体系。
- [Saladict 的 ECDICT](https://github.com/allentown521/saladict/blob/92b00b49acaa11a8b0ecfd3ac25a3fcc2f2f08fc/src/services/translate/ecdict/index.jsx)实际访问 Pot 的在线服务。离线查词要单独验证本地词库和授权。

### 密钥

两者的自填 OpenAI 密钥都随实例配置走 Config.jsx → useConfig → store.set/save → 应用配置目录的 config.json。在这条路径上未见系统凭据库或字段加密。密码输入框只遮挡显示。Saladict 的云登录 Cookie 还单独读写 auth-cookie.txt。

- Pot 证据见 [OpenAI 配置](../src/services/translate/openai/Config.jsx)、[配置写入](../src/hooks/useConfig.jsx)、[Store 路径](../src/utils/store.js)。
- Saladict 证据见 [OpenAI 配置](https://github.com/allentown521/saladict/blob/92b00b49acaa11a8b0ecfd3ac25a3fcc2f2f08fc/src/services/translate/openai/Config.jsx)、[配置写入](https://github.com/allentown521/saladict/blob/92b00b49acaa11a8b0ecfd3ac25a3fcc2f2f08fc/src/hooks/useConfig.jsx)、[Store 路径](https://github.com/allentown521/saladict/blob/92b00b49acaa11a8b0ecfd3ac25a3fcc2f2f08fc/src/utils/store.js)。

**建议**　Windows Credential Manager、macOS Keychain、Linux Secret Service 按服务实例隔离，普通配置只存引用。凭据库不可用时仅在本次进程内使用。更换服务主机时不沿用原密钥。日志、备份、错误消息、历史和插件均不暴露其他服务的凭据。便携版换机器后重新填密钥。

### 插件

**已定**　保留两项目的 .potext 兼容性。两边的 [Pot 调用器](../src/utils/invoke_plugin.js)与 [Saladict 调用器](https://github.com/allentown521/saladict/blob/92b00b49acaa11a8b0ecfd3ac25a3fcc2f2f08fc/src/utils/invoke_plugin.js)在核查版本中内容相同。它们执行 main.js 并提供 HTTP、文件、数据库和运行外部程序等能力。

**建议**　共用一个兼容层，识别 info.json、main.js、资源和实例配置，覆盖翻译、OCR、TTS、收藏。缓存清单，安装、删除和变更时刷新，只按需加载启用的插件。隔离插件与主窗口，限制文件、网络和外部进程权限，对可执行文件单独征求授权。离线模式不能保证隔离时停用相应插件。各类别用两个项目的真实插件样本逐项验证，记录不兼容项，不能只以成功安装为准。

## 7. 验收与开发次序（Q65–66）

上次审查的前端生产构建入口 JS 和 CSS 共 2.79 MB，临时按窗口拆分后 1.88 MB。它们只说明资源大小。以下为原型目标，尚无新应用实测数据。

| 指标 | 目标及测量边界 |
|---|---|
| 冷启动 | 从启动进程到快捷键可用 ≤ 1 秒 |
| 热弹窗 | 按下快捷键至已复用窗口首帧 ≤ 100 ms |
| 缓存命中 | 收到原文至显示已缓存结果 ≤ 50 ms |
| 内存 | 空闲尽量 ≤ 30 MB，翻译窗打开尽量 ≤ 80 MB，计入关联 WebView 子进程，另列外部模型进程 |
| 安装包 | 尽量 ≤ 10 MB，不含系统运行时与选装模型 |
| 网络与 CPU | 空闲零请求、CPU 接近零。默认并行下按每个在线引擎分别计数，目标每个未命中的普通翻译实例一次请求，额外检测零次 |

1. Windows 原型验证快捷键、取词、窗口复用和第一帧。分开记录进程冷启动、窗口被释放后首次唤起、热唤起、缓存及在线首字延迟。固定机器和版本，记录中位数和 P95。
2. 跑通 Bing 与 AI 的并行展示、方向判断、取消、缓存、异常与重试，再覆盖 Q13 全清单、自定义接口及插件兼容。用模拟服务验证慢请求不拖住快结果。
3. 落实词典、发音、OCR。以阅读真实样本验证单词、段落和中日同形词。多屏、高 DPI、无权限和缺语言包均需测试。
4. 完成设置、历史、收藏和上游交互对照。检查关闭服务、折叠、重开、连续查询、离线断网和密钥不落入配置。
5. macOS、Linux 适配与打包。稳定后评估可选迁移。Q12 等后置事项不阻塞阅读主流程。

## 0.3.0 Windows 便携版

只维护轻量版，取消大体积浏览器授权组件和本地 Ollama 预设。保留单独 Tauri 设置窗口、快捷键、OCR、历史记录和卡片交互。增加星标收藏与隐藏释义复习。服务实例按需创建，每个实例的查询缓存同时限制条数和字符数。

以 [Saladict 桌面翻译注册表](https://github.com/allentown521/saladict/blob/92b00b49acaa11a8b0ecfd3ac25a3fcc2f2f08fc/src/services/translate/index.jsx) 为准，30 项去掉 Ollama，余下 29 项保留标识，见[服务清单](../desktop/src-tauri/services/catalog.json)。其中 9 个无需密钥。云端预设改为直连供应商，OpenAI、Gemini 以原生及兼容协议区分，GLM 以国内与国际站区分。支持多个自定义实例。网页入口与签名接口的可用性需要实际网络和账号复核。清单范围仅为翻译与词典。

便携包只随附平台加载器、小型原生卸载程序及文档。数据目录为 PotData，凭据按配置标识隔离，换机重填。卸载仅清理本份程序和用户明确选择的数据。旧版配置迁移、插件兼容、AnkiConnect 和跨平台支持后续推进。详见[运行说明](../desktop/README.md)。

## 0.3.1 阅读与数据迁移

内置 OpenAI Chat / Responses、Claude Messages 和相应兼容协议可流式显示。翻译窗忽略过期片段，只有结束信号明确且非空时才写历史和缓存。保留用户在生成过程中选择的展开状态。

设置支持本地 JSON 备份、合并导入和可选快捷键恢复。仅导出允许的字段，凭据、历史、收藏单独存放。生词本支持按筛选范围导出 CSV 和适合 Anki 导入的双列文本。导出文件位于 PotExports，卸载程序保留该目录。
