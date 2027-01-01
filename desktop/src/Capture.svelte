<script lang="ts">
    import { getCurrentWindow } from '@tauri-apps/api/window';
    import { invoke } from '@tauri-apps/api/core';
    import { ScanText, Languages, MousePointer2, AlertCircle, LoaderCircle } from '@lucide/svelte';
    import { capturePreferences } from './storage';
    import { badgePosition, clamp, crop, selectionBox, sizeHint, type Point } from './extraction';

    const win = getCurrentWindow();
    const params = new URLSearchParams(location.search);
    const translate = params.get('mode') === 'translate';
    const title = translate ? '截图翻译' : '文字提取';
    const prefs = capturePreferences();
    const plugin = prefs.extractionMode === 'plugin';
    const service = plugin ? prefs.configs[prefs.ocrPlugin] : prefs.vision;
    const remote = prefs.extractionMode !== 'system';
    const destination = (() => {
        try {
            return service?.url ? new URL(service.url).hostname : '';
        } catch {
            return '';
        }
    })();
    const blocked = remote && (!service || (!destination && (!plugin || service.url)) || prefs.network === 'offline');
    const setupError = prefs.network === 'offline' ? '仅离线模式，请切换到 Windows OCR' : '请先在设置中配置识别服务';
    const monitors = params
        .getAll('display')
        .map((s) => s.split(',').map(Number))
        .filter((d) => d.length === 4 && d.every(Number.isFinite) && d[2] > 0 && d[3] > 0);
    let width = $state(innerWidth),
        height = $state(innerHeight),
        scale = $state(devicePixelRatio);
    let start = $state<Point>();
    let point = $state<Point>({ x: 0, y: 0 });
    let monitor = $state(0);
    let hint = $state('');
    let busy = $state(false),
        closing = $state(false);
    let pointer = -1;
    let badgeWidth = $state(0),
        badgeHeight = $state(0);
    let display = $derived(monitors[monitor]);
    let screen = $derived(
        display
            ? {
                  left: display[0] / scale,
                  top: display[1] / scale,
                  right: (display[0] + display[2]) / scale,
                  bottom: (display[1] + display[3]) / scale,
              }
            : { left: 0, top: 0, right: width, bottom: height }
    );
    let box = $derived(start ? selectionBox(start, point, width, height) : undefined);
    let rect = $derived(start ? crop(start, point, width, height, scale) : []);
    let badge = $derived(box && badgePosition(box, screen, badgeWidth, badgeHeight));
    let problem = $derived(hint || (blocked ? setupError : ''));
    let promptWidth = $derived(Math.max(0, screen.right - screen.left - 16));

    function reset() {
        pointer = -1;
        start = undefined;
    }
    async function cancel() {
        if (busy || closing) return;
        closing = true;
        reset();
        try {
            await win.destroy();
        } catch {
            closing = false;
            hint = '无法关闭框选，请再按 Esc';
        }
    }
    function position(e: PointerEvent) {
        const x = e.clientX,
            y = e.clientY;
        const index = monitors.findIndex(
            ([left, top, w, h]) => x * scale >= left && x * scale < left + w && y * scale >= top && y * scale < top + h
        );
        if (index >= 0) monitor = index;
        return { x, y };
    }
    async function configure() {
        try {
            await invoke('open_ocr_settings');
            await cancel();
        } catch {
            hint = '无法打开识别设置';
        }
    }
    function down(e: PointerEvent) {
        if (e.button === 2) {
            void cancel();
            return;
        }
        if (!e.isPrimary || e.button !== 0 || busy || closing || blocked || start) return;
        const surface = e.currentTarget as HTMLElement;
        surface.setPointerCapture(e.pointerId);
        pointer = e.pointerId;
        hint = '';
        start = point = position(e);
    }
    function move(e: PointerEvent) {
        if (!e.isPrimary || busy || closing) return;
        if (e.buttons & 2) {
            void cancel();
            return;
        }
        if (!start) {
            position(e);
            return;
        }
        if (e.pointerId === pointer) point = position(e);
    }
    function lost(e: PointerEvent) {
        if (e.pointerId === pointer) reset();
    }
    async function finish(e: PointerEvent) {
        if (!start || busy || closing || pointer !== e.pointerId || e.button !== 0) return;
        const region = crop(start, position(e), width, height, scale);
        reset();
        hint = sizeHint(region[2], region[3]);
        if (hint) return;
        busy = true;
        try {
            await invoke('capture', {
                rect: region,
                language: prefs.ocrLanguage,
                vision: remote
                    ? {
                          ...service,
                          network: prefs.network,
                          ...(plugin ? { plugin: prefs.ocrPlugin, language: prefs.pluginLanguage } : {}),
                      }
                    : null,
            });
        } catch (err) {
            hint = String(err);
            busy = false;
        }
    }
    function resize() {
        if (width === innerWidth && height === innerHeight && scale === devicePixelRatio) return;
        width = innerWidth;
        height = innerHeight;
        scale = devicePixelRatio;
        reset();
    }
</script>

<svelte:window
    onkeydown={(e) => {
        if (e.key === 'Escape') void cancel();
    }}
    onblur={reset}
    onresize={resize}
    onmousedown={(e) => {
        if (e.button === 2) void cancel();
    }}
/>
<div
    class="screen"
    role="application"
    aria-label={title}
    style:--shade={prefs.shade}
    onpointerdown={down}
    onpointermove={move}
    onpointerup={finish}
    onpointercancel={lost}
    onlostpointercapture={lost}
    oncontextmenu={(e) => {
        e.preventDefault();
        void cancel();
    }}
