<script lang="ts">
    import { BookOpen, ChevronDown, Trash2, Download } from '@lucide/svelte';
    import { catalog, logo, serviceName } from './services';
    import type { Preferences, Word } from './preferences';
    import LibrarySearch from './LibrarySearch.svelte';
    import Speak from './Speak.svelte';
    let {
        prefs,
        filtered,
        total,
        search = $bindable(),
        hideAnswers = $bindable(),
        collectors,
        working,
        notice,
        collect,
        exportFile,
        remove,
    }: {
        prefs: Preferences;
        filtered: Word[];
        total: number;
        search: string;
        hideAnswers: boolean;
        collectors: string[];
        working: boolean;
        notice: string;
        collect: (id: string, word: Word) => void;
        exportFile: (kind: 'anki' | 'csv') => void;
        remove: (word: Word) => void;
    } = $props();
    // Measure all visible cards in one observer. Four-pixel grid tracks keep
    // short definitions compact even when the neighboring card has an example.
    const sizes = new ResizeObserver((entries) => {
        for (const entry of entries) {
            const rows = Math.ceil((entry.borderBoxSize[0].blockSize + 7) / 4);
            (entry.target as HTMLElement).style.gridRowEnd = 'span ' + rows;
        }
    });
    function measure(card: HTMLElement) {
        sizes.observe(card);
        return () => sizes.unobserve(card);
    }
    const date = new Intl.DateTimeFormat('zh-CN', { month: 'numeric', day: 'numeric' });
</script>

<div class="shelf-tools">
    <LibrarySearch
        bind:value={search}
        placeholder="搜索生词、释义或原句"
        count={filtered.length}
        {total}
    />
    <label
        >隐藏释义<input
            type="checkbox"
            bind:checked={hideAnswers}
        /></label
    >
    <div class="exports">
        <button
            title="导出 CSV"
            disabled={!filtered.length || working}
            onclick={() => exportFile('csv')}><Download />导出 CSV</button
        >
        <button
            title="导出 Anki"
            disabled={!filtered.length || working}
            onclick={() => exportFile('anki')}>导出 Anki</button
        >
    </div>
