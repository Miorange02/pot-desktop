<script lang="ts">
    import { onMount } from 'svelte';
    import { getCurrentWindow } from '@tauri-apps/api/window';
    import { invoke } from '@tauri-apps/api/core';
    import {
        LayoutGrid,
        Languages,
        Keyboard,
        Puzzle,
        History,
        Info,
        Minus,
        X,
        Square,
        ArrowUp,
        ArrowDown,
        Trash2,
        ChevronRight,
        Search,
    } from '@lucide/svelte';
    import { languages, type Provider } from './reader';
    import { load, save, toggle, names, logo, reorder, readHistory } from './preferences';
    const win = getCurrentWindow();
    const pages = [
        ['常规设置', LayoutGrid],
        ['翻译设置', Languages],
        ['快捷键设置', Keyboard],
        ['服务设置', Puzzle],
        ['历史记录', History],
        ['关于', Info],
    ] as const;
    let tab = $state(3);
    let prefs = $state(load());
    let selected = $state<Provider>('openai');
    let account = $state({ saved: false, installed: false, logged: false });
    let key = $state('');
    let busy = $state(false);
    let message = $state('');
    let problem = $state('');
    let hotkeys = $state<string[]>([]);
    let edited = $state(-1);
    let records = $state(readHistory());
    let search = $state('');
    let auth = $derived(selected === 'chatgpt' ? 'chatgpt' : 'openai');
    const descriptions = {
        bing: '使用微软 Edge 翻译服务，自动识别原文语言。无需填写密钥。',
        google: '使用 Google 翻译网页接口。需要可访问 Google 的网络。',
        ecdict: '使用 Pot 的在线英汉词典。查询英文单词与短语时会发送原文。',
        ollama: '连接本机 127.0.0.1:11434。只有安装了 Ollama 和模型时才需要启用。',
        openai: '',
        chatgpt: '',
    };
    async function authorize(action: string) {
        if (busy) return;
        busy = true;
        message = '';
        problem = '';
        try {
            account = await invoke('account', {
                action,
                key: action === 'save' ? key : null,
                model: prefs.model.trim(),
            });
            if (action === 'save' || action === 'login') {
                const p = action === 'save' ? 'openai' : 'chatgpt';
                if (action === 'login' && !account.logged) throw '请完成浏览器登录后刷新状态';
                key = '';
                toggle(prefs, p, true);
                message =
                    action === 'save'
                        ? '已验证模型并保存到 Windows 凭据管理器，OpenAI 已启用。'
                        : 'ChatGPT 已登录并启用。';
            }
            if (action === 'delete' || action === 'logout') {
                toggle(prefs, action === 'delete' ? 'openai' : 'chatgpt', false);
                key = '';
                message = action === 'delete' ? '已删除 API Key。' : '已退出 Pot 的 ChatGPT 会话。';
            }
        } catch (e) {
            problem = String(e);
        } finally {
            busy = false;
        }
    }
    function select(p: Provider) {
        selected = p;
        message = '';
        problem = '';
    }
    function shift(p: Provider, i: number) {
        reorder(prefs, p, prefs.order[i]);
    }
    function persist() {
        save(prefs);
    }
    function update() {
        prefs = load();
        records = readHistory();
    }
    function remove(item: (typeof records)[number]) {
        records = records.filter((r) => r !== item);
        localStorage.history = JSON.stringify(records);
    }
    async function capture(event: KeyboardEvent, i: number) {
        if (edited !== i) return;
        event.preventDefault();
        if (event.key === 'Escape') {
            edited = -1;
            return;
        }
        if (!/^(Key[A-Z]|Digit[0-9]|F\d{1,2})$/.test(event.code)) return;
        if (!event.ctrlKey && !event.altKey && !event.metaKey) {
            problem = '请同时按住 Ctrl、Alt 或 Win';
            return;
        }
        const combo = [
            event.ctrlKey && 'Ctrl',
            event.altKey && 'Alt',
            event.shiftKey && 'Shift',
            event.metaKey && 'Super',
            event.code.replace(/^(Key|Digit)/, ''),
        ]
            .filter(Boolean)
            .join('+');
        edited = -1;
        try {
            await invoke('set_hotkey', { index: i, key: combo });
            hotkeys[i] = combo;
            problem = '';
        } catch (e) {
            problem = String(e);
        }
    }
    onMount(() => {
        void invoke<string[]>('hotkeys').then((v) => (hotkeys = v));
        void authorize('status');
    });
</script>

<svelte:window onstorage={update} />
<div
    class="settings"
    data-theme={prefs.theme}