>
    {#if box && badge}
        <div
            class="area"
            style:left={box.left + 'px'}
            style:top={box.top + 'px'}
            style:width={box.right - box.left + 'px'}
            style:height={box.bottom - box.top + 'px'}
        >
            <i></i><i></i><i></i><i></i>
        </div>
        <div
            class="size"
            bind:offsetWidth={badgeWidth}
            bind:offsetHeight={badgeHeight}
            style:left={badge.x + 'px'}
            style:top={badge.y + 'px'}
        >
            {#if translate}<Languages size={15} />{:else}<ScanText size={15} />{/if}
            {rect[2]} × {rect[3]} px
            {#if sizeHint(rect[2], rect[3]) && rect[2] >= 3 && rect[3] >= 3}<span>选区过大</span>{/if}
        </div>
    {:else}
        <div class="shade"></div>
        <div
            class="prompt"
            role="status"
            style:max-width={promptWidth + 'px'}
            style:left={(screen.left + screen.right) / 2 + 'px'}
            style:top={screen.top + clamp((screen.bottom - screen.top) / 12, 12, 64) + 'px'}
        >
            <div class="row">
                <div class={['icon', { warning: !!problem }]}>
                    {#if problem}<AlertCircle size={20} />{:else if busy}<LoaderCircle size={20} />
                    {:else if translate}<Languages size={20} />{:else}<ScanText size={20} />{/if}
                </div>
                <b>{title}</b>
                {#if !problem && !busy}<span class="guide"
                        ><MousePointer2 size={15} />拖动框选，松手{translate ? '翻译' : '提取'}</span
                    >
                {:else if busy}正在提取…{/if}
                {#if !busy}<span class="escape"><kbd>Esc</kbd> 或右键取消</span>{/if}
            </div>
            {#if problem}<div class="note">
                    {problem}
                    {#if blocked}<button onclick={configure}>识别设置</button>{/if}
                </div>
            {:else if remote}<div class="note">{destination ? '选区将发送到 ' + destination : '本机插件识别'}</div>{/if}
        </div>
    {/if}
</div>

<style>
    :global(html) {
        color-scheme: light;
        background: transparent;
    }
    .screen,
    .screen > * {
        transition: none;
        animation: none;
    }
    .screen {
        position: fixed;
        inset: 0;
        cursor: crosshair;
        touch-action: none;
        user-select: none;
        color: #fff;
        --tint: rgb(8 16 32 / var(--shade));
        --edge: #479bff;
    }
    .screen > * {
        position: absolute;
        pointer-events: none;
    }
    .shade {
        inset: 0;
        background: var(--tint);
    }
    .prompt,
    .size {
        background: #101b2df5;
        border: 1px solid #ffffff30;
        box-shadow:
            0 4px 14px #040b1b38,
            0 1px 3px #040b1b38;
    }
    .prompt {
        transform: translateX(-50%);
        width: max-content;
        padding: 9px 16px 9px 10px;
        border-radius: 14px;
    }
    .row,
    .guide,
    .escape,
    .size {
        display: flex;
        align-items: center;
        gap: 8px;
    }
    .row {
        flex-wrap: wrap;
        justify-content: center;
    }
    .icon {
        display: grid;
        place-items: center;
        width: 32px;
        height: 32px;
        border-radius: 9px;
        background: #2e78ed;
    }
    .warning {
        background: #9c5916;
    }
    b {
        font-size: 15px;
        font-weight: 600;
    }
    .guide,
    .escape {
        font-size: 13px;
        color: #e3eaf5;
        gap: 5px;
        white-space: nowrap;
        margin-left: 6px;
    }
    .guide {
        border-left: 1px solid #ffffff30;
        padding-left: 14px;
    }
    .escape {
        color: #c8d3e4;
    }
    kbd {
        font:
            12px/19px 'Segoe UI',
            sans-serif;
        color: #fff;
        border: 1px solid #ffffff50;
        border-bottom-width: 2px;
        padding: 0 5px;
        border-radius: 5px;
    }
    .note {
        max-width: min(460px, 85vw);
        overflow-wrap: anywhere;
        font-size: 13px;
        margin: 6px 0 2px 4px;
        color: #ffd796;
        text-align: center;
    }
    .note button {
        display: inline-flex;
        margin-left: 8px;
        pointer-events: auto;
        background: #ffffff1c;
        color: white;
    }
    .note button:hover {
        background: #ffffff30;
    }
    .size {
        font:
            600 12px/18px 'Segoe UI',
            sans-serif;
        font-variant-numeric: tabular-nums;
        white-space: nowrap;
        padding: 4px 9px;
        border-radius: 7px;
    }
    .size :global(svg) {
        color: #82baff;
    }
    .size span {
        color: #ffd796;
    }
    .area {
        box-shadow:
            0 0 0 1px var(--edge),
            0 0 0 200vmax var(--tint);
    }
    i {
        position: absolute;
        width: 13px;
        height: 13px;
        border: solid white;
        border-width: 3px 0 0 3px;
        border-radius: 3px 0 0;
        filter: drop-shadow(0 0 1px #074aa9);
    }
    i:first-child {
        top: -3px;
        left: -3px;
    }
    i:nth-child(2) {
        top: -3px;
        right: -3px;
        rotate: 90deg;
    }
    i:nth-child(3) {
        bottom: -3px;
        right: -3px;
        rotate: 180deg;
    }
    i:last-child {
        bottom: -3px;
        left: -3px;
        rotate: 270deg;
    }
</style>
