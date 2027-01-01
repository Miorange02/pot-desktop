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
test('0.9 preferences round trip without credentials, media providers or device-specific proxies',()=>{
 const next={...prefs,volume:0.7,pronounce:'word',shade:0.45,phraseLimit:4,network:'https://private.example',speechMode:'custom',speech:{url:'https://private.example',model:'foo'},configs:{...prefs.configs,bing:{scope:'word',after:'openai'},openai:{temperature:0.4}}};
 const allKeys=[...keys,'Ctrl+Y','','',''];
 const raw=backup(next,allKeys);
 assert.doesNotMatch(raw,/private.example|speechMode/);
 const result=parseBackup(raw);
 assert.deepEqual(result.hotkeys,allKeys);
 assert.deepEqual(result.services[0].config,{scope:'word',after:'openai'});
 assert.equal(mergeBackup(prefs,result).volume,0.7);
 assert.equal(mergeBackup({...prefs,speechMode:'custom',pronounce:'off'},result).pronounce,'off');
 result.services[1].config.after='bing';
 assert.throws(()=>parseBackup(JSON.stringify(result)));
 result.services[1].config.after='';
 result.settings.shade=56;
 assert.throws(()=>parseBackup(JSON.stringify(result)));
});
test('plugin files, permissions and passwords cannot be transferred in a settings file',()=>{
    const plugin='plugin-'+'e'.repeat(32);
    const source={...prefs,order:[plugin,'bing'],enabled:[plugin,'bing'],configs:{[plugin]:{digest:'sample',url:'https://not-in-backup.test'},bing:{after:plugin}}};
    const serialized=backup(source,[...keys,'','','','']);
    assert.doesNotMatch(serialized,/plugin-|sample|not-in-backup/);
    const parsed=parseBackup(serialized);
    assert.equal(parsed.services[0].config.scope,'manual');
    const merged=mergeBackup(source,parsed);
    assert.equal(merged.configs[plugin].digest,'sample');
    assert.ok(merged.enabled.includes(plugin));
});
test('context is an optional spreadsheet column and escaped in Anki',()=>{
 const record={text:'apple',result:'苹果',name:'离线',time:2,context:'An <apple> & a pear.'};
 assert.equal(csv([record]).split('\r\n')[0].split(',').length,5);
 assert.equal(csv(words).split('\r\n')[0].split(',').length,4);
 assert.match(anki([record]),/An &lt;apple&gt; &amp; a pear/);
});

test('pause binding survives export and older key lists are still accepted',()=>{
    const defaults=prefs;
    for(const count of [4,8,9]){
        const list=Array(count).fill('');
        if(count===9)list[8]='Alt+F8';
        assert.deepEqual(parseBackup(backup(defaults,list)).hotkeys,list);
    }
});

test('old backups skip retired entries, keep their dependents manual and isolate changed DeepL addresses',()=>{
    const raw=JSON.parse(backup(prefs,keys));
    raw.services.push({id:'deepl',config:{},enabled:true});
    raw.services[0].config.after='deepl';
    raw.services.push({id:'deepl_cloud',config:{url:'https://gateway.example/v2/translate'},enabled:true});
    const result=parseBackup(JSON.stringify(raw));
    const merged=mergeBackup({...prefs,configs:{...prefs.configs,deepl_cloud:{hasKey:true}}},result);
    assert.equal(merged.order.includes('deepl'),false);
    assert.equal(merged.configs.bing.scope,'manual');
    assert.equal(merged.configs.deepl_cloud.hasKey,false);
    assert.equal(merged.enabled.includes('deepl_cloud'),false);
    raw.services.at(-1).config.url='http://gateway.example/';
    assert.throws(()=>parseBackup(JSON.stringify(raw)));
});
