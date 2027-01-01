import { test } from 'node:test';
import assert from 'node:assert/strict';
import {formatText,crop,badgePosition,selectionBox,sizeHint} from '../src/extraction.ts';
import {autoSpeak,locale,chunks} from '../src/pronunciation.ts';
import {load} from '../src/preferences.ts';
import {capturePreferences} from '../src/storage.ts';
import {decode} from '../src/dictionary.ts';
import {probes,probeConfig,probeTypes,readProbe,runQueue} from '../src/diagnostics.ts';
test('OCR affects only the selected cleanup options, preserving punctuation and English word boundaries',()=>{
 const raw='阅 读  是  乐 趣 。\r\nEnglish words\r\nword  pair';
 assert.equal(formatText(raw,{cleanHan:true,mergeLines:false}),'阅读是乐趣。\nEnglish words\nword  pair');
 assert.equal(formatText(raw,{cleanHan:false,mergeLines:true}),'阅 读  是  乐 趣 。 English words word  pair');
 assert.equal(formatText('多行\n汉字',{cleanHan:true,mergeLines:true}),'多行汉字');
});
test('physical crops are clamped and direction independent on scaled desktops',()=>{
 for(const dpr of [1,1.25,1.5,1.75,2]){
  const a={x:12.5,y:36.6}, b={x:140.2,y:208};
  assert.deepEqual(crop(a,b,500,300,dpr),crop(b,a,500,300,dpr));
  assert.deepEqual(crop({x:-12,y:360},{x:598,y:-7},500,300,dpr),[0,0,500*dpr,300*dpr]);
 }
});
test('voice locale overrides and optional auto-play',()=>{
 const p={accent:'en-GB'};
 assert.equal(locale('test','auto',p),'en-GB');
 assert.equal(locale('test','auto',p,'en-US'),'en-US');
 assert.equal(locale('汉字','auto',p),'zh-CN');
 assert.equal(locale('apple','fr',p),'fr-FR');
 assert.equal(locale('こんにちは','auto',p),'ja-JP');
 assert.equal(locale('한국어','auto',p),'ko-KR');
 assert.equal(autoSpeak('word','word'),true);
 assert.equal(autoSpeak('short','sentence'),false);
 assert.equal(autoSpeak('all','phrase'),true);
 assert.equal(autoSpeak('off','word'),false);
});
test('long speech chunks preserve words and Unicode surrogate pairs',()=>{
 const text='a'.repeat(499)+'🍏'+'问题。'.repeat(600);
 const parts=chunks(text);
 assert.equal(parts.join(''),text);
 assert.ok(parts.every(p=>p.isWellFormed()&&p.length<=500));
 assert.equal(chunks('Hello World. '.repeat(100)).join(' '),'Hello World. '.repeat(100).trim());
});
test('first install adds offline dictionary, upgrading preserves service set and opt-outs',()=>{
 for(const prefs of [null,{}, {order:['bing'],enabled:[]},{order:['openai','bing_dict'],enabled:['openai']}]) {
  globalThis.localStorage={getItem:()=>JSON.stringify(prefs)};
  const p=load();
  assert.deepEqual(p.order,prefs?.order??['local','bing']);
  assert.deepEqual(p.enabled,prefs?.enabled??['local','bing']);
  assert.equal(p.extractionMode,'system');
  assert.equal(p.pronounce,'off');
  assert.equal(p.copyExtracted,false);
 }
 delete globalThis.localStorage;
});
test('offline result exposes senses, lemma and phonetics and can be exported as text',()=>{
 const raw=JSON.stringify({word:'went',meaning:'v. 去\nvi. 走',lemma:'go',baseExchange:'p:went/d:gone/i:going',phonetic:'went',tags:'cet4'});
 const a=decode('local',raw,'went');
 assert.equal(a.entry.meanings[1].part,'vi.');
 assert.equal(a.entry.phonetics[0].ipa,'went');
 assert.ok(a.text.includes('过去式 · 原形 go'));
 assert.ok(a.text.includes('过去分词 gone'));
 assert.ok(a.text.includes('四级'));
 assert.throws(()=>decode('local','{}','bogus'));
});
test('diagnostics cover every free service and cannot use a saved endpoint or prompt',()=>{
 assert.equal(probes.length,6);
 assert.equal(probes.flatMap(probeTypes).length,9);
 assert.equal(probeConfig('bing',{bing:{url:'https://example.com',hasKey:true,prompt:'foo'}},'system').url,undefined);
 assert.deepEqual(probeConfig('google',{google:{site:'web',prompt:'foo'}},'system'),{network:'system',site:'web'});
 assert.throws(()=>readProbe('google','hello'));
 assert.throws(()=>readProbe('google','Unusual traffic detected'));
 assert.equal(readProbe('google','你好\n世界'),'你好 世界');
});
test('diagnostics bound concurrency and stop scheduling when window closes',async()=>{
 let current=0,max=0,finished=0;
 const batch=async()=>{max=Math.max(max,++current);await new Promise(r=>setImmediate(r));current--;finished++};
 await runQueue(probes,batch,()=>false);
 assert.equal(max,3);
 assert.equal(finished,probes.length);
 finished=0;
 await runQueue(probes,batch,()=>finished>0);
 assert.equal(finished,3);
});

