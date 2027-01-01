<script lang="ts">
    import { onMount } from 'svelte';
    import { version } from '../package.json';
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
        ScanText,Volume2,Activity,
    } from '@lucide/svelte';
    import { backup, parseBackup, mergeBackup, csv, anki,supportedHotkeyCount } from './backup';
    import { languages } from './reader';
    import Services from './Services.svelte';
    import { plugins } from './services';
    import { vocabulary, saveWords, load, save } from './preferences';
    import HistoryList from './HistoryList.svelte';
    import WordShelf from './WordShelf.svelte';
    import MediaSettings from './MediaSettings.svelte';
    import Network from './Network.svelte';
    import {stop,speechError} from './speech';
    const win = getCurrentWindow();
    const pages = [
        ['常规设置', LayoutGrid],
        ['翻译设置', Languages],
        ['快捷键设置', Keyboard],
        ['服务设置', Puzzle],
        ['历史记录', History],
        ['生词本', Star],
        ['文字提取',ScanText],
        ['发音',Volume2],
        ['网络检测',Activity],
        ['关于', Info],
    ] as const;
    let tab = $state(3);
    let prefs = $state(load());
    let startup = $state(false), changingStartup = $state(false), startupError = $state('');
    let checking = $state(false), updateMessage = $state('');
    async function setStartup(enabled: boolean | null) {
        changingStartup = true;
        startupError = '';
        try {
            startup = await invoke<boolean>('startup', { enabled });
        } catch (err) {
            startupError = String(err);
        } finally {
            changingStartup = false;
        }
    }
    async function checkUpdate() {
        if (checking || prefs.network === 'offline') return;
        checking = true;
        updateMessage = '';
        try {
            const result = await invoke<{version:string; newer:boolean}>('check_update', {network: prefs.network});
            updateMessage = result.newer ? '发现新版本 '+result.version+'，请前往 GitHub 发布页下载。' : '已是最新版本';
        } catch (err) {
            updateMessage = String(err);
        } finally {
            checking = false;
        }
    }
    async function openReleases() {
        try { await invoke('open_releases'); }
        catch (err) { problem = String(err); }
    }
    let problem = $state('');
    let hotkeys = $state<string[]>([]);
    let edited = $state(-1);
    let paused=$state(false),active=$state<boolean[]>([]);
    const commands=['划词翻译','输入翻译','文字提取','截图翻译','翻译剪贴板','历史记录','生词本','偏好设置','暂停 / 恢复'];
    function navigate(i:number){
        if(i<0||i>=pages.length)return;
        stop();
        tab=i;
        pending=undefined;
        notice=search=problem='';
        edited=-1;
        document.querySelector('main')?.scrollTo(0,0);
    }
    async function navigatePending(){
        const name=await invoke<string|null>('take_page');
        if(name)navigate(pages.findIndex(p=>p[0]===name));
    }
    async function status(){
        const result=await invoke<{active:boolean[];paused:boolean}>('shortcut_status');
        active=result.active;
        paused=result.paused;
        if(paused)edited=-1;
    }
    let words = $state(vocabulary());
    let collectors=$derived(plugins(prefs.configs,'collection'));
    async function collect(id:string,word:(typeof words)[number]){
        if(working||prefs.network==='offline')return;
        const item=prefs.configs[id];
        if(!confirm('将此条原文和释义发送给 '+item.name+(item.url?' ('+item.url+')':'')+'？'))return;
        working=true;problem=notice='';
        try{
            await invoke('collect_word',{provider:id,config:{...item,network:prefs.network},text:word.text,result:word.result});
            notice='已发送到 '+item.name;
        }catch(e){problem=String(e)}
        finally{working=false}
    }
    let hideAnswers = $state(false);
    let search = $state('');
    let filtered = $derived(words.filter((w) => (w.text + w.result + (w.context||'')).toLowerCase().includes(search.toLowerCase())));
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
                hotkeys = await invoke<string[]>('hotkeys');await status();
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
        if (e.key === 'preferences') {
            const next=load();
            if(next.network!==prefs.network||next.speechMode!==prefs.speechMode)stop();
            prefs=next;
        }
        if (e.key === 'vocabulary') words = vocabulary();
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
        await setHotkey(i,combo);
    }
    async function setHotkey(i:number,combo:string){
        edited=-1;
        if(working||paused)return;
        working=true;
        try {
            await invoke('set_hotkey', { index: i, key: combo });
            hotkeys[i] = combo;
            problem = '';
        } catch (e) {
            problem = String(e);
        }finally{working=false;await status()}
    }
    onMount(() => {
        void setStartup(null);
        void invoke<string[]>('hotkeys').then((v) => (hotkeys = v));
        const pending=win.listen('settings-page',navigatePending);
        const changes=win.listen('shortcut-status',status);
        void pending.then(navigatePending);
        void changes.then(status);
        return ()=>{stop();void pending.then(f=>f());void changes.then(f=>f())};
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
                src="/icon.png"
                alt="pico"
                draggable="false"
            />
        </div>
        {#each pages as [name, Icon], i}
            <button
                disabled={working}
                class={tab === i ? 'current' : ''}
                onclick={()=>navigate(i)}><Icon />{name}</button
            >
        {/each}
    </aside>
    <div class="pane">
        <header data-tauri-drag-region>
            <span data-tauri-drag-region>{pages[tab][0]}</span><small data-tauri-drag-region>pico {version}</small><span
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
            {#if $speechError}<div class="speech-alert" role="alert">{$speechError}</div>{/if}
            {#if tab === 0}
                <section>
                    <h2>启动</h2>
                    <label>开机自启动<input type="checkbox" checked={startup} disabled={changingStartup}
                        onchange={(e) => {
                            const enabled = e.currentTarget.checked;
                            e.currentTarget.checked = startup;
                            void setStartup(enabled);
                        }} /></label>
                    {#if startupError}<p class="error">{startupError}</p>
                    {:else}<p>登录 Windows 后在托盘运行。只启动当前这份 pico。</p>{/if}
                </section>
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
                    <h2>本机数据</h2>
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
                        picoExports。密钥栏、代理、插件、语音与识别接口、历史和生词不导出。自定义请求体和提示词会原样保存。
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
                            disabled={working || !supportedHotkeyCount(hotkeys.length)}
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
                                disabled={working || paused}
                                bind:checked={restoreKeys}
                            /></label
                        >
                        {#if restoreKeys}<p>{pending.hotkeys.map(k=>k||'未设置').join(' · ')}</p>{/if}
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
                <section>
                    <h2>单词、短语和句子</h2>
                    <label>英文短语最多包含<select bind:value={prefs.phraseLimit} onchange={()=>queueMicrotask(persist)}>{#each [2,3,4,5,6,7,8] as n}<option value={n}>{n} 个词</option>{/each}</select></label>
                    <p>默认查词典和翻译单词、短语。句子只走翻译。句末标点、换行和常见英文句型优先判断为句子。中文四字以内通常按词条处理。</p>
                    <label>收藏选词时保留原句<input type="checkbox" bind:checked={prefs.keepContext} onchange={()=>queueMicrotask(persist)}/></label>
                    <p>在翻译窗的原文框里选中一个词，按 Ctrl+Enter 查询，Alt+← 返回。开启后会保存选词附近的原句片段，导出时一并带上。</p>
                    <p>例如 look up 算短语，How are you 算句子。可在翻译窗改本次判断，或按服务选择适用范围。</p>
                    <div class="actions"><button class="soft" onclick={()=>navigate(3)}>按服务设置</button></div>
                </section>
            {:else if tab === 2}
                <section>
                    <h2>全局快捷键</h2>
                    {#if paused}<p class="error">快捷键已暂停。{hotkeys[8]&&active[8]?'按 '+hotkeys[8]+' 或从托盘菜单恢复。':'请从托盘菜单恢复。'}</p>{/if}
                    {#each commands as label,i}
                        <div class="row">
                            {label}<span class="grow"></span>
                            {#if hotkeys[i]&&active[i]===false&&!paused}<small class="error">注册冲突</small>{/if}
                            <button class="key" disabled={working||paused||!hotkeys.length} aria-label={label+'快捷键'}
                                onkeydown={e=>capture(e,i)}
                                onblur={()=>edited=-1}
                                onclick={()=>{edited=i;problem=''}}>{edited===i?'请按组合键…':hotkeys[i]||'未设置'}</button>
                            <button title={'清除'+label+'快捷键'} disabled={working||paused||!hotkeys[i]} onclick={()=>setHotkey(i,'')}><X/></button>
                        </div>
                    {/each}
                    <p>点击按键框后按新组合键，Esc 取消，右侧 × 解除绑定。划词翻译在未取到选区时打开空白输入框。只有主动选择「翻译剪贴板」才会读取剪贴板原文。</p>
                </section>
            {:else if tab === 3}
                <Services {prefs} diagnostics={()=>navigate(8)} />
            {:else if tab === 4}
                <HistoryList {prefs}/>
            {:else if tab === 5}
                <WordShelf {prefs} {filtered} total={words.length} bind:search bind:hideAnswers
                    {collectors} {working} {notice} {collect} {exportFile}
                    remove={(word) => {
                        words = words.filter((w) => w !== word);
                        saveWords(words);
                    }}/>
            {:else if tab===6||tab===7}
                {#key tab}<MediaSettings {prefs} speech={tab===7}/>{/key}
            {:else if tab===8}
                <Network {prefs}/>
            {:else}
                <section class="about">
                    <img
                        alt=""
                        src="/icon.png"
                    />
                    <h2>pico</h2>
                    <p>Windows x64 · {version}</p>
                    <div class="update-buttons">
                        <button class="primary" disabled={checking || prefs.network==='offline'} onclick={checkUpdate}>
                            {checking ? '正在检查…' : '检查更新'}
                        </button>
                        <button class="soft" onclick={openReleases}>GitHub 发布页</button>
                    </div>
                    {#if prefs.network==='offline'}
                        <p>仅离线模式下无法检查更新</p>
                    {:else if updateMessage}
                        <p role="status">{updateMessage}</p>
                    {:else}
                        <p>仅在点击时查询 GitHub，不会自动下载安装。</p>
                    {/if}
                    <p>基于 Pot 与 Saladict 的开源设计 · GPL-3.0</p>
                    <p>内置 ECDICT 精简英汉词库 · MIT</p>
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
