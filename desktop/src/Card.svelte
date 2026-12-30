<script lang="ts">
    import { Star, ChevronsDownUp, ChevronsUpDown, X, Volume2, Copy, Check, Repeat2, RotateCw } from '@lucide/svelte';
    import { catalog, serviceName, logo } from './services';
    import { vocabulary, toggleWord, speak, type Preferences } from './preferences';
    import type { Card, Target } from './reader';
    let {
        original,
        card,
        prefs,
        target,
        close,
        retry,
        back,
        dragStart,
        drop,
    }: {
        original: string;
        card: Card & { busy?: boolean };
        prefs: Preferences;
        target: Target;
        close: () => void;
        retry: () => void;
        back: () => void;
        dragStart: () => void;
        drop: () => void;
    } = $props();
    let saved = $state(false);
    function syncStar() {
        saved =
            !card.busy &&
            !!card.result &&
            vocabulary().some((v) => v.text === original && v.provider === card.provider);
    }
    $effect(syncStar);
    function favorite() {
        try {
            toggleWord({
                text: original,
                result: card.result!,
                provider: card.provider,
                name: serviceName(card.provider, prefs.configs),
                time: Date.now(),
            });
            syncStar();
        } catch {
            copied = '生词本空间不足';
        }
    }
    let folded = $state(false);
    let full = $state(false);
    let copied = $state('');
    let height = $state(0);
    let max = $derived(prefs.lines * Math.round(prefs.font * 1.5));
    $effect(() => {
        if (card.busy && !card.result) {
            full = false;
            copied = '';
        }
    });
    async function copy() {
        try {
            await navigator.clipboard.writeText(card.result!);
            copied = '已复制';
        } catch {
            copied = '请手动复制';
        }
        setTimeout(() => (copied = ''), 1300);
    }
</script>

<svelte:window
    onstorage={(e) => {
        if (e.key === 'vocabulary') syncStar();
    }}
/>
<section aria-label={card.provider}>
    <!-- svelte-ignore a11y_no_static_element_interactions (the same order can be changed via keyboard in Settings) -->
    <header
        class="card-head"
        draggable="true"
        ondragstart={dragStart}
        ondragover={(e) => e.preventDefault()}
        ondrop={(e) => {
            e.preventDefault();
            drop();
        }}
    >
        <img
            src={logo(card.provider)}
            alt=""
            draggable="false"
        />
        <strong>{serviceName(card.provider, prefs.configs)}</strong>
        <small>{copied || (card.cached ? '缓存' : '')}</small>
        <span class="grow"></span>
        {#if card.busy}<span class="spinner"></span>{/if}
        <button
            title={folded ? '展开服务' : '折叠服务'}
            aria-expanded={!folded}
            onclick={() => (folded = !folded)}
            >{#if folded}<ChevronsUpDown />{:else}<ChevronsDownUp />{/if}</button
        >
        <button
            title="停用此服务，可在设置中恢复"
            onclick={close}><X /></button
        >
    </header>
    {#if !folded && (card.result || card.error)}
        <div
            class="clip"
            style:max-height={full ? 'none' : max + 'px'}
        >
            <div
                class={['result', { error: !!card.error }]}
                style:line-height={Math.round(prefs.font * 1.5) + 'px'}
                bind:clientHeight={height}
                dir="auto"
            >
                {card.error ?? card.result}
            </div>
        </div>
        {#if height > max}<button
                class="more"
                onclick={() => (full = !full)}>{full ? '收起全文' : '展开全文'}</button
            >{/if}
        <div class="tools">
            {#if card.result && !card.busy}
                <button
                    title={saved ? '移出生词本' : '加入生词本'}
                    aria-pressed={saved}
                    onclick={favorite}><Star fill={saved ? 'currentColor' : 'none'} /></button
                >
                <button
                    title="朗读译文"
                    onclick={() => speak(card.result!, target, prefs.rate)}><Volume2 /></button
                >
                <button
                    title="复制全文"
                    onclick={copy}
                    >{#if copied}<Check />{:else}<Copy />{/if}</button
                >
                {#if catalog[card.provider]?.group !== '词典'}<button
                        title="回译"
                        onclick={back}><Repeat2 /></button
                    >{/if}
            {/if}
            <span class="grow"></span><button
                title="重新翻译"
                onclick={retry}><RotateCw /></button
            >
        </div>
    {/if}
</section>