</div>
{#if notice}<p
        class="ok"
        role="status"
    >
        {notice}
    </p>{/if}
{#if filtered.length}
    <div class="shelf">
        {#key hideAnswers}
            {#each filtered as word ([word.provider, word.text].join('\0'))}
                <div class="word" {@attach measure}>
                    <div class="controls">
                        <Speak
                            id={'word' + word.time + word.provider}
                            title="朗读生词"
                            text={word.text}
                            {prefs}
                        />
                        <button
                            title="移出生词本"
                            onclick={() => remove(word)}><Trash2 /></button
                        >
                    </div>
                    <details open={!hideAnswers}>
                        <summary title={word.text}><span dir="auto">{word.text}</span><ChevronDown size={14} /></summary
                        >
                        <div class="definition">
                            <p dir="auto">{word.result}</p>
                            {#if word.context}<div
                                    class="example"
                                    dir="auto"
                                >
                                    {word.context}
                                </div>{/if}
                        </div>
                    </details>
                    <footer>
                        <img
                            src={catalog[word.provider] ? logo(word.provider) : '/icon.png'}
                            alt=""
                        />
                        <small>{word.name}</small>
                        <time title={new Date(word.time).toLocaleString()}>{date.format(word.time)}</time>
                    </footer>
                    {#if collectors.length}
                        <div class="send">
                            {#each collectors as id}
                                <button
                                    class="soft"
                                    disabled={working || prefs.network === 'offline'}
                                    onclick={() => collect(id, word)}
                                >
                                    发送至 {serviceName(id, prefs.configs)}
                                </button>
                            {/each}
                        </div>
                    {/if}
                </div>
            {/each}
        {/key}
    </div>
{:else}
    <div class="empty-shelf">
        <BookOpen size={26} />{total ? '没有匹配的词条' : '点击翻译卡片下方的星标收藏单词与释义'}
    </div>
{/if}

<style>
    .shelf-tools,
    .exports,
    .controls,
    summary,
    footer,
    .send,
    .empty-shelf {
        display: flex;
        align-items: center;
    }
    .shelf-tools {
        gap: 13px;
        padding: 0 0 10px;
        background: var(--bg);
        position: sticky;
        top: 0;
        z-index: 2;
    }
    .shelf-tools label {
        min-height: 34px;
        white-space: nowrap;
        font-size: 13px;
        gap: 0;
    }
    .exports {
        border: 1px solid var(--line);
        border-radius: 8px;
    }
    .exports button {
        height: 32px;
        font-size: 13px;
        padding: 0 10px;
    }
    .exports button + button {
        border-left: 1px solid var(--line);
        border-top-left-radius: 0;
        border-bottom-left-radius: 0;
    }
    .shelf {
        display: grid;
        grid-template-columns: repeat(auto-fill, minmax(min(235px, 100%), 1fr));
        grid-auto-rows: 4px;
        column-gap: 8px;
        align-items: start;
    }
    .word {
        grid-row-end: span 24;
        min-width: 0;
        border: 1px solid var(--line);
        border-radius: 10px;
        background: var(--bg);
        padding: 5px 10px;
        position: relative;
        overflow-wrap: anywhere;
    }
    .word:focus-within,
    .word:hover {
        border-color: color-mix(in srgb, var(--accent) 45%, var(--line));
    }
    .controls {
        position: absolute;
        right: 5px;
        top: 5px;
        color: var(--muted);
    }
    .controls :global(button) {
        height: 27px;
        min-width: 27px;
        padding: 5px;
    }
    .controls button:hover {
        color: light-dark(#bd303e, #ffabab);
    }
    summary {
        margin-right: 54px;
        min-height: 27px;
        gap: 5px;
        cursor: pointer;
        list-style: none;
        font-size: 16px;
        line-height: 1.3;
        font-weight: 600;
    }
    summary span {
        display: -webkit-box;
        -webkit-line-clamp: 2;
        line-clamp: 2;
        -webkit-box-orient: vertical;
        overflow: hidden;
    }
    details[open] summary span {
        display: block;
    }
    summary :global(svg) {
        color: var(--muted);
        flex: none;
        rotate: -90deg;
    }
    details[open] summary :global(svg) {
        rotate: none;
    }
    summary:hover,
    summary:focus-visible {
        color: var(--accent);
    }
    .definition {
        max-height: 160px;
        overflow: auto;
        scrollbar-width: thin;
        scrollbar-color: var(--line) transparent;
    }
    .definition p {
        font-size: 14px;
        line-height: 1.5;
        color: var(--text);
        margin: 2px 0;
        white-space: pre-wrap;
    }
    .example {
        color: var(--muted);
        font-size: 13px;
        margin: 4px 0 2px;
        padding-left: 8px;
        border-left: 2px solid var(--accent);
    }
    footer {
        gap: 5px;
        margin-top: 3px;
        line-height: 17px;
    }
    footer img {
        width: 14px;
        height: 14px;
        object-fit: contain;
    }
    footer small {
        white-space: nowrap;
        overflow: hidden;
        text-overflow: ellipsis;
    }
    time {
        font-size: 12px;
        white-space: nowrap;
        color: var(--muted);
        margin-left: auto;
    }
    .send {
        flex-wrap: wrap;
        gap: 4px;
    }
    .send button {
        height: auto;
        margin-top: 3px;
        font-size: 12px;
        max-width: 100%;
    }
    .empty-shelf {
        justify-content: center;
        flex-direction: column;
        gap: 10px;
        height: 70%;
        color: var(--muted);
        font-size: 14px;
    }
    @media (max-width: 820px) {
        .shelf-tools {
            gap: 7px;
        }
        .exports button {
            padding: 0 6px;
        }
        .exports :global(svg) {
            display: none;
        }
    }
</style>
