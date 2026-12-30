<script lang="ts">
    import { invoke } from '@tauri-apps/api/core';
    import {
        ArrowUp,
        ArrowDown,
        ArrowLeft,
        Plus,
        SlidersHorizontal,
        ChevronRight,
        Trash2,
        Search,
        Check,
    } from '@lucide/svelte';
    import { tick } from 'svelte';
    import { catalog, serviceName, logo, defaults, custom, protocols, extract, type Config } from './services';
    import { toggle, reorder, type Preferences } from './preferences';
    let { prefs }: { prefs: Preferences } = $props();
    let view = $state<'list' | 'catalog' | 'edit'>('list');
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
        draft = { ...defaults(id), ...prefs.configs[id] };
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
        if (ai && !c.model?.trim()) throw '请填写模型名称';
        if (spec?.app && !c.app?.trim()) throw '请填写 ' + spec.app;
        if (!isCustom && !spec?.free && !c.hasKey) throw '请填写密钥';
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
                toggle(prefs, selected, false);
            } else {
                const c = config();
                const args = { provider: selected, config: c, key: secret.trim() };
                if (action === 'test') {
                    notice =
                        '测试成功 · ' + extract(selected, await invoke<string>('test_service', args)).slice(0, 120);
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
        <p>已启用的服务并行接收原文。点击名称配置，使用箭头排序。</p>
        {#each prefs.order as p, i (p)}
            <div class="service">
                <button
                    class="pick"
                    onclick={() => edit(p)}
                    ><img
                        src={logo(p)}
                        alt=""
                    /><span>{serviceName(p, prefs.configs)}</span><ChevronRight /></button
                >
                <small>{custom(p) ? '自定义' : catalog[p].group}</small>
                <button
                    title="上移"
                    disabled={!i}
                    onclick={() => reorder(prefs, p, prefs.order[i - 1])}><ArrowUp /></button
                >
                <button
                    title="下移"
                    disabled={i === prefs.order.length - 1}
                    onclick={() => reorder(prefs, p, prefs.order[i + 1])}><ArrowDown /></button
                >
                <input
                    type="checkbox"
                    aria-label={'启用' + serviceName(p, prefs.configs)}
                    checked={prefs.enabled.includes(p)}
                    onchange={(e) => toggle(prefs, p, e.currentTarget.checked)}
                />
            </div>
        {:else}<p>尚未添加服务。</p>{/each}
    </section>
    {#if prefs.order.length <= 2}
        <section>
            <h2>快速添加</h2>
            <div class="directory">
                {#each ['google', 'bing_dict', 'cambridge_dict', 'ecdict', 'openai', 'deepseek_cloud'].filter((id) => !prefs.order.includes(id)) as id}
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
                        >{item.name}<small>{item.free ? '免密钥' : item.app ? '应用 ID + 密钥' : 'API Key'}</small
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
                {#if isCustom || selected === 'lingva'}
                    <label
                        >{isCustom ? '完整接口地址' : 'Lingva 站点'}<input
                            type="text"
                            bind:value={draft.url}
                            placeholder="https://example.com/v1/chat/completions"
                        /></label
                    >
                    <p>
                        使用 HTTPS，本机支持 HTTP。地址不含查询参数。{isCustom
                            ? '更换地址或协议后请重新填写密钥。'
                            : ''}
                    </p>
                {:else if spec.free}
                    <p>
                        {spec.group === '词典'
                            ? '选取单词或短语时查询在线词典。'
                            : '使用网页翻译接口，服务可用性可能变化。'}无需填写密钥。
                    </p>
                {:else if spec.url}<p>直连 {new URL(spec.url).hostname}，使用你自己的 API 额度。</p>{/if}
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
                <p>测试只发送 hello，可能消耗服务额度。保存后立即启用。</p>
                <div class="actions">
                    <button
                        class="soft"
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
