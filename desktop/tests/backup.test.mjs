import { test } from 'node:test';
import assert from 'node:assert/strict';
import { backup, parseBackup, mergeBackup, csv, anki } from '../src/backup.ts';

const custom = 'custom-00000000-0000-0000-0000-000000000001';
const keys = ['Alt+Q', 'Ctrl+Alt+W', 'Alt+E', 'Alt+R'];
const prefs = {
    first: 'zh-Hans',
    second: 'en',
    theme: 'system',
    font: 16,
    lines: 4,
    blur: true,
    live: false,
    rate: 1,
    history: true,
    order: ['bing', 'openai', custom],
    enabled: ['bing', 'openai', custom],
    configs: {
        openai: { model: 'demo', key: 'secret', hasKey: true },
        [custom]: { url: 'https://example.org/v1/chat/completions', name: 'demo', model: 'hello', protocol: 'chat' },
    },
};
test('backup explicitly excludes keys, history and credential status', () => {
    const raw = backup(prefs, keys);
    assert.doesNotMatch(raw, /secret|hasKey|history/);
    const data = parseBackup(raw);
    assert.deepEqual(data.hotkeys, keys);
    const merged = mergeBackup({ ...prefs, order: [], enabled: [], configs: {}, history: false }, data);
    assert.deepEqual(merged.enabled, ['bing']);
    assert.deepEqual(merged.order, prefs.order);
    assert.equal(merged.history, false);
    assert.equal(merged.configs[custom].url, prefs.configs[custom].url);
});
test('invalid import is rejected without changing existing service instances', () => {
    const data = JSON.parse(backup(prefs, keys));
    data.services[2].config.url = 'http://remote.test';
    assert.throws(() => parseBackup(JSON.stringify(data)));
    data.services[2].config.url = 'https://somewhere.example';
    const merged = mergeBackup(prefs, parseBackup(JSON.stringify(data)));
    assert.equal(merged.configs[custom].url, prefs.configs[custom].url);
    data.services.push(data.services[0]);
    assert.throws(() => parseBackup(JSON.stringify(data)));
});
const words = [
    { text: '=1+1', result: '<b>hello "friend"\n第二行', time: 10, name: 'a' },
    { text: '=1+1', result: '第二家', time: 11, name: 'b' },
];
test('CSV quotes embedded delimiters and protects spreadsheet cells', () => {
    const result = csv(words);
    assert.ok(result.startsWith('\uFEFF'));
    assert.ok(result.includes('"\'=1+1"'));
    assert.ok(result.includes('""friend""'));
});
test('Anki export combines matching words, escapes markup and preserves line breaks', () => {
    const result = anki(words);
    assert.equal(result.split('\n').length, 3);
    assert.equal(result.split('\t').length, 2);
    assert.match(result, /&lt;b&gt;hello/);
    assert.match(result, /<br>第二行/);
    assert.match(result, /第二家/);
});
