import { test } from 'node:test';
import assert from 'node:assert/strict';
import {classify,plan,term} from '../src/routing.ts';
test('separates words, phrases and short sentences without translating',()=>{
 for(const t of ["don't",'take-off','“hello!”','mother-in-law','café','英语','学习'])assert.equal(classify(t),'word',t);
 for(const t of ['look up','as soon as possible','machine learning','good morning','hello world','state of the art'])assert.equal(classify(t),'phrase',t);
 for(const t of ['I agree','Are you okay','it works','Who are you?','Have fun!','我喜欢吃苹果','推荐吗？','Hello\nWorld','This is good','hello world.','file.js','42','https://foo.bar'])assert.equal(classify(t),'sentence',t);
 assert.equal(classify('machine learning',1),'sentence');
 assert.equal(term('  “résumé,” '),'résumé');
});
const ids=['local','bing_dict','cambridge_dict','bing','openai'];
const route=(text,from='auto',to='zh-Hans',prefs={},network='system')=>plan(ids,prefs,text,from,to,classify(text),network);
const active=rs=>rs.filter(r=>!r.reason).map(r=>r.id);
test('dictionaries get a clean headword, translators get original text and sentences skip dictionaries',()=>{
 assert.deepEqual(active(route('It works')),['bing','openai']);
 assert.deepEqual(active(route('下午好','auto','en')),['bing_dict','bing','openai']);
 assert.deepEqual(active(route('楽しい')),['bing','openai']);
 assert.deepEqual(active(route('arbre','fr')),['bing','openai']);
 const r=route(' “hello!” ');
 assert.deepEqual(active(r),ids);
 assert.equal(r[0].query,'hello');
 assert.equal(r[3].query,' “hello!” ');
});
test('scope, fallback and offline controls suppress requests',()=>{
 const rules={openai:{scope:'sentence'},bing_dict:{scope:'word'},bing:{after:'openai'}};
 const routes=route('short phrase','en','zh-Hans',rules);
 assert.deepEqual(active(routes),['local','cambridge_dict']);
 assert.equal(route('hello','en','zh-Hans',{local:{scope:'manual'}})[0].reason,'按需查询');
 assert.equal(routes[3].after,'openai');
 assert.deepEqual(active(route('hello','en','zh-Hans',{},'offline')),['local']);
 assert.equal(route('long\ntext')[0].blocked,true);
 assert.deepEqual(active(route('I agree','auto','zh-Hans',{bing_dict:{scope:'all'}})),['bing_dict','bing','openai']);
});
import {snippet} from '../src/routing.ts';
test('word review context follows the right occurrence and stays small',()=>{
 const s='One word here. Select this word today! Next word.';
 const offset=s.indexOf('word today');
 assert.equal(snippet(s,offset,offset+4),'Select this word today!');
 assert.equal(snippet('这里有词。那是新词。下面一行',8,9),'那是新词。');
 assert.equal(snippet(s,0,-1),'');
 const huge='🍎'.repeat(500)+'apple'+'🍎'.repeat(900);
 const context=snippet(huge,1000,1005);
 assert.ok(context.includes('apple')&&context.isWellFormed()&&Array.from(context).length<=207);
});

import {pickWords} from '../src/routing.ts';
test('offline lookup choices retain textarea offsets even after emoji and collapse duplicates',()=>{
    const text="📚 Read it, READ... I'm reading a well-known book.";
    const words=pickWords(text);
    assert.deepEqual(words.map(x=>x.word),['Read','it',"I'm",'reading','a','well-known','book']);
    for(const item of words)assert.equal(text.slice(item.start,item.end),item.word);
    assert.equal(pickWords('“hello!”').length,0);
    assert.equal(pickWords('a b c d e f g h i j k l m n o').length,12);
});
