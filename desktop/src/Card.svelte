<script lang="ts">
    import { Star, ChevronsDownUp, ChevronsUpDown, X, Copy, Check, Repeat2, RotateCw } from '@lucide/svelte';
    import { catalog, serviceName, logo } from './services';
    import { vocabulary, toggleWord, type Preferences } from './preferences';
    import Speak from './Speak.svelte';
    import type { Card, Target } from './reader';
    let {
        context,
        original,
        card,
        prefs,
        target,
        diagnostics,
        close,
        retry,
        back,
        dragStart,
        drop,
    }: {
        context?:string;
        original: string;
        card: Card & { busy?: boolean };
        prefs: Preferences;
        target: Target;
        diagnostics: () => void;
        close: () => void;
        retry: () => void;
        back: () => void;
        dragStart: () => void;
        drop: () => void;
    } = $props();
    let entry=$derived(card.entry);
    let missing=$derived(card.provider==='local'&&card.error==='离线词典未收录该词条');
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
                ...(context?{context}:{}),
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
    let confirming = $state(false);
    function cancelDisable() {
        confirming = false;
    }
    function requestDisable() {
        if (!confirming) {
            confirming = true;
            return;
        }
        cancelDisable();
        close();
    }
    $effect(() => {
        // A reused card must never carry a confirmation into a different query.
        original;
        cancelDisable();
    });
    $effect(() => {
        if (!confirming) return;
        const timeout = setTimeout(cancelDisable, 3000);
        return () => clearTimeout(timeout);
    });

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
    onblur={cancelDisable}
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
        <small>{copied || card.via || (card.cached ? '缓存' : '')}</small>
        <span class="grow"></span>
        {#if card.busy}<span class="spinner"></span>{/if}
        <button
            class={['disable-service', { confirming }]}
            title={confirming ? '确认停用' : '停用此服务，可在设置中恢复'}
            aria-label={confirming ? '确认停用' : '停用此服务'}
            onclick={requestDisable}
            onblur={cancelDisable}
            onkeydown={(e) => {
                if (e.key === 'Enter' && e.repeat) e.preventDefault();
                if (confirming && e.key === 'Escape') {
                    e.preventDefault();
                    e.stopPropagation();
                    cancelDisable();
                }
            }}
        >
            {#if confirming}确认停用{:else}<X />{/if}
        </button>
        <button
            title={folded ? '展开服务' : '折叠服务'}
            aria-expanded={!folded}
            onclick={() => (folded = !folded)}
            >{#if folded}<ChevronsUpDown />{:else}<ChevronsDownUp />{/if}</button
        >
    </header>
    {#if !folded && (card.result || card.error)}
        <div
            class="clip"
            style:max-height={full ? 'none' : max + 'px'}
        >
            <div
                class={['result', { error: !!card.error&&!missing,missing }]}
                style:line-height={Math.round(prefs.font * 1.5) + 'px'}
                bind:clientHeight={height}
                dir="auto"
            >
                {#if entry}
                    <div class="entry">
                        <div class="headword">
                            <b>{entry.word}</b>
                            {#each entry.phonetics as sound,i}
                                <Speak id={card.provider+'-ipa-'+i} title={sound.label?sound.label+'式发音':'单词发音'} text={entry.word} lang="en" accent={sound.label==='英'?'en-GB':sound.label==='美'?'en-US':undefined} {prefs} label={sound.label+sound.ipa}/>
                            {/each}
                        </div>
                        {#if entry.lemma}<div class="lemma">{entry.lemma}</div>{/if}
                        {#each entry.meanings as m}
                            <div>{#if m.part}<span class="part">{m.part}</span>{/if}{m.text}</div>
                            {#if m.example}<div class="example">{m.example}</div>{/if}
                        {/each}
                        {#if entry.lemmaMeaning}<div class="example">{entry.lemmaMeaning}</div>{/if}
                        {#if entry.forms}<div class="example">{entry.forms}</div>{/if}
                        {#if entry.tags}<div class="lemma">{entry.tags}</div>{/if}
                    </div>
                {:else}{card.error ?? card.result}{/if}
            </div>
        </div>
        {#if height > max}<button
                class="more"
                onclick={() => (full = !full)}>{full ? '收起全文' : '展开全文'}</button
            >{/if}
        {#if !missing}
        <div class="tools">
            {#if card.error&&catalog[card.provider]?.free&&!catalog[card.provider]?.offline}
                <button class="soft" onclick={diagnostics}>网络检测</button>
            {/if}
            {#if card.result && !card.busy}
                <button
                    title={saved ? '移出生词本' : '加入生词本'}
                    aria-pressed={saved}
                    onclick={favorite}><Star fill={saved ? 'currentColor' : 'none'} /></button
                >
                {#if card.entry&&/^[a-z]/i.test(card.entry.word)}
                    <Speak id={card.provider+'-US'} title="美式发音" text={card.entry.word} lang="en" accent="en-US" {prefs} label="美"/>
                    <Speak id={card.provider+'-GB'} title="英式发音" text={card.entry.word} lang="en" accent="en-GB" {prefs} label="英"/>
                {:else}
                    <Speak id={card.provider} title="朗读译文" text={card.result} lang={target} {prefs}/>
                {/if}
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
    {/if}
</section>

<style>
    .disable-service {
        flex-shrink: 0;
    }
    .disable-service.confirming {
        height: 24px;
        padding: 0 8px;
        font-size: 12px;
        white-space: nowrap;
        color: light-dark(#a32332, #ffb5bb);
        background: light-dark(#ffe5e7, #632e35);
        border-radius: 6px;
    }
    .disable-service.confirming:hover {
        color: white;
        background: #bf3340;
    }
</style>
