<script lang="ts">
    import { ArrowRight, ChevronLeft, ChevronRight, Copy, Check, Trash2, X, History } from '@lucide/svelte';
    import { tick } from 'svelte';
    import { changeHistory, readHistory, type Preferences, type HistoryEntry } from './preferences';
    import { logo, serviceName, catalog } from './services';
    import { languages } from './reader';
    import { stop, speechError } from './speech';
    import Speak from './Speak.svelte';
    import LibrarySearch from './LibrarySearch.svelte';

    let { prefs }: { prefs: Preferences } = $props();
    let records = $state.raw(readHistory());
    let query = $state(''),
        requested = $state(1);
    const limit = 20;
    let filtered = $derived.by(() => {
        const token = query.trim().toLowerCase();
        return token
            ? records.filter((r) => r.text.toLowerCase().includes(token) || r.result.toLowerCase().includes(token))
            : records;
    });
    let pages = $derived(Math.max(1, Math.ceil(filtered.length / limit)));
    let page = $derived(Math.min(requested, pages));
    let start = $derived((page - 1) * limit);
    let list: HTMLDivElement, dialog: HTMLDialogElement;
    let selected = $state.raw<HistoryEntry>();
    let text = $state(''),
        result = $state(''),
        problem = $state(''),
        copied = $state('');
    let dirty = $derived(selected && (text !== selected.text || result !== selected.result));
    const clock = new Intl.DateTimeFormat('zh-CN', {
        month: '2-digit',
        day: '2-digit',
        hour: '2-digit',
        minute: '2-digit',
        hour12: false,
    });
    const icon = (id: string) => (catalog[id] ? logo(id) : '/icon.png');
    const name = (id: string) => serviceName(id, prefs.configs);
    function route(item: HistoryEntry) {
        return item.target
            ? [item.source && item.source !== 'auto' ? languages[item.source] : '自动', languages[item.target]]
            : null;
    }
    function jump(index: number) {
        requested = Math.min(pages, Math.max(1, index));
        list.scrollTop = 0;
    }
    $effect(() => {
        query;
        requested = 1;
        if (list) list.scrollTop = 0;
    });
    async function inspect(item: HistoryEntry) {
        stop();
        selected = item;
        text = item.text;
        result = item.result;
        copied = problem = '';
        await tick();
        if (dialog?.isConnected) dialog.showModal();
    }
    async function copy(field: 'text' | 'result') {
        const item = selected;
        const value = field === 'text' ? text : result;
        try {
            await navigator.clipboard.writeText(value);
            if (item === selected) copied = field;
        } catch {
            if (item === selected) problem = '无法访问剪贴板，请手动复制';
        }
    }
    function commit(remove = false) {
        if (!selected) return;
        try {
            records = changeHistory(selected, remove ? undefined : { text, result });
            dialog.close();
        } catch (e) {
            problem = e instanceof Error ? e.message : '无法写入历史记录';
        }
    }
</script>

<svelte:window
    onstorage={(e) => {
        if (e.key === 'history' || !e.key) records = readHistory();
    }}
