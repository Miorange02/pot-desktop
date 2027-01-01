<script lang="ts">
    import { Channel, invoke } from '@tauri-apps/api/core';
    import { getCurrentWindow } from '@tauri-apps/api/window';
    import { onMount, tick } from 'svelte';
    import {
        Pin,
        CircleX,
        Settings,
        Copy,
        WrapText,
        Delete,
        Languages,
        ArrowRightLeft,
        Check,
        ScanText,
        BookOpen,
        Square,
        ArrowLeft,
        Scan,
        Undo2,
        ScanLine,
        CornerDownLeft,
    } from '@lucide/svelte';
    import { languages, Reader, type Card, type Target, type Provider } from './reader';
    import { chooseTarget, load, reorder, remember, toggle, guess } from './preferences';
    import ServiceCard from './Card.svelte';
    import Speak from './Speak.svelte';
    import { playing, stop, play, speechError } from './speech';
    import { autoSpeak } from './pronunciation';
    import { decode } from './dictionary';
    import { serviceName, logo } from './services';
    import { plan, snippet, pickWords, classify, scenes, dictionary, type Route, type Scene } from './routing';
    import { formatText } from './extraction';
    const win = getCurrentWindow();
    const sessions = new Map<string, Reader>();
    function session(p: string) {
        let reader = sessions.get(p);
        if (!reader) {
            reader = new Reader(
                (id) => invoke('begin_query', { id, provider: p }),
                async (id, req, onDelta) =>
                    decode(
                        p,
                        await invoke<string>('translate', { id, ...req, progress: new Channel<string>(onDelta) }),
                        req.text
                    )
            );
            sessions.set(p, reader);
        }
        return reader;
    }
    let prefs = $state(load());
    let text = $state('');
    let source = $state<Target | 'auto'>('auto');
    let manual = $state<Target>();
    let target = $derived(manual ?? chooseTarget(prefs, text, source));
    let pinned = $state(false);
    let cards = $state<Partial<Record<Provider, Card>>>({});
    let info = $state('');
    let offerCapture = $state(false);
    let input: HTMLTextAreaElement;
    let idle: ReturnType<typeof setTimeout>, blur: ReturnType<typeof setTimeout>, live: ReturnType<typeof setTimeout>;
    let dragged: Provider | undefined;
    let copied = $state(false);
    let captured = $state(false),
        review = $state(false),
        submitted = $state(false);
    let screenshotTranslation = $state(false);
    let ocrError = $state('');
    let ocrSource = $state('');
    let extracted = $state('');
    let retrying = $state(false);
    let copyTimer: ReturnType<typeof setTimeout>;
    let override = $state<Scene | 'auto'>('auto');
    let detected = $derived(classify(text, prefs.phraseLimit));
    let scene = $derived(override === 'auto' ? detected : override);
    let routes = $derived(
        plan(
            prefs.order.filter((p) => prefs.enabled.includes(p)),
            prefs.configs,
            text,
            source,
            target,
            scene,
            prefs.network
        )
    );
    let visible = $derived(routes.filter((r) => cards[r.id]));
    let available = $derived(routes.filter((r) => !cards[r.id] && !r.blocked));
    let offline = $derived(plan(['local'], {}, text, source, target, scene, prefs.network)[0]);
    let suggestLocal = $derived(
        !offline.reason &&
            !prefs.enabled.includes('local') &&
            (prefs.network === 'offline' || visible.some((r) => !!cards[r.id]?.error))
    );
    let generation = 0;
    let selection = $state<{ start: number; end: number }>();
    const signature = () =>
        JSON.stringify([prefs.enabled, prefs.configs, prefs.network, prefs.first, prefs.second, prefs.phraseLimit]);
    let parent = $state.raw<{
        text: string;
        source: Target | 'auto';
        manual: Target | undefined;
        override: Scene | 'auto';
        review: boolean;
        captured: boolean;
        submitted: boolean;
        info: string;
        cards: Partial<Record<Provider, Card>>;
        version: string;
        context: string;
        excerpt: string;
        position: number;
    }>();
    let choices = $derived(
        submitted &&
            !parent &&
            prefs.network === 'offline' &&
            prefs.enabled.includes('local') &&
            (source === 'auto' || source === 'en') &&
            target.startsWith('zh') &&
            (cards.local?.error || (!visible.length && scene === 'sentence'))
            ? pickWords(text)
            : []
    );
    function readSelection() {
        const start = input.selectionStart,
            end = input.selectionEnd;
        const selected = text.slice(start, end).trim();
        selection =
            selected && selected.length <= 100 && selected !== text.trim() && !parent ? { start, end } : undefined;
    }
    function lookup() {
        if (!selection || parent) return;
        const { start, end } = selection;
        const excerpt = text.slice(start, end).trim();
        const context = snippet(text, start, end);
        const snapshot = Object.fromEntries(Object.entries(cards).filter(([, c]) => c && !c.busy));
        parent = {
            text,
            source,
            manual,
            override,
            review,
            captured,
            submitted,
            info,
            cards: snapshot,
            version: signature(),
            context,
            excerpt,
            position: input.scrollTop,
        };
        text = excerpt;
        manual = undefined;
        captured = false;
        override = 'auto';
        selection = undefined;
        copied = false;
        submit();
        input.focus();
    }
    async function previous() {
        const before = parent;
        if (!before) return;
        cancel();
        parent = undefined;
        selection = undefined;
        text = before.text;
        source = before.source;
        manual = before.manual;
        override = before.override;
        captured = before.captured;
        review = before.review;
        copied = false;
        if (before.version === signature()) {
            cards = before.cards;
            info = before.info;
            submitted = before.submitted;
            if (submitted && routes.some((r) => !r.reason && !cards[r.id]))
                info = '未完成的查询已停止，可按回车重新查询';
        } else if (before.submitted) info = '服务设置已变化，可按回车重新查询';
        await tick();
        input.focus();
        input.scrollTop = before.position;
    }
    let submittedKey = '';

    function cancel() {
        generation++;
        clearTimeout(live);
        for (const [p, card] of Object.entries(cards)) if (card?.busy) sessions.get(p)?.cancel();
        cards = {};
        info = '';
        offerCapture = false;
        submitted = false;
        stop();
    }
    function refresh() {
        const before = prefs;
        prefs = load();
        if (
            before.network !== prefs.network ||
            before.first !== prefs.first ||
            before.second !== prefs.second ||
            before.phraseLimit !== prefs.phraseLimit
        )
            cancel();
        if (before.speechMode !== prefs.speechMode || before.speech?.url !== prefs.speech?.url) stop();
        for (const [p, reader] of sessions) {
            if (!prefs.enabled.includes(p) || JSON.stringify(before.configs[p]) !== JSON.stringify(prefs.configs[p])) {
                if (cards[p]?.busy) reader.cancel();
                delete cards[p];
            }
        }
    }
    function close(p: Provider) {
        toggle(prefs, p, false);
        refresh();
    }
    async function request(route: Route, force = false, back?: string, via?: string) {
        if (route.blocked || !text.trim()) return;
        const provider = route.id;
        const original = back ?? route.query;
        const from = back ? target : source;
        const to = back ? (source === 'auto' ? guess(text) : source) : target;
        const current = generation;
        const config = { ...prefs.configs[provider], network: prefs.network };
        cards[provider] = { provider, busy: true, original, via };
        let failed = false;
        try {
            await session(provider).run(
                [{ provider, text: original, source: from, target: to, config }],
                (card) => {
                    if (current !== generation || !prefs.enabled.includes(provider)) return;
                    cards[provider] = { ...card, original, language: to, via };
                    failed = !!card.error;
                    if (!card.busy && card.result && prefs.history) {
                        try {
                            remember(original, card.result, provider, from, to);
                        } catch {
                            info = '本机存储空间不足，未保存历史';
                        }
                    }
                },
                force
            );
        } catch {
            if (current !== generation) return;
            cards[provider] = { provider, error: '请求失败，请重试' };
            failed = true;
        }
        if (current === generation && failed && !back && cards[provider]?.error) {
            for (const r of routes)
                if (!cards[r.id] && r.after === provider && r.reason === '失败时备用') {
                    void request(r, false, undefined, '备用');
                }
        }
    }
    function submit() {
        const key = JSON.stringify([text, source, target, scene, signature()]);
        if (submitted && submittedKey === key && Object.values(cards).some((c) => c?.busy)) return;
        cancel();
        submittedKey = key;
        selection = undefined;
        if (!text.trim()) {
            input.focus();
            return;
        }
        submitted = true;
        review = false;
        for (const r of routes) if (!r.reason) void request(r);
        if (autoSpeak(prefs.pronounce, scene)) void play('source', text, source, prefs);
    }
    function edit() {
        selection = undefined;
        cancel();
        override = 'auto';
        copied = false;
        if (prefs.live && !review) live = setTimeout(submit, 650);
    }
    function swap() {
        const from = source === 'auto' ? guess(text) : source;
        const translated = prefs.order
            .map((p) => (dictionary(p) || cards[p]?.busy ? undefined : cards[p]?.result))
            .find(Boolean);
        source = target;
        manual = from;
        if (translated) text = translated;
        override = 'auto';
        if (!review) submit();
    }
    async function hide() {
        parent = undefined;
        selection = undefined;
        clearTimeout(idle);
        clearTimeout(blur);
        cancel();
        text = extracted = ocrError = '';
        captured = review = false;
        manual = undefined;
        source = 'auto';
        if (pinned) {
            pinned = false;
            await win.setAlwaysOnTop(false);
        }
        await win.hide();
        idle = setTimeout(() => win.destroy(), 180000);
    }
    async function copyOriginal() {
        const current = generation;
        try {
            await navigator.clipboard.writeText(text);
            if (generation !== current) return;
            clearTimeout(copyTimer);
            copied = true;
            copyTimer = setTimeout(() => (copied = false), 1600);
        } catch {
            if (generation === current) info = '无法访问剪贴板，请手动复制';
        }
    }

    async function recapture() {
        if (retrying) return;
        retrying = true;
        const current = generation;
        try {
            await invoke('recapture', { translate: offerCapture || screenshotTranslation });
            if (current === generation) await hide();
        } catch (error) {
            if (current === generation) info = String(error);
        } finally {
            retrying = false;
        }
    }

    function updateExtraction(value: string) {
        text = value;
        edit();
        input.focus();
    }
    async function receive() {
        const selected = await invoke<{ text: string; translate: boolean; captured?: boolean; error?: string; offerCapture?: boolean } | null>(
            'take_selection'
        );
        if (selected === null) return;
        clearTimeout(idle);
        clearTimeout(blur);
        refresh();
        parent = undefined;
        selection = undefined;
        manual = undefined;
        source = 'auto';
        copied = false;
        override = 'auto';
        captured = !!selected.captured;
        screenshotTranslation = captured && selected.translate;
        extracted = captured ? selected.text.replace(/\r\n?/g, '\n') : '';
        ocrSource =
            prefs.extractionMode === 'custom'
                ? '自定义识别'
                : prefs.extractionMode === 'plugin'
                  ? '插件识别'
                  : 'Windows 本机识别';
        text = captured ? formatText(extracted, prefs) : selected.text;
        ocrError = captured ? selected.error || (!text.trim() ? '未识别到文字，请框选更清晰的区域' : '') : '';
        review = captured && (!selected.translate || !!ocrError);
        if (text && selected.translate && !ocrError) submit();
        else cancel();
        if (!captured && selected.error) {
            info = selected.error;
            offerCapture = !!selected.offerCapture;
        }
        const current = generation;
        await tick();
        await win.show();
        await win.setFocus();
        if (current !== generation) return;
        if (review && !ocrError && text && prefs.copyExtracted) void copyOriginal();
        if (ocrError) document.querySelector<HTMLButtonElement>('.retry')?.focus();
        else if (!text || review) {
            input.focus();
            input.setSelectionRange(0, 0);
            input.scrollTop = 0;
        }
        document.querySelector('main')?.scrollTo(0, 0);
    }
    async function settings() {
        try {
            await invoke(captured ? 'open_ocr_settings' : 'open_settings');
        } catch {
            info = '无法打开偏好设置';
        }
    }
    $effect(() => {
        text;
        prefs.font;
        if (review) {
            input?.style.removeProperty('height');
        } else if (input) {
            input.style.height = '0';
            const inputHeight = Math.max(input.scrollHeight, 50);
            input.style.height = inputHeight + 'px';
        }
    });
    onMount(() => {
        const ready = win.listen('selection-ready', receive);
        const focus = win.onFocusChanged(({ payload }) => {
            clearTimeout(blur);
            if (!payload && !pinned && prefs.blur)
                blur = setTimeout(() => {
                    if (!pinned) void hide();
                }, 150);
        });
        void ready.then(receive);
        return () => {
            clearTimeout(idle);
            clearTimeout(blur);
            clearTimeout(copyTimer);
            clearTimeout(live);
            stop();
            void ready.then((f) => f());
            void focus.then((f) => f());
        };
    });
