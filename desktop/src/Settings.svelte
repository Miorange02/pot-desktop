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
        Star,
        Info,
        Minus,
        X,
        Square,
        Trash2,
        Search,
    } from '@lucide/svelte';
    import { backup, parseBackup, mergeBackup, csv, anki } from './backup';
    import { languages } from './reader';
    import Services from './Services.svelte';
    import { serviceName } from './services';
    import { vocabulary, saveWords, speak, load, save, readHistory } from './preferences';
    const win = getCurrentWindow();
    const pages = [
        ['常规设置', LayoutGrid],
        ['翻译设置', Languages],
        ['快捷键设置', Keyboard],
        ['服务设置', Puzzle],
        ['历史记录', History],
        ['生词本', Star],
        ['关于', Info],
    ] as const;
    let tab = $state(3);
    let prefs = $state(load());
    let problem = $state('');
    let hotkeys = $state<string[]>([]);
    let edited = $state(-1);
    let records = $state(readHistory());
    let words = $state(vocabulary());
    let hideAnswers = $state(false);
    let search = $state('');
    let filtered = $derived(words.filter((w) => (w.text + w.result).toLowerCase().includes(search.toLowerCase())));
    let notice = $state('');
    let working = $state(false);
    let pending = $state<ReturnType<typeof parseBackup>>();
    let restoreKeys = $state(false);
    let picker = $state<HTMLInputElement>();
    async function exportFile(kind: 'settings' | 'csv' | 'anki') {
        if (working) return;
        working = true;
        problem = notice = '';
        try {
            const content =
                kind === 'settings' ? backup(prefs, hotkeys) : kind === 'csv' ? csv(filtered) : anki(filtered);
            const path = await invoke<string>('export_data', { kind, content });
            notice = '已导出到 ' + path;
        } catch (e) {
            problem = String(e);
        } finally {
            working = false;
        }
    }
    async function chooseFile() {
        if (!picker) return;
        const file = picker.files?.[0];
        picker.value = '';
        if (!file) return;
        problem = notice = '';
        pending = undefined;
        restoreKeys = false;
        try {
            if (file.size > 5 * 1024 * 1024) throw '配置文件超过 5 MB';
            pending = parseBackup(await file.text());
        } catch (e) {
            problem = e instanceof SyntaxError ? '文件不是有效的 JSON 配置' : String(e);
        }
    }
    async function restore() {
        if (!pending || working) return;
        working = true;
        problem = notice = '';
        try {
            const merged = mergeBackup(prefs, pending);
            if (restoreKeys) {
                await invoke('restore_hotkeys', { next: pending.hotkeys });
                hotkeys = [...pending.hotkeys];
            }
            save(merged);
            prefs = merged;
            pending = undefined;
            notice = '配置已导入。请在服务设置中核对启用状态和密钥。';
        } catch (e) {
            problem = String(e);
            hotkeys = await invoke<string[]>('hotkeys');
        } finally {
            working = false;
        }
    }
    function persist() {
        save(prefs);
    }
    function update(e: StorageEvent) {
        if (e.key === 'preferences') prefs = load();
        if (e.key === 'history') records = readHistory();
        if (e.key === 'vocabulary') words = vocabulary();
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
                disabled={working}
                class={tab === i ? 'current' : ''}
                onclick={() => {
                    tab = i;
                    pending = undefined;
                    notice = '';
                    search = '';
                    edited = -1;
                    problem = '';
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
                <section>
                    <h2>配置备份</h2>
                    <p>
                        导出偏好、快捷键和服务配置到程序旁的
                        PotExports。密钥栏、历史与生词不导出。自定义请求体和提示词会原样保存。
                    </p>
                    <input
                        hidden
                        type="file"
                        accept=".json"
                        bind:this={picker}
                        onchange={chooseFile}
                    />
                    <div class="actions">
                        <button
                            class="soft"
                            disabled={working || hotkeys.length !== 4}
                            onclick={() => exportFile('settings')}>导出配置</button
                        >
                        <button
                            class="soft"
                            disabled={working}
                            onclick={() => picker?.click()}>导入配置</button
                        >
                    </div>
                    {#if pending}
                        <p>
                            将合并 {pending.services.length} 项服务并恢复界面和翻译设置。保留本机已有的自定义配置，新导入的自定义服务默认关闭。请确认信任该文件。
                        </p>
                        <label
                            >同时恢复快捷键<input
                                type="checkbox"
                                disabled={working || pending.hotkeys.includes('')}
                                bind:checked={restoreKeys}
                            /></label
                        >
                        {#if restoreKeys}<p>{pending.hotkeys.join(' · ')}</p>{/if}
                        <div class="actions">
                            <button
                                disabled={working}
                                onclick={() => (pending = undefined)}>取消</button
                            ><button
                                class="primary"
                                disabled={working}
                                onclick={restore}>确认导入</button
                            >
                        </div>
                    {/if}
                    {#if notice}<p
                            class="ok"
                            role="status"
                        >
                            {notice}
                        </p>{/if}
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
                <Services {prefs} />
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
                                <small
                                    >{serviceName(item.provider, prefs.configs)} · {new Date(
                                        item.time
                                    ).toLocaleString()}</small
                                ><button
                                    title="移除记录"
                                    onclick={() => remove(item)}><Trash2 /></button
                                >
                            </div>
                            <p>{item.text}</p>
                            {item.result}
                        </article>
                    {:else}<p>{prefs.history ? '没有匹配的记录' : '本机记录已关闭。在常规设置中可开启。'}</p>{/each}
                </section>
            {:else if tab === 5}
                <section>
                    <div class="row">
                        <Search /><input
                            placeholder="搜索生词或释义"
                            type="search"
                            bind:value={search}
                        /><label
                            >隐藏释义<input
                                type="checkbox"
                                bind:checked={hideAnswers}
                            /></label
                        >
                    </div>
                    <div class="row">
                        <small>当前 {filtered.length} / {words.length} 条</small><span class="grow"></span>
                        <button
                            class="soft"
                            disabled={!filtered.length || working}
                            onclick={() => exportFile('csv')}>导出 CSV</button
                        >
                        <button
                            class="soft"
                            disabled={!filtered.length || working}
                            onclick={() => exportFile('anki')}>导出 Anki</button
                        >
                    </div>
                    <p>隐藏释义后点击原文查看答案。导出仅包含当前筛选结果。</p>
                    {#if notice}<p
                            class="ok"
                            role="status"
                        >
                            {notice}
                        </p>{/if}
                    {#key hideAnswers}
                        {#each filtered as word (word.time)}
                            <article>
                                <div class="row">
                                    <small>{word.name} · {new Date(word.time).toLocaleDateString()}</small>
                                    <span class="grow"></span><button
                                        onclick={() => speak(word.text, 'auto', prefs.rate)}>朗读</button
                                    >
                                    <button
                                        title="移出生词本"
                                        onclick={() => {
                                            words = words.filter((w) => w !== word);
                                            saveWords(words);
                                        }}><Trash2 /></button
                                    >
                                </div>
                                <details open={!hideAnswers}>
                                    <summary>{word.text}</summary>
                                    <p>{word.result}</p>
                                </details>
                            </article>
                        {:else}<p>
                                {words.length ? '没有匹配的词条' : '点击翻译卡片下方的星标收藏单词与释义。'}
                            </p>{/each}
                    {/key}
                </section>
            {:else}
                <section class="about">
                    <img
                        alt=""
                        src="/icon.svg"
                    />
                    <h2>Pot</h2>
                    <p>0.3.1 · 个人测试版</p>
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
