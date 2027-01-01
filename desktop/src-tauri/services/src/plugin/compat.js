// This file runs only in a fresh, resource-limited QuickJS context.
// No WebView objects, Tauri IPC, filesystem, subprocesses or Node modules.
const Body = {
    json: payload => ({type:"Json",payload}),
    form: payload => ({type:"Form",payload}),
    text: payload => ({type:"Text",payload}),
    bytes: payload => ({type:"Bytes",payload})
};
const ResponseType = { JSON:1,Text:2,Binary:3 };
async function tauriFetch(url,options={}) {
    const reply=JSON.parse(__request(JSON.stringify([url,options])));
    if(reply.failed)throw new Error('HTTP request failed');
    return reply;
}
const console={log(){},info(){},debug(){},error(){},warn(){}};
const utils={
    tauriFetch,
    http:{fetch:tauriFetch,Body,ResponseType},
    osType:"Windows_NT"
};
async function __call(fn) {
    const input=JSON.parse(__input);
    let latest;
    const options={config:input.config,utils,setResult(v){latest=v},detect:async()=>input.guess};
    const result=await fn(...input.args,options);
    const answer=result===undefined?latest:result;
    return JSON.stringify(answer instanceof ArrayBuffer ? Array.from(new Uint8Array(answer))
        : ArrayBuffer.isView(answer)?Array.from(answer):answer??null);
}
