import type { Preferences } from './preferences.ts';
export function formatText(text: string, p: Pick<Preferences, 'mergeLines' | 'cleanHan'>) {
    let result = text.replace(/\r\n?/g, '\n');
    if (p.mergeLines) result = result.replace(/[ \t]*\n[ \t]*/g, ' ');
    if (p.cleanHan)
        result = result.replace(
            /([\p{Script=Han}，。！？、；：“”「」《》])[ \t]+(?=[\p{Script=Han}，。！？、；：“”「」《》])/gu,
            '$1'
        );
    return result;
}

export type Point = { x: number; y: number };
export type Bounds = { left: number; top: number; right: number; bottom: number };

export function clamp(n: number, min: number, max: number) {
    return Math.max(min, Math.min(n, max));
}

// Keep the preview and the pixels passed to Windows on the same edges, including reverse drags.
export function selectionBox(a: Point, b: Point, width: number, height: number): Bounds {
    return {
        left: clamp(Math.min(a.x, b.x), 0, width),
        top: clamp(Math.min(a.y, b.y), 0, height),
        right: clamp(Math.max(a.x, b.x), 0, width),
        bottom: clamp(Math.max(a.y, b.y), 0, height),
    };
}
export function crop(a: Point, b: Point, width: number, height: number, dpr: number) {
    const box = selectionBox(a, b, width, height);
    const px = (n: number) => Math.round(n * dpr);
    const x = px(box.left),
        y = px(box.top);
    return [x, y, px(box.right) - x, px(box.bottom) - y];
}

export function sizeHint(w: number, h: number) {
    if (w < 3 || h < 3) return '选区太小，请重新拖动';
    if (w > 10000 || h > 10000 || w * h > 20000000) return '选区太大，请缩小范围';
    return '';
}

// Work in overlay coordinates. On staggered monitors the desktop bounds can include invisible gaps.
export function badgePosition(box: Bounds, screen: Bounds, width: number, height: number) {
    const margin = 9;
    const x = clamp(box.left, screen.left + margin, screen.right - width - margin);
    const above = box.top - height - margin;
    const below = box.bottom + margin;
    if (above >= screen.top + margin) return { x, y: above };
    if (below + height <= screen.bottom - margin) return { x, y: below };
    const y = clamp(box.top + margin, screen.top + margin, screen.bottom - height - margin);
    if (box.right + width + 2 * margin <= screen.right) return { x: box.right + margin, y };
    if (box.left - width - 2 * margin >= screen.left) return { x: box.left - width - margin, y };
    return { x, y };
}
