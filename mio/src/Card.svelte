<script lang="ts">
    import { ChevronDown, ChevronUp, Copy, Check, X, RotateCw } from '@lucide/svelte';
    import { onDestroy } from 'svelte';
    import type { Card } from './reader';

    let { card, close, retry }: { card: Card; close: () => void; retry: () => void } = $props();
    let collapsed = $state(false);
    let expanded = $state(false);
    let copied = $state('');
    let height = $state(0);
    let timer: ReturnType<typeof setTimeout>;
    onDestroy(() => clearTimeout(timer));

    async function copy() {
        try {
            await navigator.clipboard.writeText(card.result!);
            copied = '已复制';
        } catch {
            copied = '请手动复制';
        }
        clearTimeout(timer);
        timer = setTimeout(() => (copied = ''), 1600);
    }
</script>

<section aria-label={card.provider}>
    <header>
        <span class={['dot', { local: card.provider === 'ollama' }]}></span>
        <strong>{card.provider === 'bing' ? 'Bing' : 'Ollama'}</strong>
        <small>{copied || (card.cached ? '缓存' : '')}</small>
        <span class="grow"></span>
        {#if card.result}
            <button
                title="复制全文"
                onclick={copy}
                >{#if copied === '已复制'}<Check />{:else}<Copy />{/if}</button
            >
        {/if}
        {#if card.result || card.error}<button
                title="重新翻译"
                onclick={retry}><RotateCw /></button
            >{/if}
        <button
            title={collapsed ? '展开服务' : '折叠服务'}
            aria-expanded={!collapsed}
            onclick={() => (collapsed = !collapsed)}
        >
            {#if collapsed}<ChevronDown />{:else}<ChevronUp />{/if}
        </button>
        <button
            title="停用此服务，可在设置中恢复"
            onclick={close}><X /></button
        >
    </header>
    {#if !collapsed}
        {#if card.result || card.error}
            <div class={['clip', { expanded }]}>
                <div
                    class={['body', { error: !!card.error }]}
                    bind:clientHeight={height}
                    dir="auto"
                >
                    {card.error ?? card.result}
                </div>
            </div>
            {#if height > 120}
                <button
                    class="more"
                    onclick={() => (expanded = !expanded)}>{expanded ? '收起全文' : '展开全文'}</button
                >
            {/if}
        {:else}
            <div
                class="waiting"
                role="status"
            >
                翻译中…
            </div>
        {/if}
    {/if}
</section>

<style>
    section {
        margin-top: 8px;
    }
    header {
        background: var(--subtle);
        padding: 4px 6px 4px 13px;
    }
    strong {
        font-size: 13px;
        margin-right: 8px;
    }
    .dot {
        width: 8px;
        height: 8px;
        border-radius: 3px;
        background: #0781bf;
        margin-right: 8px;
    }
    .local {
        background: var(--accent);
    }
    .clip {
        max-height: 120px;
        overflow: hidden;
        margin: 10px 13px;
    }
    .expanded {
        max-height: none;
    }
    .body {
        font-size: 16px;
        line-height: 24px;
        white-space: pre-wrap;
        overflow-wrap: anywhere;
    }
    .more {
        color: var(--accent);
        margin: 0 auto 6px;
        font-size: 12px;
    }
    .waiting {
        color: var(--muted);
        padding: 14px;
    }
</style>