>
    <aside>
        <div
            class="emblem"
            data-tauri-drag-region
        >
            <img
                src="/icon.svg"
                alt="Pot"
                draggable="false"
            />
        </div>
        {#each pages as [name, Icon], i}
            <button
                class={tab === i ? 'current' : ''}
                onclick={() => {
                    tab = i;
                    edited = -1;
                    problem = '';
                    message = '';
                }}><Icon />{name}</button
            >
        {/each}
    </aside>
    <div class="pane">
        <header data-tauri-drag-region>
            <span data-tauri-drag-region>{pages[tab][0]}</span><span
                class="grow"
                data-tauri-drag-region
            ></span>
            <button
                title="最小化"
                onclick={() => win.minimize()}><Minus /></button
            >
            <button
                title="最大化"
                onclick={() => win.toggleMaximize()}><Square /></button
            >
            <button
                title="关闭设置"
                onclick={() => win.close()}><X /></button
            >
        </header>
        <main>
            {#if tab === 0}
                <section>
                    <h2>界面</h2>
                    <label
                        >主题<select
                            bind:value={prefs.theme}
                            onchange={() => queueMicrotask(persist)}
                            ><option value="system">跟随系统</option><option value="light">浅色</option><option
                                value="dark">深色</option
                            ></select
                        ></label
                    >
                    <label
                        >翻译字号　{prefs.font} px<input
                            type="range"
                            min="13"
                            max="24"
                            bind:value={prefs.font}
                            onchange={persist}
                        /></label
                    >
                    <label
                        >失去焦点时隐藏翻译窗口<input
                            type="checkbox"
                            bind:checked={prefs.blur}
                            onchange={() => queueMicrotask(persist)}
                        /></label
                    >
                    <label
                        >长译文与报错显示行数<select
                            bind:value={prefs.lines}
                            onchange={() => queueMicrotask(persist)}
                            ><option value={4}>4 行</option><option value={5}>5 行</option></select
                        ></label
                    >
                </section>
                <section>
                    <h2>朗读与数据</h2>
                    <label
                        >系统朗读速度　{prefs.rate} ×<input
                            type="range"
                            min="0.5"
                            max="2"
                            step="0.1"
                            bind:value={prefs.rate}
                            onchange={persist}
                        /></label
                    >
                    <label
                        >在本机保存翻译历史<input
                            type="checkbox"
                            bind:checked={prefs.history}
                            onchange={() => queueMicrotask(persist)}
                        /></label
                    >
                    <p>开启后记录原文和译文，最多 1000 条。可在历史记录页清空。</p>
                </section>
            {:else if tab === 1}
                <section>
                    <h2>翻译语言</h2>
                    {#each ['first', 'second'] as const as k}
                        <label
                            >{k === 'first' ? '目标语言' : '第二目标语言'}
                            <select
                                bind:value={prefs[k]}
                                onchange={() => queueMicrotask(persist)}
                            >
                                {#each Object.entries(languages) as [code, name]}<option value={code}>{name}</option
                                    >{/each}
                            </select></label
                        >
                    {/each}
                    <p>默认中英方向用本地规则选择目标。纯汉字按中文处理，误判时可在翻译窗手动切换。</p>
                    <label
                        >输入时实时翻译<input
                            type="checkbox"
                            bind:checked={prefs.live}
                            onchange={() => queueMicrotask(persist)}
                        /></label
                    >
                    <p>开启后停止输入 650 毫秒即并行请求已启用的服务，可能产生额外费用。</p>
                </section>
            {:else if tab === 2}
                <section>
                    <h2>全局快捷键</h2>
                    {#each ['划词翻译', '输入翻译', '截图取字（仅本机）', '截图翻译'] as label, i}
                        <div class="row">
                            {label}<button
                                class="key"
                                onkeydown={(e) => capture(e, i)}
                                onblur={() => (edited = -1)}
                                onclick={() => {
                                    edited = i;
                                    problem = '';
                                }}>{edited === i ? '请按组合键…' : hotkeys[i] || '注册失败，点击修改'}</button
                            >
                        </div>
                    {/each}
                    <p>
                        框选截图使用 Windows
                        OCR。取字仅在本机识别，截图翻译会将识别出的文字交给已启用的服务。点击按键框后按新组合键，Esc
                        取消。与原版 Pot 同时运行时，请使用不同的组合键。
                    </p>
                </section>
            {:else if tab === 3}
                <section>
                    <h2>翻译服务</h2>
                    <p>已启用的服务并行接收原文。选择服务进行配置，箭头调整显示顺序。</p>
                    {#each prefs.order as p, i (p)}
                        <div class={['service', { chosen: p === selected }]}>
                            <button
                                class="pick"
                                onclick={() => select(p)}
                                ><img
                                    src={logo(p)}
                                    alt=""
                                />{names[p]}<ChevronRight /></button
                            >
                            <small
                                >{p === 'openai'
                                    ? account.saved
                                        ? '已配置'
                                        : 'API Key'
                                    : p === 'chatgpt'
                                      ? account.logged
                                          ? '已登录'
                                          : '浏览器授权'
                                      : p === 'ollama'
                                        ? '本机'
                                        : '在线'}</small
                            >
                            <button
                                title="上移"
                                disabled={!i}
                                onclick={() => shift(p, i - 1)}><ArrowUp /></button
                            >
                            <button
                                title="下移"
                                disabled={i === prefs.order.length - 1}
                                onclick={() => shift(p, i + 1)}><ArrowDown /></button
                            >
                            <input
                                aria-label={'启用' + names[p]}
                                type="checkbox"
                                checked={prefs.enabled.includes(p)}
                                disabled={((p === 'openai' && !account.saved) ||
                                    (p === 'chatgpt' && !account.logged)) &&
                                    !prefs.enabled.includes(p)}
                                onchange={(e) => toggle(prefs, p, e.currentTarget.checked)}
                            />
                        </div>
                    {/each}
                </section>
                <section>
                    {#if selected === 'openai' || selected === 'chatgpt'}
                        <h2>OpenAI 授权方式</h2>
                        <div class="switcher">
                            <button
                                class={auth === 'openai' ? 'current' : ''}
                                onclick={() => select('openai')}>API Key</button
                            >
                            <button
                                class={auth === 'chatgpt' ? 'current' : ''}
                                onclick={() => select('chatgpt')}>登录 ChatGPT</button
                            >
                        </div>
                        {#if auth === 'openai'}
                            <label
                                >模型<input
                                    type="text"
                                    bind:value={prefs.model}
                                    onchange={persist}
                                    placeholder="gpt-4.1-mini"
                                /></label
                            >
                            <label
                                >API Key<input
                                    type="password"
                                    autocomplete="off"
                                    spellcheck="false"
                                    bind:value={key}
                                    placeholder={account.saved ? '已保存，输入可替换' : 'sk-…'}
                                /></label
                            >
                            <p>
                                仅连接 api.openai.com，按 API 用量单独计费。验证通过后保存在 Windows 凭据管理器并启用。
                            </p>
                            <div class="actions">
                                {#if account.saved}<button
                                        disabled={busy}
                                        onclick={() => authorize('delete')}>删除密钥</button
                                    >{/if}
                                <button
                                    class="primary"
                                    disabled={busy || !key.trim()}
                                    onclick={() => authorize('save')}>{busy ? '验证中…' : '验证并启用'}</button
                                >
                            </div>
                        {:else}
                            <p>
                                通过官方 Codex 客户端在系统浏览器授权，使用账号的 Codex
                                额度，无需安装模型。授权后自动启用，和 API Key 可独立开关。
                            </p>
                            {#if !account.installed && !busy}<p class="error">
                                    未检测到 Codex 组件，请使用含 Codex 的测试包。
                                </p>{/if}
                            <div class="actions">
                                <button
                                    disabled={busy}
                                    onclick={() => authorize('status')}>刷新状态</button
                                >
                                <button
                                    class="primary"
                                    disabled={busy || !account.installed}
                                    onclick={() => authorize(account.logged ? 'logout' : 'login')}
                                    >{busy
                                        ? '等待授权…'
                                        : account.logged
                                          ? '退出 ChatGPT'
                                          : '使用 ChatGPT 登录'}</button
                                >
                            </div>
                        {/if}
                        {#if message}<p class="ok">{message}</p>{/if}
                    {:else}
                        <h2>{names[selected]}</h2>
                        <p>{descriptions[selected]}</p>
                        {#if selected === 'ollama'}<label
                                >本地模型<input
                                    type="text"
                                    bind:value={prefs.ollama}
                                    onchange={persist}
                                /></label
                            >{/if}
                    {/if}
                </section>
            {:else if tab === 4}
                <section>
                    <h2>历史记录</h2>
                    <div class="row">
                        <Search /><input
                            type="search"
                            placeholder="搜索原文或译文"
                            bind:value={search}
                        />
                        <button
                            disabled={!records.length}
                            onclick={() => {
                                if (confirm('确定清空所有历史记录？')) {
                                    records = [];
                                    localStorage.removeItem('history');
                                }
                            }}>清空历史</button
                        >
                    </div>
                    {#each records.filter((r) => (r.text + r.result)
                            .toLowerCase()
                            .includes(search.toLowerCase())) as item}
                        <article>
                            <div class="row">
                                <small>{names[item.provider]} · {new Date(item.time).toLocaleString()}</small><button
                                    title="移除记录"
                                    onclick={() => remove(item)}><Trash2 /></button
                                >
                            </div>
                            <p>{item.text}</p>
                            {item.result}
                        </article>
                    {:else}<p>{prefs.history ? '没有匹配的记录' : '本机记录已关闭。在常规设置中可开启。'}</p>{/each}
                </section>
            {:else}
                <section class="about">
                    <img
                        alt=""
                        src="/icon.svg"
                    />
                    <h2>Pot</h2>
                    <p>0.2.0 · 个人测试版</p>
                    <p>基于 Pot 与 Saladict 的开源设计 · GPL-3.0</p>
                </section>
            {/if}
            {#if problem}<p
                    class="error"
                    role="alert"
                >
                    {problem}
                </p>{/if}
        </main>
    </div>
</div>
