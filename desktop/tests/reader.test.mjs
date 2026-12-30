import { test } from 'node:test';
import assert from 'node:assert/strict';
import { Reader, destination } from '../src/reader.ts';

const request = { source: 'auto', text: ' Hello\n', provider: 'bing', target: 'zh-Hans', config: { model: '' } };
const begin = async () => {};

test('route by script with one-shot manual correction', () => {
    for (const input of ['implement', 'mañana', '今日は晴れ', 'カナ', '한국어', 'مرحبا', '2026', 'Run 中文 test now']) {
        assert.equal(destination(input), 'zh-Hans', input);
    }
    for (const input of ['繁體中文', '简体中文', '这个 function 怎么用', '𠀀', '手紙']) {
        assert.equal(destination(input), 'en', input);
    }
    assert.equal(destination('手紙', 'zh-Hans'), 'zh-Hans');
    assert.equal(destination('hello', 'fr'), 'fr');
});

test('preserve exact input and separate cache by language, model and provider', async () => {
    let calls = 0;
    const reader = new Reader(begin, async (_, req) => {
        assert.equal(req.text, request.text);
        calls++;
        return '你好';
    });
    const show = (c) => assert.equal(c.result, '你好');
    await reader.run([request], show);
    await reader.run([request], (c) => assert.ok(c.cached));
    await reader.run([request], show, true);
    await reader.run([{ ...request, target: 'de' }], show);
    await reader.run([{ ...request, provider: 'custom', config: { model: 'a' } }], show);
    await reader.run([{ ...request, provider: 'custom', config: { model: 'b' } }], show);
    assert.equal(calls, 5);
});

test('services start in parallel and a slow response cannot overwrite a new query', async () => {
    const pending = Promise.withResolvers();
    const cards = [];
    const reader = new Reader(begin, async (_, req) => {
        if (req.provider === 'custom') throw 'offline';
        return pending.promise;
    });
    const first = reader.run([request, { ...request, provider: 'custom' }], (c) => cards.push(c));
    await new Promise((resolve) => setImmediate(resolve));
    assert.deepEqual(cards, [{ provider: 'custom', error: 'offline' }]);
    await reader.run([], () => {});
    pending.resolve('old');
    await first;
    assert.equal(cards.length, 1);
});

test('blank requests skipped, errors are retryable', async () => {
    let calls = 0;
    const reader = new Reader(begin, async () => {
        calls++;
        throw 'timeout';
    });
    for (const text of ['   ', 'hi', 'hi']) await reader.run([{ ...request, text }], () => {});
    assert.equal(calls, 2);
});

test('retrying one provider does not cancel a pending result in another session', async () => {
    const slow = Promise.withResolvers();
    const cards = [];
    const bing = new Reader(begin, async () => 'fast');
    const custom = new Reader(begin, async () => slow.promise);
    const collect = (card) => cards.push(card.result);
    const pending = custom.run([{ ...request, provider: 'custom' }], collect);
    await bing.run([request], collect, true);
    slow.resolve('slow');
    await pending;
    assert.deepEqual(cards, ['fast', 'slow']);
});

test('disabling a busy instance ignores its late result', async () => {
    const slow = Promise.withResolvers();
    const cards = [];
    const reader = new Reader(begin, async () => slow.promise);
    const pending = reader.run([request], (c) => cards.push(c));
    await new Promise((resolve) => setImmediate(resolve));
    reader.cancel();
    slow.resolve('old');
    await pending;
    assert.equal(cards.length, 0);
});

test('manual source language changes and API model changes bypass earlier results', async () => {
    let calls = 0;
    const reader = new Reader(begin, async () => String(++calls));
    const base = { ...request, provider: 'openai', config: { model: 'a' } };
    for (const req of [base, { ...base, source: 'ja' }, { ...base, config: { model: 'b' } }, base]) {
        await reader.run([req], () => {});
    }
    assert.equal(calls, 3);
});

test('very long responses are rendered but do not consume the entire reader cache', async () => {
    let calls = 0;
    const r = new Reader(begin, async () => {
        calls++;
        return 'x'.repeat(140000);
    });
    await r.run([request], (card) => assert.equal(card.result.length, 140000));
    await r.run([request], (card) => assert.equal(card.cached, false));
    assert.equal(calls, 2);
});
