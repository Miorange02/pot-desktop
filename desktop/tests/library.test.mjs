import { test } from 'node:test';
import assert from 'node:assert/strict';
import { changeHistory, readHistory, remember, reorder } from '../src/preferences.ts';

function storage(t, history = []) {
    const previous = globalThis.localStorage;
    t.after(() => { globalThis.localStorage = previous; });
    const values = new Map([['history', JSON.stringify(history)]]);
    globalThis.localStorage = {
        getItem: key => values.get(key) ?? null,
        setItem: (key, value) => values.set(key, value),
    };
}

test('history edits keep newer results and do not invent languages for old entries', t => {
    const item = { text: 'old', result: '旧', provider: 'bing', time: 101 };
    storage(t, [item]);
    remember('new', '新', 'local', 'auto', 'zh-Hans');
    const [latest, changed] = changeHistory(item, { text:'old',result:'旧的' });
    assert.equal(latest.source, 'auto');
    assert.equal(latest.target, 'zh-Hans');
    assert.deepEqual(changed, {...item, result:'旧的'});
    assert.throws(()=>changeHistory(item), /已更新/);
    assert.deepEqual(changeHistory(changed), [latest]);
});

test('editing a row refuses conflicting and oversized changes without overwriting other entries', t => {
    storage(t);
    remember('a', '甲', 'bing', 'en', 'zh-Hans');
    remember('b', '乙', 'bing', 'en', 'zh-Hans');
    const before = readHistory();
    assert.throws(()=>changeHistory(before[1], {text:'b',result:'乙'}), /相同原文/);
    assert.throws(()=>changeHistory(before[1], {text:'a',result:'甲'.repeat(1500000)}), /已满/);
    assert.deepEqual(readHistory(),before);
});

test('moving a provider keeps disabled services disabled and persists both directions', t => {
    storage(t);
    const prefs = { order:['local','bing','google'], enabled:['local','google'], configs:{bing:{scope:'manual'}} };
    reorder(prefs,'local','google');
    assert.deepEqual(prefs.order,['bing','google','local']);
    assert.deepEqual(prefs.enabled,['google','local']);
    reorder(prefs,'local','bing');
    reorder(prefs,'removed','local');
    reorder(prefs,'local','removed');
    assert.deepEqual(prefs.order,['local','bing','google']);
    assert.deepEqual(prefs.enabled,['local','google']);
    assert.deepEqual(JSON.parse(localStorage.getItem('preferences')),prefs);
});