test('retired presets do not turn fallback services into automatic requests',()=>{
    const old={order:['bing','transmart','deepl','lingva','ecdict','yandex','google'],enabled:['transmart','google'],
        configs:{lingva:{url:'https://example.test'},google:{after:'transmart'}}};
    globalThis.localStorage={getItem:()=>JSON.stringify(old)};
    const migrated=load();
    delete globalThis.localStorage;
    assert.deepEqual(migrated.order,['bing','yandex','google']);
    assert.deepEqual(migrated.enabled,['google']);
    assert.deepEqual(migrated.configs,{google:{scope:'manual'}});
    assert.deepEqual(probes,['local','bing','google','yandex','bing_dict','cambridge_dict']);
});

test('overlay preview and OCR use the same clipped edges at fractional scales', () => {
    const a = { x: 900, y: 720 }, b = { x: 151, y: 201 };
    assert.deepEqual(selectionBox(a, b, 800, 600), {left:151, top:201, right:800, bottom:600});
    assert.deepEqual(crop(a, b, 800, 600, 1.25), [189, 251, 811, 499]);
    assert.ok(sizeHint(2, 80));
    assert.ok(sizeHint(10001, 80));
    assert.ok(sizeHint(5000, 4001));
    assert.equal(sizeHint(5000, 4000), '');
});

test('badge stays on the active display and outside edge selections when there is room', () => {
    const screen = { left: 800, top: 150, right: 1600, bottom: 750 };
    for (const box of [
        {left:1500, top:150, right:1600, bottom:201},
        {left:1400, top:600, right:1600, bottom:750},
        {left:820, top:150, right:1040, bottom:750},
        {left:500, top:120, right:1140, bottom:380},
    ]) {
        const { x, y } = badgePosition(box, screen, 136, 29);
        assert.ok(x>=800 && x+136<=1600 && y>=150 && y+29<=750);
        assert.ok(x>=box.right || y>=box.bottom || x+136<=box.left || y+29<=box.top);
    }
});

test('direct capture reads the same shade and recognition options as settings', () => {
    const previous = globalThis.localStorage;
    try {
        for (const [shade, expected] of [[0.35,0.35],[0.01,0.2],[1,0.8],['bad',0.48]]) {
            const saved = { shade, extractionMode:'plugin', ocrPlugin:'local-ocr', pluginLanguage:'en',
                configs:{'local-ocr':{url:'https://example.com'}}, network:'offline', ocrLanguage:'en-US' };
            globalThis.localStorage = {getItem:()=>JSON.stringify(saved)};
            const full = load();
            const quick = capturePreferences();
            assert.equal(quick.shade, expected);
            for (const key of Object.keys(quick)) assert.deepEqual(quick[key],full[key],key);
        }
        globalThis.localStorage = {getItem:()=>'{broken'};
        assert.equal(capturePreferences().shade,0.48);
        assert.equal(capturePreferences().extractionMode,'system');
    } finally {
        globalThis.localStorage = previous;
    }
});