</script>

{#snippet queryScene()}
    {#if selection}<button
            class="scene"
            title="查选中的词 · Ctrl+Enter"
            onpointerdown={(e) => e.preventDefault()}
            onclick={lookup}><BookOpen />查选词</button
        >
    {:else if text.trim()}
        <select
            class="scene"
            aria-label="查询场景"
            title="本次查询范围，可手动更改"
            value={override}
            onchange={(e) => {
                override = e.currentTarget.value as Scene | 'auto';
                if (!review) submit();
            }}
        >
            <option value="auto">{scenes[detected]} · 自动</option>
            {#each Object.entries(scenes) as [k, v]}<option value={k}>{v}</option>{/each}
        </select>
    {/if}
{/snippet}

<svelte:window
    onstorage={(e) => {
        if (e.key === 'preferences') refresh();
    }}
    onkeydown={(e) => {
        if (e.key === 'ArrowLeft' && e.altKey && parent) {
            e.preventDefault();
            void previous();
        }
        if (e.key === 'Escape') void hide();
    }}
/>
<div
    class={['reader', { review }]}
    data-theme={prefs.theme}
    style:--size={prefs.font + 'px'}
>
    <header
        class="bar"
        data-tauri-drag-region
    >
        <button
            title={pinned ? '取消置顶' : '置顶'}
            aria-pressed={pinned}
            onclick={async () => {
                await win.setAlwaysOnTop(!pinned);
                pinned = !pinned;
            }}><Pin fill="currentColor" /></button
        >
        {#if parent}<button
                title="返回原文 · Alt+←"
                class="return-text"
                onclick={previous}><ArrowLeft />返回原文</button
            >{/if}
        {#if captured}<small class="ocr-label"
                ><ScanText size={15} />{screenshotTranslation ? '截图翻译' : '文字提取'}</small
            >{/if}
        {#if prefs.network === 'offline'}<small>仅离线</small>{/if}
        {#if $playing && $playing !== 'source'}<button
                title="停止全部朗读"
                onclick={stop}><Square fill="currentColor" /></button
            >{/if}
        <div
            class="grow"
            data-tauri-drag-region
        ></div>
        {#if captured && !review}
            <button
                title="重新框选"
                disabled={retrying}
                onclick={recapture}><Scan /></button
            >
        {/if}
        <button
            title={captured ? '文字提取设置' : '偏好设置'}
            onclick={settings}><Settings /></button
        >
        <button
            title="关闭窗口"
            onclick={hide}><CircleX /></button
        >
    </header>
    <main>
        {#if $speechError}<div
                role="alert"
                class="error speech-alert"
            >
                {$speechError}
            </div>{/if}
        {#if ocrError}
            <div
                class="ocr-failure"
                role="alert"
            >
                <ScanLine size={32} />
                <strong>文字提取失败</strong>
                <div>{ocrError}</div>
                {#if info}<div class="error">{info}</div>{/if}
                <div class="row">
                    <button onclick={settings}><Settings />识别设置</button>
                    <button
                        class="primary retry"
                        disabled={retrying}
                        onclick={recapture}><Scan />重新框选</button
                    >
                </div>
            </div>
        {/if}
        <section
            class="source"
            hidden={!!ocrError}
        >
            {#if review}
                <div class="edit-tools">
                    <small>{ocrSource}</small>
                    <span class="grow"></span>
                    <Speak
                        id="source"
                        title="朗读原文"
                        {text}
                        lang={source}
                        {prefs}
                    />
                    <button
                        title="合并换行"
                        disabled={!text.includes('\n')}
                        onclick={() =>
                            updateExtraction(formatText(text, { mergeLines: true, cleanHan: prefs.cleanHan }))}
                        ><WrapText /></button
                    >
                    <button
                        title="还原识别原文"
                        disabled={text === extracted}
                        onclick={() => updateExtraction(extracted)}><Undo2 /></button
                    >
                    <button
                        title="清空"
                        disabled={!text}
                        onclick={() => updateExtraction('')}><Delete /></button
                    >
                </div>
            {/if}
            <textarea
                bind:this={input}
                bind:value={text}
                aria-label="原文"
                placeholder={review ? '在这里校对识别文字' : '输入文本，按回车翻译'}
                maxlength="16000"
                oninput={edit}
                onselect={readSelection}
                onkeyup={readSelection}
                onpointerup={readSelection}
                onkeydown={(e) => {
                    if (e.key === 'Enter' && !e.shiftKey && !e.isComposing) {
                        e.preventDefault();
                        if (e.ctrlKey) {
                            readSelection();
                            if (selection) {
                                lookup();
                                return;
                            }
                        }
                        submit();
                    }
                }}
            ></textarea>
            {#if review}
                <div class="edit-note">
                    <small>{Array.from(text).length} 字符</small>
                    {@render queryScene()}
                    {#if !selection}<small>Shift + Enter 换行</small>{/if}
                </div>
            {:else}
                <div class="tools">
                    <Speak
                        id="source"
                        title="朗读原文"
                        {text}
                        lang={source}
                        {prefs}
                    />
                    <button
                        title="复制原文"
                        disabled={!text}
                        onclick={copyOriginal}
                        >{#if copied}<Check />{:else}<Copy />{/if}</button
                    >
                    <button
                        title="合并换行"
                        disabled={!text}
                        onclick={() => {
                            text = text.replace(/\s*\r?\n\s*/g, ' ');
                            edit();
                        }}><WrapText /></button
                    >
                    <button
                        title="清空"
                        onclick={() => {
                            cancel();
                            text = extracted = '';
                            captured = review = false;
                            override = 'auto';
                            selection = undefined;
                            parent = undefined;
                            manual = undefined;
                            input.focus();
                        }}><Delete /></button
                    >
                    {@render queryScene()}
                    <span class="grow"></span>
                    <button
                        class="primary"
                        disabled={!text.trim()}
                        onclick={submit}><Languages />翻译</button
                    >
                </div>
            {/if}
        </section>
        {#if !ocrError}
            <section class="language">
                <select
                    aria-label="原文语言"
                    value={source}
                    onchange={(e) => {
                        source = e.currentTarget.value as Target | 'auto';
                        manual = undefined;
                        if (text.trim() && !review) submit();
                    }}
                >
                    <option value="auto">自动检测</option>
                    {#each Object.entries(languages) as [code, name]}<option value={code}>{name}</option>{/each}
                </select>
                <button
                    title="交换语言"
                    onclick={swap}><ArrowRightLeft /></button
                >
                <select
                    aria-label="目标语言"
                    value={target}
                    onchange={(e) => {
                        manual = e.currentTarget.value as Target;
                        if (text.trim() && !review) submit();
                    }}
                >
                    {#each Object.entries(languages) as [code, name]}<option value={code}>{name}</option>{/each}
                </select>
            </section>
            {#if offerCapture}
                <div class="selection-miss" role="status">
                    <span>{info}</span>
                    <button disabled={retrying} onclick={recapture}><Scan />框选翻译</button>
                </div>
            {:else if info}
                <p class="error" role="status">{info}</p>
            {/if}
            {#if review}
                <div class="extract-actions">
                    <button
                        onclick={recapture}
                        disabled={retrying}><Scan />重新框选</button
                    >
                    <span class="grow"></span>
                    <button
                        class="copy-result"
                        title="复制原文"
                        onclick={copyOriginal}
                        disabled={!text}
                        aria-live="polite"
                    >
                        {#if copied}<Check />已复制{:else}<Copy />复制文字{/if}
                    </button>
                    <button
                        class="primary"
                        title="按回车翻译"
                        onclick={submit}
                        disabled={!text.trim()}
                    >
                        翻译<CornerDownLeft />
                    </button>
                </div>
            {:else}
                {#each visible as route (route.id)}
                    <ServiceCard
                        original={cards[route.id]?.original ?? text}
                        context={prefs.keepContext &&
                        parent?.excerpt === text &&
                        cards[route.id]?.original === route.query
                            ? parent.context
                            : undefined}
                        card={cards[route.id]!}
                        {prefs}
                        target={cards[route.id]?.language ?? target}
                        diagnostics={() => void invoke('open_diagnostics').catch(() => (info = '无法打开网络检测'))}
                        close={() => close(route.id)}
                        retry={() => request(route, true)}
                        back={() => request(route, true, cards[route.id]?.result)}
                        dragStart={() => (dragged = route.id)}
                        drop={() => {
                            if (dragged) reorder(prefs, dragged, route.id);
                            dragged = undefined;
                        }}
                    />
                {/each}
                {#if !prefs.enabled.length}
                    <button
                        class="empty"
                        onclick={settings}>＋ 在偏好设置中启用翻译服务</button
                    >
                {:else if submitted && !visible.length}
                    <div class="reading-note">
                        {prefs.network === 'offline'
                            ? '离线模式仅支持英汉查词'
                            : available.length
                              ? '当前没有自动查询项，可手动选择服务'
                              : '没有适合当前语言或长度的服务'}
                    </div>
                    {#if !available.length && !choices.length && !suggestLocal}<button
                            class="empty"
                            onclick={settings}>设置翻译服务</button
                        >{/if}
                {/if}
                {#if choices.length}
                    <div class="manual-services choices">
                        <small>点词查询</small>
                        {#each choices as item}
                            <button
                                onclick={() => {
                                    selection = item;
                                    lookup();
                                }}>{item.word}</button
                            >
                        {/each}
                    </div>
                    <div class="reading-note">也可以在原文中选词，按 Ctrl+Enter 查询</div>
                {/if}
                {#if submitted && suggestLocal}
                    <button
                        class="empty"
                        onclick={() => {
                            if (!prefs.order.includes('local')) prefs.order.unshift('local');
                            toggle(prefs, 'local', true);
                            void request(offline);
                        }}><BookOpen />启用离线英汉词典并查询</button
                    >
                {/if}
                {#if submitted && available.length}
                    <div class="manual-services">
                        <small>单次查询</small>
                        {#each available as r}
                            <button
                                title={r.reason + ' · 点击仅查询这一次'}
                                onclick={() => request(r)}
                                ><img
                                    src={logo(r.id)}
                                    alt=""
                                />{serviceName(r.id, prefs.configs)}</button
                            >
                        {/each}
                    </div>
                {/if}
            {/if}
        {/if}
    </main>
</div>

<style>
    .selection-miss {
        display: flex;
        align-items: center;
        justify-content: space-between;
        gap: 8px;
        padding: 8px 10px;
        font-size: 13px;
        color: var(--muted);
    }
    .selection-miss button {
        flex: none;
        display: flex;
        align-items: center;
        gap: 4px;
        color: var(--accent);
        background: var(--selected);
        padding: 5px 8px;
        border-radius: 5px;
    }
    .review .bar {
        height: 40px;
    }
    .review .ocr-label {
        font-size: 14px;
        color: var(--text);
        font-weight: 600;
    }
    .review .ocr-label :global(svg) {
        color: var(--accent);
    }
    .review main {
        display: flex;
        flex-direction: column;
        padding: 0 12px 12px;
        gap: 9px;
    }
    .review main > * {
        flex-shrink: 0;
    }
    .review .source:not([hidden]) {
        display: flex;
        flex: 1;
        min-height: 125px;
        flex-direction: column;
        background: var(--bg);
        margin: 0;
        border: 1px solid var(--line);
        border-radius: 12px;
    }
    .review .source:focus-within {
        border-color: color-mix(in srgb, var(--accent) 48%, var(--line));
    }
    .edit-tools,
    .edit-note,
    .extract-actions {
        display: flex;
        align-items: center;
    }
    .edit-tools {
        padding: 4px 6px 4px 13px;
        background: color-mix(in srgb, var(--body) 65%, var(--bg));
        border-bottom: 1px solid var(--line);
        color: var(--muted);
    }
    .review textarea {
        flex: 1;
        max-height: none;
        line-height: 1.7;
        margin: 0;
        padding: 12px 14px;
        scrollbar-width: thin;
        scrollbar-color: var(--line) transparent;
        caret-color: var(--accent);
    }
    .edit-note {
        padding: 0 12px 5px;
        justify-content: space-between;
        min-height: 31px;
    }
    .edit-note .scene {
        height: 24px;
        margin: 0;
    }
    .edit-note select.scene {
        color: var(--muted);
        background: var(--body);
    }
    .review .language {
        margin: 0;
        background: var(--body);
    }
    .extract-actions {
        gap: 7px;
    }
    .extract-actions button {
        height: 35px;
        font-size: 13px;
        font-weight: 500;
    }
    .copy-result {
        background: var(--selected);
        color: var(--accent);
        min-width: 94px;
    }
    .copy-result:enabled:hover {
        background: color-mix(in srgb, var(--selected) 85%, var(--accent));
    }
    .ocr-failure {
        margin: auto;
        display: grid;
        justify-items: center;
        text-align: center;
        gap: 12px;
        max-width: 100%;
        padding: 10px 14px;
        font-size: 13px;
        color: var(--muted);
        overflow-wrap: anywhere;
        white-space: pre-wrap;
    }
    .ocr-failure strong {
        font-size: 16px;
        color: var(--text);
    }
    .ocr-failure :global(> svg) {
        color: var(--accent);
    }
    .ocr-failure .row {
        gap: 8px;
        margin-top: 4px;
    }
    @media (max-height: 305px) {
        .review main {
            gap: 5px;
            padding-bottom: 6px;
        }
        .review .bar {
            height: 34px;
        }
        .edit-note {
            min-height: 25px;
            padding-bottom: 2px;
        }
        .review .source:not([hidden]) {
            min-height: 90px;
        }
        .review textarea {
            padding: 5px 10px;
            min-height: 32px;
        }
        .ocr-failure {
            gap: 6px;
            padding: 0 6px;
        }
    }
</style>
