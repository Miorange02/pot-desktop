<script lang="ts">
    import { invoke } from '@tauri-apps/api/core';
    import {
        Activity,
        ArrowLeft,
        Plus,
        SlidersHorizontal,
        ChevronRight,
        Trash2,
        Search,
        Check,
    } from '@lucide/svelte';
    import { tick } from 'svelte';
    import PluginEditor from './PluginEditor.svelte';
    import {extension,pluginNames,sites} from './services';
    import {scopes,dictionary} from './routing';
    import {extract} from "./dictionary";
    import { catalog, serviceName, logo, defaults, custom, protocols, type Config } from './services';
    import ServiceOrder from './ServiceOrder.svelte';
    import { toggle, type Preferences } from './preferences';
    let { prefs,diagnostics }: { prefs: Preferences;diagnostics:()=>void } = $props();
    function available(id:string){
        const seen=new Set([selected]);
        let next:string|undefined=id;
        while(next){
            if(seen.has(next))return false;
            seen.add(next);
            next=prefs.configs[next]?.after;
        }
        return true;
    }
    let view = $state<'list' | 'catalog' | 'edit'|'plugin'>('list');
    let upload=$state<HTMLInputElement>(),file=$state<File>();
    let installed=$derived(Object.keys(prefs.configs).filter(p=>extension(p)&&prefs.configs[p].manifest?.kind!=='translate'));
    let filter = $state('全部'),
        query = $state(''),
        selected = $state(''),
        secret = $state(''),
        error = $state(''),
        notice = $state('');
    let busy = $state(false),
        deleting = $state(false),
        clearKey = $state(false);
    let draft = $state<Config>({});
    let spec = $derived(catalog[selected]);
    let added = $derived(prefs.order.includes(selected));
    let isCustom = $derived(custom(selected));
    let ai = $derived(spec?.group === 'AI' || (isCustom && !['deeplx', 'json'].includes(draft.protocol!)));
    let options = $derived(
        Object.entries(catalog).filter(
            ([id, item]) =>
                (filter === '全部' || item.group === filter || (filter === '免密钥' && item.free)) &&
                (id + ' ' + item.name).toLowerCase().includes(query.trim().toLowerCase())
        )
    );
    function go(page: typeof view) {
        view = page;
        error = notice = secret = '';
        deleting = clearKey = false;
        void tick().then(() => document.querySelector('main')?.scrollTo(0, 0));
    }
    function edit(id: string) {
        selected = id;
        if(extension(id)){file=undefined;go('plugin');return}
        draft = {scope:'auto',after:'',site:'',...defaults(id), ...prefs.configs[id] };
        go('edit');
    }
    function config() {
        const c = { ...draft, hasKey: !!secret.trim() || (!!draft.hasKey && !clearKey) };
        if (isCustom) {
            c.name = c.name?.trim();
            if (!c.name) throw '请填写服务名称';
            c.url = c.url?.trim();
            if (!c.url) throw '请输入接口地址';
            if (c.protocol === 'json') {
                try {
                    JSON.parse(c.body || '');
                } catch {
                    throw '请检查 JSON 请求体';
                }
            }
        }
        if (selected === 'deepl_cloud') {
            const url = c.url?.trim() || '';
            if (url !== (prefs.configs[selected]?.url || '') && draft.hasKey && !secret.trim())
                throw '接口已更改，请重新输入密钥';
            if (url) c.url = url;
            else delete c.url;
        }
        if (ai && !c.model?.trim()) throw '请填写模型名称';
        if (spec?.app && !c.app?.trim()) throw '请填写 ' + spec.app;
        if (!isCustom && !spec?.free && !c.hasKey) throw '请填写密钥';
        if(c.after&&!available(c.after))throw '备用服务不可循环';
        if(c.scope==='manual')delete c.after;
        if(!c.after)delete c.after;
        if(!c.site)delete c.site;
        if(c.temperature==null)delete c.temperature;
        return c;
    }
    async function act(action: 'save' | 'test' | 'delete') {
        if (busy) return;
        error = notice = '';
        busy = true;
        try {
            if (action === 'delete') {
                await invoke('account', { action, provider: selected, config: {}, key: null });
                prefs.order = prefs.order.filter((p) => p !== selected);
                delete prefs.configs[selected];
                for(const cfg of Object.values(prefs.configs)){
                    if(cfg.after===selected){delete cfg.after;cfg.scope='manual'}
                }
                toggle(prefs, selected, false);
            } else {
                const c = config();
                const args = { provider: selected, config: c, key: secret.trim() };
                if (action === 'test') {
                    notice =
                        '测试成功 · ' + extract(selected, await invoke<string>('test_service', {...args,config:{...c,network:prefs.network},sentence:false})).slice(0, 120);
                    return;
                }
                c.revision = Date.now();
                await invoke('account', { ...args, action });
                if (!added) prefs.order.push(selected);
                prefs.configs[selected] = c;
                toggle(prefs, selected, true);
            }
            go('list');
        } catch (e) {
            error = String(e);
        } finally {
            busy = false;
        }
    }