/>
<div class="history-view">
    <LibrarySearch
        bind:value={query}
        placeholder="搜索原文或译文"
        total={records.length}
        count={filtered.length}
    />
    <div
        class="records"
        bind:this={list}
    >
        {#each filtered.slice(start, start + limit) as item}
            {const pair = $derived(route(item))}
            <button
                class="record"
                onclick={() => inspect(item)}
                aria-haspopup="dialog"
            >
                <img
                    src={icon(item.provider)}
                    alt={name(item.provider)}
                    title={name(item.provider)}
                />
                <span
                    class="original"
                    dir="auto">{item.text}</span
                >
                <small class="direction">{pair?.[0] ?? ''}<ArrowRight size={13} />{pair?.[1] ?? ''}</small>
                <span
                    class="translation"
                    dir="auto">{item.result}</span
                >
                <small
                    class="date"
                    title={new Date(item.time).toLocaleString('zh-CN', { hour12: false })}>{clock.format(item.time)}</small
                >
            </button>
        {:else}
            <div class="blank">
                <History size={26} />
                {records.length
                    ? '没有匹配的记录'
                    : prefs.history
                      ? '还没有翻译记录'
                      : '历史记录已关闭，可在常规设置中开启'}
            </div>
        {/each}
    </div>
    <footer class="pages">
        <button
            disabled={page === 1}
            title="上一页"
            onclick={() => jump(page - 1)}><ChevronLeft /></button
        >
        {#each Array(Math.min(5, pages)) as _, i}
            {const number = $derived(Math.max(1, Math.min(page - 2, pages - 4)) + i)}
            <button
                aria-current={page === number ? 'page' : undefined}
                onclick={() => jump(number)}>{number}</button
            >
        {/each}
        <button
            disabled={page === pages}
            title="下一页"
            onclick={() => jump(page + 1)}><ChevronRight /></button
        >
        <button
            class="clear"
            disabled={!records.length}
            onclick={() => {
                if (confirm('确定清空所有历史记录？')) {
                    localStorage.removeItem('history');
                    records = [];
                    query = '';
                    jump(1);
                }
            }}><Trash2 />清空历史</button
        >
    </footer>
</div>
<dialog
    aria-label="历史详情"
    bind:this={dialog}
    onclose={(event) => {
        // The close event may arrive after reopening or leaving the history page.
        const closed = event.currentTarget;
        if (!closed.isConnected || closed.open) return;
        stop();
        selected = undefined;
    }}
>
    {#if selected}
        <header>
            <img
                src={icon(selected.provider)}
                alt=""
            /><strong>{name(selected.provider)}</strong>
            <small>{new Date(selected.time).toLocaleString('zh-CN', { hour12: false })}</small>
            <button
                title="关闭详情"
                onclick={() => dialog.close()}><X /></button
            >
        </header>
        <div class="fields">
            {#each ['text', 'result'] as field}
                {const isText = $derived(field === 'text')}
                {const label = $derived(isText ? '原文' : '译文')}
                {const lang = $derived(isText ? selected.source : selected.target)}
                <div class="field-label">
                    {label}
                    {#if lang}<small>{lang === 'auto' ? '自动检测' : languages[lang]}</small>{/if}
                    <span class="grow"></span>
                    <Speak
                        id={'history-' + field}
                        title={'朗读' + label}
                        text={isText ? text : result}
                        lang={lang ?? 'auto'}
                        {prefs}
                    />
                    <button
                        title={'复制' + label}
                        onclick={() => copy(isText ? 'text' : 'result')}
                    >
                        {#if copied === field}<Check />{:else}<Copy />{/if}
                    </button>
                </div>
                {#if isText}
                    <textarea
                        aria-label="历史原文"
                        bind:value={text}
                        dir="auto"
                        oninput={() => (copied = '')}
                    ></textarea>
                {:else}
                    <textarea
                        aria-label="历史译文"
                        bind:value={result}
                        dir="auto"
                        oninput={() => (copied = '')}
                    ></textarea>
                {/if}
            {/each}
            {#if problem || $speechError}<div
                    class="error"
                    role="alert"
                >
                    {problem || $speechError}
                </div>{/if}
        </div>
        <footer class="dialog-actions">
            <button
                title="移除记录"
                class="remove"
                onclick={() => commit(true)}><Trash2 />删除</button
            >
            <span class="grow"></span>
            <button onclick={() => dialog.close()}>取消</button>
            <button
                class="primary"
                disabled={!dirty || !text.trim() || !result.trim()}
                onclick={() => commit()}>保存</button
            >
        </footer>
    {/if}
</dialog>

<style>
    .history-view {
        display: flex;
        flex-direction: column;
        height: 100%;
        min-height: 220px;
        gap: 8px;
    }
    .history-view :global(.search-field) {
        flex: none;
    }
    .records {
        flex: 1;
        overflow: auto;
        scrollbar-width: thin;
        scrollbar-color: var(--line) transparent;
    }
    .record {
        display: grid;
        grid-template-columns: 19px minmax(0, 1fr) 99px minmax(0, 1fr) 83px;
        align-items: center;
        width: 100%;
        height: 38px;
        padding: 0 9px;
        gap: 9px;
        text-align: left;
        font-size: 14px;
        border-radius: 7px;
    }
    .record:not(:hover) {
        border-radius: 0;
        border-bottom: 1px solid color-mix(in srgb, var(--line) 58%, transparent);
    }
    .record:hover {
        background: var(--selected);
    }
    .record span,
    header strong {
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
    }
    img {
        width: 19px;
        height: 19px;
        object-fit: contain;
    }
    .direction,
    .field-label,
    footer,
    .blank {
        display: flex;
        align-items: center;
        gap: 5px;
    }
    .direction {
        justify-content: center;
        font-size: 11px;
        white-space: nowrap;
    }
    .translation {
        color: color-mix(in srgb, var(--text) 76%, var(--bg));
    }
    .date {
        text-align: right;
        font-variant-numeric: tabular-nums;
        white-space: nowrap;
    }
    .pages {
        position: relative;
        justify-content: center;
        border-top: 1px solid var(--line);
        padding-top: 8px;
        gap: 3px;
    }
    .pages [aria-current] {
        background: var(--selected);
        color: var(--accent);
        font-weight: 600;
    }
    .clear {
        position: absolute;
        right: 0;
        color: var(--muted);
        font-size: 13px;
    }
    .clear:hover,
    .remove {
        color: light-dark(#bd303e, #ffabab);
    }
    .blank {
        height: 100%;
        flex-direction: column;
        justify-content: center;
        color: var(--muted);
        gap: 10px;
        font-size: 14px;
    }
    dialog {
        padding: 0;
        width: min(510px, 88vw);
        color: var(--text);
        background: var(--bg);
        border: 1px solid var(--line);
        box-shadow: 0 16px 55px #0003;
        border-radius: 15px;
    }
    dialog[open] {
        display: flex;
        flex-direction: column;
        max-height: 88vh;
    }
    dialog::backdrop {
        background: #10182852;
    }
    header {
        padding: 10px 12px 9px 18px;
        gap: 9px;
        border-bottom: 1px solid var(--line);
    }
    header small {
        margin-left: auto;
        white-space: nowrap;
    }
    .fields {
        overflow: auto;
        padding: 6px 18px 14px;
        scrollbar-width: thin;
    }
    .field-label {
        font-size: 13px;
        font-weight: 600;
        margin: 4px 0;
        color: var(--muted);
    }
    .field-label small {
        font-weight: 400;
    }
    .fields textarea {
        width: 100%;
        field-sizing: content;
        height: auto;
        min-height: 78px;
        max-height: 32vh;
        resize: none;
        padding: 10px 12px;
        font-size: 15px;
        line-height: 1.6;
        margin: 0;
        scrollbar-width: thin;
    }
    .fields textarea:focus-visible {
        outline: 1px solid var(--accent);
    }
    .dialog-actions {
        padding: 10px 16px;
        border-top: 1px solid var(--line);
        gap: 9px;
        font-size: 14px;
    }
    @media (max-width: 830px) {
        .record {
            grid-template-columns: 18px minmax(0, 1fr) 90px minmax(0, 1fr) 77px;
            gap: 6px;
            padding: 0 5px;
        }
    }
</style>
