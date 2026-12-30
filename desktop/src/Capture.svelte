<script lang="ts">
    import { getCurrentWindow } from '@tauri-apps/api/window';
    import { invoke } from '@tauri-apps/api/core';
    const win = getCurrentWindow();
    const translate = new URLSearchParams(location.search).get('mode') === 'translate';
    let start = $state<{ x: number; y: number }>();
    let point = $state({ x: 0, y: 0 });
    let hint = $state('');
    let busy = false;
    const pixel = (v: number, limit: number) =>
        Math.max(0, Math.min(Math.floor(limit * devicePixelRatio), Math.round(v * devicePixelRatio)));
    function down(e: PointerEvent) {
        if (e.button === 2) {
            void win.destroy();
            return;
        }
        if (e.button !== 0 || busy) return;
        (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
        start = point = { x: e.clientX, y: e.clientY };
    }
    async function finish(e: PointerEvent) {
        if (!start || busy) return;
        const x = pixel(start.x, innerWidth),
            x2 = pixel(e.clientX, innerWidth);
        const y = pixel(start.y, innerHeight),
            y2 = pixel(e.clientY, innerHeight);
        start = undefined;
        if (Math.abs(x2 - x) < 3 || Math.abs(y2 - y) < 3) return;
        busy = true;
        try {
            await invoke('capture', { rect: [Math.min(x, x2), Math.min(y, y2), Math.abs(x - x2), Math.abs(y - y2)] });
        } catch (err) {
            hint = String(err);
            busy = false;
        }
    }
</script>

<svelte:window
    onkeydown={(e) => {
        if (e.key === 'Escape') void win.destroy();
    }}
/>
<div
    class="screen"
    role="application"
    onpointerdown={down}
    onpointermove={(e) => (point = { x: e.clientX, y: e.clientY })}
    onpointerup={finish}
    oncontextmenu={(e) => e.preventDefault()}
>
    {#if start}
        <div
            class="area"
            style:left={Math.min(start.x, point.x) + 'px'}
            style:top={Math.min(start.y, point.y) + 'px'}
            style:width={Math.abs(start.x - point.x) + 'px'}
            style:height={Math.abs(start.y - point.y) + 'px'}
        ></div>
    {:else}
        <span>{hint || (translate ? '框选区域并翻译' : '框选区域提取文字')}　·　Esc 取消</span>
    {/if}
</div>

<style>
    .screen {
        position: fixed;
        inset: 0;
        cursor: crosshair;
        touch-action: none;
        user-select: none;
        background: rgba(0, 0, 0, 0.01);
    }
    .screen span {
        position: absolute;
        top: 6vh;
        left: 50%;
        transform: translateX(-50%);
        color: white;
        background: #222e;
        padding: 9px 16px;
        border-radius: 12px;
    }
    .area {
        position: absolute;
        outline: 2px solid #4285ff;
        box-shadow: 0 0 0 200vw #0005;
        pointer-events: none;
    }
</style>