</script>

{#if view === 'list'}
    <section>
        <div class="row service-bar">
            <h2>翻译服务</h2>
            <span class="grow"></span>
            <button
                class="soft"
                onclick={() => edit('custom-' + crypto.randomUUID())}><SlidersHorizontal />自定义服务</button
            >
            <button
                class="primary"
                onclick={() => {
                    query = '';
                    filter = '全部';
                    go('catalog');
                }}><Plus />添加内置服务</button
            >
        </div>
        <div class="row"><p>拖动左侧手柄排序，点击名称配置服务。</p><button class="diagnostics" onclick={diagnostics}><Activity/>检测服务</button></div>
        {#if prefs.network==='offline'}<p class="ok">仅离线模式已开启，在线服务已暂停。</p>{/if}
        <ServiceOrder {prefs} {edit}/>
    </section>
    {#if prefs.order.length <= 5}
        <section>
            <h2>快速添加</h2>
            <div class="directory">
                {#each ['local', 'google', 'bing_dict', 'cambridge_dict', 'niutrans', 'chatglm', 'deepseek_cloud', 'bing'].filter((id) => !prefs.order.includes(id)).slice(0,6) as id}
                    <button
                        class="tile"
                        onclick={() => edit(id)}
                        ><img
                            src={logo(id)}
                            alt=""
                        /><span>{catalog[id].name}</span><Plus /></button
                    >
                {/each}
            </div>
        </section>
    {/if}
    <section>
        <div class="row">
            <h2>Pot / Saladict 插件</h2>
            <input hidden type="file" accept=".potext" bind:this={upload} onchange={()=>{
                file=upload?.files?.[0];if(upload)upload.value='';
                if(file){selected='';go('plugin')}
            }}/>
            <button class="soft" onclick={()=>upload?.click()}><Plus/>导入 .potext</button>
        </div>
        <p>支持轻量翻译、文字提取、发音和收藏脚本。不支持读写文件、数据库和启动外部程序。</p>
        {#each installed as id}
            <div class="service">
                <button class="pick" onclick={()=>edit(id)}>{serviceName(id,prefs.configs)}<ChevronRight/></button>
                <small>{pluginNames[prefs.configs[id].manifest!.kind]}</small>
            </div>
        {/each}
    </section>
{:else if view==='plugin'}
    <PluginEditor {prefs} {file} provider={selected||undefined} done={()=>{file=undefined;go('list')}}/>
{:else if view === 'catalog'}
    <section>
        <div class="row">
            <button
                title="返回服务列表"
                onclick={() => go('list')}><ArrowLeft /></button
            >
            <h2>添加内置服务</h2>
            <span class="grow"></span><Search /><input
                type="search"
                placeholder="搜索服务"
                bind:value={query}
            />
        </div>
        <div class="row filters">
            {#each ['全部', '免密钥', '翻译', '词典', 'AI'] as f}<button
                    class={filter === f ? 'current' : ''}
                    onclick={() => (filter = f)}>{f}</button
                >{/each}<span class="grow"></span><small>{options.length} 项</small>
        </div>
        <div class="directory">
            {#each options as [id, item]}
                <button
                    class="tile"
                    onclick={() => edit(id)}
                    ><img
                        src={logo(id)}
                        alt=""
                    /><span
                        >{item.name}<small>{item.offline?'离线':id==='google'?'免密钥 · 实验':item.free ? '免密钥' : item.app ? '应用 ID + 密钥' : 'API Key'}</small
                        ></span
                    >{#if prefs.order.includes(id)}<Check class="ok" />{:else}<Plus />{/if}</button
                >
            {:else}<p>没有匹配的服务</p>{/each}
        </div>
    </section>
{:else}
    <section>
        <div class="row">
            <button
                title="返回"
                disabled={busy}
                onclick={() => go(!added && !isCustom ? 'catalog' : 'list')}><ArrowLeft /></button
            ><img
                width="24"
                src={logo(selected)}
                alt=""
            />
            <h2>{isCustom ? '自定义服务' : spec.name}</h2>
            <span class="grow"></span>
            {#if added}<button
                    class="error"
                    disabled={busy}
                    onclick={() => (deleting = !deleting)}><Trash2 />移除服务</button
                >{/if}
        </div>
        {#if deleting}
            <p>将移除服务并删除对应密钥。已收藏的词条和历史记录会保留。</p>
            <div class="actions">
                <button onclick={() => (deleting = false)}>取消</button><button
                    class="error"
                    onclick={() => act('delete')}>确认移除</button
                >
            </div>
        {:else}
            <fieldset
                disabled={busy}
                oninput={() => {
                    error = notice = '';
                }}
            >
                {#if isCustom}
                    <label
                        >名称<input
                            type="text"
                            maxlength="32"
                            placeholder="例如 我的翻译"
                            bind:value={draft.name}
                        /></label
                    >
                    <label
                        >接口类型<select bind:value={draft.protocol}
                            >{#each Object.entries(protocols) as [key, value]}<option value={key}>{value}</option
                                >{/each}</select
                        ></label
                    >
                {/if}
                {#if isCustom || selected === 'deepl_cloud'}
                    <label>
                        {isCustom ? '完整接口地址' : 'DeepL API 地址'}
                        <input type="text" bind:value={draft.url} spellcheck="false"
                            placeholder={isCustom?'https://example.com/v1/chat/completions':'留空自动选择 Free 或 Pro'} />
                    </label>
                    {#if selected==='deepl_cloud'}
                        <p>可填站点根地址或完整翻译接口地址。根地址自动补 /v2/translate。自定义站点将收到密钥和原文，请只填写可信地址。</p>
                    {/if}
                    <p>使用 HTTPS，本机支持 HTTP。地址不含查询参数。更换地址或协议后请重新填写密钥。</p>
                {:else if spec.offline}
                    <p>本机 ECDICT 精简词库，约 8 万条英汉释义，支持常见变形。无需网络。</p>
                {:else if spec.free}
                    <p>
                        {spec.group === '词典'
                            ? '选取单词或短语时查询在线词典。'
                            : '使用网页翻译接口，服务可用性可能变化。'}无需填写密钥。
                    </p>
                {:else if spec.url}<p>直连 {new URL(spec.url).hostname}，使用你自己的 API 额度。</p>{/if}
                {#if sites[selected]}
                    <label>{spec.name}站点<select bind:value={draft.site}>
                        {#each Object.entries(sites[selected]) as [value,host]}<option {value}>{host}</option>{/each}
                    </select></label>
                    <p>{selected==='google'?'部分网络需要代理。可在「网络检测」中设置代理、试用另一站点。':'支持中英互查。如遇验证页，可切换站点或选用离线词典。'}</p>
                {/if}
                <label>查询范围<select bind:value={draft.scope}>
                    {#each Object.entries(scopes) as [value,label]}
                        <option {value}>{value==='auto'?label+(dictionary(selected)?' · 单词和短语':' · 全部'):label}</option>
                    {/each}
                </select></label>
                {#if draft.scope!=='manual'&&prefs.order.some(available)}
                    <label>何时查询<select bind:value={draft.after}>
                        <option value="">与其他服务同时查询</option>
                        {#each prefs.order.filter(available) as p}<option value={p}>{serviceName(p,prefs.configs)}失败时</option>{/each}
                    </select></label>
                    {#if draft.after}<p>仅在指定服务请求失败且本服务符合查询范围时自动查询。主服务停用或跳过时可手动点开。</p>{/if}
                {/if}
                {#if ai || draft.protocol === 'json'}<label
                        >模型<input
                            type="text"
                            bind:value={draft.model}
                            placeholder={draft.protocol === 'json' ? '可选' : '输入模型名称'}
                        /></label
                    >{/if}
                {#if spec?.app}<label
                        >{spec.app}<input
                            type="text"
                            bind:value={draft.app}
                        /></label
                    >{/if}
                {#if selected === 'baidu_field'}<label
                        >翻译领域<select bind:value={draft.domain}
                            >{#each Object.entries( { it: '信息技术', finance: '金融', machinery: '机械', senimed: '生物医药', novel: '小说', academic: '学术', aerospace: '航空航天', wiki: '百科', news: '新闻', law: '法律', contract: '合同' } ) as [code, label]}<option
                                    value={code}>{label}</option
                                >{/each}</select
                        ></label
                    >{/if}
                {#if !spec?.free}
                    <label
                        >{spec?.app ? '应用密钥' : 'API Key'}<input
                            type="password"
                            autocomplete="off"
                            spellcheck="false"
                            bind:value={secret}
                            placeholder={draft.hasKey && !clearKey
                                ? '已保存，留空以沿用'
                                : isCustom
                                  ? '可选'
                                  : '请输入密钥'}
                        /></label
                    >
                    {#if isCustom && draft.hasKey && !secret}<label
                            >清除现有密钥<input
                                type="checkbox"
                                bind:checked={clearKey}
                            /></label
                        >{/if}
                    <p>密钥仅存于当前电脑的 Windows 凭据管理器。</p>
                {/if}
                {#if ai}
                    {#if ['chat', 'responses', 'claude'].includes(spec?.protocol || draft.protocol || '')}
                        <label
                            >流式显示译文<input
                                type="checkbox"
                                bind:checked={draft.stream}
                            /></label
                        >
                    {/if}
                    <label>温度<input type="number" min="0" max={ (spec?.protocol || draft.protocol)==='claude'?1:2} step="0.1" placeholder="留空使用模型默认值" bind:value={draft.temperature}/></label>
                    <label
                        >翻译提示词<textarea
                            rows="3"
                            bind:value={draft.prompt}
                            placeholder={'留空使用默认翻译指令，可引用 {source} 和 {target}'}
                        ></textarea></label
                    >
                {:else if draft.protocol === 'json'}
                    <label
                        >认证头<select bind:value={draft.auth}
                            ><option value="bearer">Authorization · Bearer</option><option value="x-api-key"
                                >X-API-Key</option
                            ></select
                        ></label
                    >
                    <label
                        >JSON 请求体<textarea
                            rows="4"
                            bind:value={draft.body}
                        ></textarea></label
                    >
                    <p>{'用 {text}、{source}、{target}、{model} 填充字符串。请勿在请求体中填写密钥。'}</p>
                    <label
                        >结果路径<input
                            type="text"
                            bind:value={draft.pointer}
                            placeholder="/data/0/text"
                        /></label
                    >
                {/if}
                <p>{spec?.offline?'测试在本机查询 hello。':'测试只发送 hello，可能消耗服务额度。'}保存后立即启用。</p>
                <div class="actions">
                    <button
                        class="soft"
                        disabled={!spec?.offline&&prefs.network==='offline'}
                        onclick={() => act('test')}>测试连接</button
                    ><button
                        class="primary"
                        onclick={() => act('save')}>{busy ? '处理中…' : '保存并启用'}</button
                    >
                </div>
            </fieldset>
        {/if}
        {#if notice}<p class="ok">{notice}</p>{/if}
        {#if error}<p
                role="alert"
                class="error"
            >
                {error}
            </p>{/if}
    </section>
{/if}

<style>
.diagnostics{flex-shrink:0;color:var(--accent);font-size:13px;}
</style>
