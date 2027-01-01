"""Run from desktop/ after npm run build. Requires Playwright and Chromium.
Uses simulated Tauri IPC. No remote service or account is contacted."""

from playwright.sync_api import sync_playwright
import http.server, threading, os, shutil, json

os.chdir("dist")


class Handler(http.server.SimpleHTTPRequestHandler):
    def log_message(self, *args):
        pass


server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler)
threading.Thread(target=server.serve_forever, daemon=True).start()
with sync_playwright() as p:
    b = p.chromium.launch(executable_path=shutil.which("chromium"), headless=True)
    ctx = b.new_context()
    ctx.add_init_script(r"""window.calls=[];window.commands=[];window.samples=[];window.voices=[];
 window.currentKeys=['Alt+Q','Alt+W','Alt+E','Alt+R','','','','',''];
 window.events={};window.listeners=[];
 window.paused=false;
 window.localAnswer=(text)=>JSON.stringify(window.entries?.[text]??{word:text.toLowerCase(),meaning:'n. 阅读，朗读\nv. 阅读，看懂',phonetic:'ˈriːdɪŋ',tags:'cet4 gk',exchange:'0:read',lemma:'read',baseExchange:'i:reading/p:read/d:read'});
 window.bingAnswer='<div class="qdef"><div class="hd_area"><h1>hello</h1></div><div class="hd_prUS">美 [həˈloʊ]</div><div class="hd_pr">英 [həˈləʊ]</div><ul><li><span class="pos">n.</span><span class="def">问候</span></li></ul></div>';
 window.cambridgeAnswer='<div class="def-block"><span class="def">greeting</span><div class="def-body"><span class="trans">你好</span><div class="examp"><span class="eg">Hello, Tom!</span><span class="trans">你好，汤姆！</span></div></div></div>';
 window.Audio=class {play(){return Promise.resolve()} pause(){}};

 window.__TAURI_INTERNALS__={metadata:{currentWindow:{label:location.search.slice(1).split('&')[0]}},transformCallback:f=>listeners.push(f)-1,
 invoke:async(cmd,args)=>{
 commands.push(cmd);
 if(cmd==='startup')return window.startupEnabled=args.enabled??window.startupEnabled??false;
 if(cmd==='check_update')return {version:'0.10.0',newer:true};
 if(cmd==='plugin:event|listen'){events[args.event]=listeners[args.handler];return args.handler}
 if(cmd==='recapture')window.retryMode=args.translate;
 if(cmd==='capture_ready'){
    const shade=document.querySelector('.shade'), r=shade.getBoundingClientRect();
    window.firstShade=[args.ticket,r.width,r.height,getComputedStyle(shade).backgroundColor];
 }
 if(cmd==='capture'){window.region=args.rect;window.snap=args}
 if(cmd==='take_selection')return window.selection??{text:'Hello World',translate:!location.hash,captured:!!location.hash};
 if(cmd==='take_page'){const x=window.tab;window.tab=null;return x}
 if(cmd==='hotkeys')return [...currentKeys];
 if(cmd==='set_hotkey'){currentKeys[args.index]=args.key;return null}
 if(cmd==='shortcut_status')return {paused,active:currentKeys.map(k=>!!k&&!paused)};
 if(cmd==='media_options')return {languages:[{name:'English',tag:'en-US'},{name:'简体中文',tag:'zh-CN'}],voices:[{name:'David',id:'US1',lang:'en-US'},{name:'Sarah',id:'UK2',lang:'en-GB'}]};
 if(cmd==='synthesize'){voices.push(args);return new ArrayBuffer(100)}
 if(cmd==='inspect_extension')return {id:'plugin-'+'1'.repeat(32),digest:'fakehash',manifest:{name:'Sample',kind:'translate',needs:[{key:'apiKey',display:'API Key'}],language:{'zh_cn':'zh','en':'en','auto':'auto'}}};
 if(cmd==='save_extension'){window.extensionConfig=args.config;return null}
 if(cmd==='account'){window.savedAccount=args.config;return null}
 if(cmd==='export_data'){window.savedFile=args;return "picoExports/test."+args.kind;}
 if(cmd==='restore_hotkeys')return null;
 if(cmd==='test_service'){
   samples.push(args);
   if(args.provider==='local')return localAnswer('hello');
   if(args.provider==='bing_dict')return window.testBing??bingAnswer;
   if(args.provider==='cambridge_dict')return cambridgeAnswer;
   if(args.provider==='google'&&args.sentence&&args.config.site==='web')throw '无法连接翻译服务';
   return '你好';
 }
 if(cmd==='translate'){
    calls.push(args);
    if(args.provider==='local')return localAnswer(args.text);
    if(args.provider==='bing_dict')return window.testBing??bingAnswer;
    if(args.provider==='cambridge_dict')return cambridgeAnswer;
    if(args.provider==='bing'&&args.text==='failure')throw '连接失败';
    if(args.provider==='openai'){
        if(args.config.stream && args.text==='Hello World' && !window.firstStream){
            window.firstStream=true;
            args.progress.onmessage('你好，');
            await new Promise(resolve=>window.finishStream=resolve);
        }
        return '你好，世界';
    }
    if(args.provider==='google')throw Array(8).fill('error').join('\n');
    return '你好世界';
 }
 return 1;
 }};""")
    if os.environ.get("POT_DICTIONARY_SAMPLES"):
        with open(os.environ["POT_DICTIONARY_SAMPLES"],encoding="utf8") as sample:
            ctx.add_init_script("window.entries="+json.dumps(json.load(sample)))
    errors = []

    def openpage(label, width, height):
        page = ctx.new_page()
        page.set_viewport_size({"width": width, "height": height})
        page.set_default_timeout(12000)
        page.on("pageerror", lambda e: errors.append(e.stack or str(e)))
        entry = "capture.html" if label.split("&")[0] == "capture" else "index.html"
        page.goto("http://127.0.0.1:%s/%s?%s" % (server.server_port, entry, label))
        return page

    def shot(page,name):
        folder=os.environ.get("POT_SCREENSHOTS")
        if folder:
            os.makedirs(folder,exist_ok=True)
            page.screenshot(path=os.path.join(folder,name+".png"))
    settings = openpage("settings", 800, 600)
    settings.get_by_role("button",name="常规设置",exact=True).click()
    startup = settings.get_by_label("开机自启动")
    startup.wait_for()
    assert not startup.is_checked()
    startup.check()
    assert settings.evaluate("startupEnabled")
    startup.uncheck()
    assert not settings.evaluate("startupEnabled")
    settings.get_by_role("button",name="关于",exact=True).click()
    assert not settings.evaluate("commands.includes('check_update')")
    settings.get_by_text("检查更新",exact=True).click()
    settings.get_by_text("发现新版本 0.10.0",exact=False).wait_for()
    settings.get_by_role("button",name="网络检测",exact=True).click()
    settings.get_by_text("检测全部",exact=True).wait_for()
    assert not settings.locator('[title*="复制检测结果"]').count()
    settings.close()
    assert not errors, errors
    print("OK startup, manual update and network controls")
    # Simulate a cold module cache without a click, move or animation frame.
    panel = ctx.new_page()
    panel.set_viewport_size(dict(width=800, height=600))
    panel.set_default_timeout(6000)
    panel.on("pageerror", lambda e: errors.append(e.stack or str(e)))
    def delay_bundle(route):
        if '/assets/capture-' in route.request.url:
            held.append(route)
        else:
            route.continue_()
    panel.route("**/*.js", delay_bundle)
    for ticket in range(1, 5):
        held = []
        panel.goto("http://127.0.0.1:%s/capture.html?capture&mode=text&display=0,0,800,600&ticket=%s" %
                   (server.server_port, ticket), wait_until="commit")
        panel.wait_for_function("!!document.body")
        panel.wait_for_timeout(130)
        assert held and not panel.evaluate("commands.includes('capture_ready')")
        for route in held:
            route.continue_()
        panel.wait_for_function("!!window.firstShade")
        assert panel.evaluate("firstShade") == [ticket,800,600,'rgba(8, 16, 32, 0.48)']
        assert panel.evaluate("commands.filter(c=>c==='capture_ready').length===1&&!commands.includes('capture')")
    panel.close()
    print("Four cold overlay layouts ready before any pointer input")

    probe = openpage("reader", 374, 500)
    probe.get_by_label('bing').get_by_text("你好世界").wait_for()
    requests = probe.evaluate("calls.length")
    def receive_probe(**extra):
        probe.evaluate("value=>{window.selection=value;return events['selection-ready']({})}",
                       {"text":"","translate":False,**extra})
    receive_probe(error="未读到选区，可粘贴文字或框选翻译", offerCapture=True)
    assert probe.locator("textarea").input_value() == ""
    assert probe.evaluate("document.activeElement.tagName==='TEXTAREA'")
    shot(probe,"selection-miss")
    probe.get_by_role("button",name="框选翻译").click()
    probe.wait_for_function("window.retryMode===true")
    receive_probe(error="密码框不支持划词")
    assert not probe.locator(".selection-miss").count()
    receive_probe(error="读取选区超时，可重试或框选翻译", offerCapture=True)
    probe.locator("textarea").fill("manual")
    assert not probe.locator(".selection-miss").count()
    receive_probe()
    assert not probe.get_by_role("status").count()
    assert probe.evaluate("calls.length") == requests
    receive_probe(text="new selection", translate=True)
    probe.wait_for_function("calls.some(c=>c.text==='new selection')")
    assert not probe.locator(".selection-miss").count()
    probe.close()
    print("No stale query after selection failure, OCR retry and manual input OK")
    reader = openpage("reader", 374, 500)
    reader.get_by_label('bing').get_by_text("你好世界").wait_for()
    reader.get_by_title("偏好设置").click()
    assert "open_settings" in reader.evaluate("commands")
    cfg = openpage("settings", 900, 650)
    cfg.get_by_text("添加内置服务").wait_for()
    quick = cfg.locator(".tile").all_inner_texts()
    assert "小牛翻译" in quick and "智谱 GLM" in quick
    assert all("OpenAI" not in name for name in quick)
    shot(cfg,"settings")
    cfg.get_by_text("添加内置服务").click()
    assert cfg.locator(".tile").count() == 26
    cfg.get_by_text("免密钥", exact=True).first.click()
    assert cfg.locator(".tile").count() == 6
    cfg.get_by_text("词典", exact=True).click()
    assert cfg.locator(".tile").count() == 3
    for name, expected in [("剑桥词典", "你好  ·  greeting"), ("必应词典", "n. 问候")]:
        cfg.locator(".tile").filter(has_text=name).click()
        cfg.get_by_text("测试连接").click()
        cfg.get_by_text(expected, exact=False).wait_for()
        cfg.get_by_title("返回", exact=True).click()
    cfg.get_by_text("全部", exact=True).click()
    cfg.get_by_placeholder("搜索服务").fill("OpenAI")
    cfg.get_by_text("OpenAI Responses").click()
    cfg.locator("[type=password]").fill("dummy-test-only")
    cfg.get_by_text("测试连接").click()
    cfg.get_by_text("测试成功", exact=False).wait_for()
    cfg.get_by_text("保存并启用").click()
    cfg.get_by_label("启用OpenAI Responses").wait_for()
    assert "dummy-test-only" not in cfg.evaluate("JSON.stringify(localStorage)")
    cfg.get_by_text("谷歌翻译", exact=True).click()
    cfg.get_by_text("保存并启用").click()
    cfg.get_by_label("启用谷歌翻译").wait_for()
    reader.wait_for_function("JSON.parse(localStorage.preferences).enabled.includes('google')")
    reader.get_by_text("翻译", exact=True).click()
    reader.get_by_text("你好，", exact=True).wait_for()
    assert not reader.locator("[aria-label=openai]").get_by_title("加入生词本").count()
    reader.evaluate("finishStream()")
    reader.get_by_text("你好，世界", exact=True).wait_for()
    reader.get_by_label("google").get_by_text("展开全文").wait_for()

    reader.get_by_label("google").get_by_text("展开全文").click()
    assert reader.get_by_text("收起全文").is_visible()
    card = reader.locator("[aria-label=google]")
    disable = card.get_by_role("button", name="停用此服务", exact=True)
    confirm = card.get_by_role("button", name="确认停用", exact=True)
    fold = card.get_by_title("折叠服务")
    assert disable.bounding_box()["x"] < fold.bounding_box()["x"]
    disable.click()
    assert confirm.is_visible()
    assert cfg.get_by_label("启用谷歌翻译").is_checked()
    assert not reader.locator("[aria-label=bing]").get_by_text("确认停用").count()
    before = reader.evaluate("commands.length")
    reader.keyboard.press("Escape")
    assert disable.is_visible()
    assert 'plugin:window|hide' not in reader.evaluate("n=>commands.slice(n)",before)
    disable.click()
    fold.click()
    assert disable.is_visible()
    card.get_by_title("展开服务").click()
    disable.click()
    confirm.wait_for(state="hidden", timeout=5000)
    assert cfg.get_by_label("启用谷歌翻译").is_checked()
    disable.click()
    shot(reader,"disable-confirmation")
    confirm.click()
    cfg.wait_for_function(
        '!document.querySelector("[aria-label=启用谷歌翻译]").checked'
    )
    cfg.get_by_text("自定义服务", exact=True).click()
    cfg.get_by_label("接口类型").select_option("json")
    cfg.get_by_label("名称", exact=True).fill("JSON")
    cfg.get_by_label("完整接口地址").fill("https://example.org/translate")
    cfg.get_by_label("JSON 请求体").fill("{invalid")
    cfg.get_by_text("保存并启用").click()
    cfg.get_by_role("alert").wait_for()
    cfg.get_by_title("返回", exact=True).click()
    cfg.get_by_text("自定义服务", exact=True).click()
    cfg.get_by_label("名称", exact=True).fill("One")
    cfg.get_by_label("完整接口地址").fill("https://example.org/v1/chat/completions")
    cfg.get_by_label("模型", exact=True).fill("test-model")
    cfg.get_by_text("保存并启用").click()
    reader.get_by_text("One", exact=True).wait_for()
    reader.get_by_text("翻译", exact=True).click()
    reader.wait_for_function("calls.some(c=>c.config.model==='test-model')")
    cfg.get_by_text("One", exact=True).click()
    cfg.get_by_text("移除服务", exact=True).click()
    cfg.get_by_text("确认移除").click()
    reader.get_by_text("One", exact=True).wait_for(state="detached")
    reader.locator("[aria-label=bing]").get_by_title("加入生词本").click()
    cfg.get_by_text("生词本", exact=True).first.click()
    cfg.get_by_text("Hello World", exact=True).wait_for()
    cfg.get_by_text("隐藏释义", exact=True).click()
    assert not cfg.locator("details p").is_visible()
    cfg.locator("summary").click()
    assert cfg.locator("details p").is_visible()
    cfg.get_by_text("导出 CSV").click()
    assert "Hello World" in cfg.evaluate("savedFile.content")
    cfg.get_by_text("导出 Anki").click()
    assert "#separator:tab" in cfg.evaluate("savedFile.content")
    cfg.get_by_title("移出生词本").click()
    reader.locator("[aria-label=bing]").get_by_title("加入生词本").wait_for()
    cfg.get_by_text("常规设置", exact=True).first.click()
    cfg.get_by_text("导出配置", exact=True).click()
    payload = cfg.evaluate("savedFile.content")
    assert len(json.loads(payload)["hotkeys"])==9
    assert "dummy-test-only" not in payload and "Hello World" not in payload
    cfg.locator("input[type=file]").set_input_files(
        {"name": "pico.json", "mimeType": "application/json", "buffer": payload.encode()}
    )
    cfg.get_by_text("同时恢复快捷键").click()
    cfg.get_by_text("确认导入").click()
    cfg.get_by_text("配置已导入", exact=False).wait_for()
    assert "restore_hotkeys" in cfg.evaluate("commands")
    cfg.get_by_text("在本机保存翻译历史").click()
    cfg.get_by_text("历史记录", exact=True).first.click()
    reader.locator("textarea").fill("second")
    reader.locator("textarea").press("Enter")
    cfg.get_by_text("second", exact=True).first.wait_for()
    reader.get_by_label("目标语言").select_option("fr")
    reader.wait_for_function("calls.some(x=>x.target==='fr')")
    cfg.get_by_text("快捷键设置", exact=True).first.click()
    cfg.get_by_text("Alt+Q").click()
    cfg.keyboard.press("Alt+J")
    cfg.get_by_text("Alt+J").wait_for()
    ocr = openpage("reader#ocr", 374, 500)
    ocr.wait_for_function("commands.includes('plugin:window|show')")
    assert not ocr.evaluate("calls")
    assert ocr.locator("textarea").input_value() == "Hello World"
    capture = openpage("capture", 800, 600)
    capture.get_by_text("文字提取", exact=True).wait_for()
    assert capture.locator('.shade').evaluate("""e => {
        const css = getComputedStyle(e);
        return css.backgroundColor === 'rgba(8, 16, 32, 0.48)' &&
            css.transitionDuration === '0s' && !document.getAnimations().length;
    }""")
    capture.mouse.move(460, 380)
    capture.mouse.down()
    capture.evaluate("dispatchEvent(new Event('resize'))")
    capture.mouse.move(120, 200)
    capture.mouse.up()
    capture.wait_for_function("window.region")
    assert capture.evaluate("region") == [120, 200, 340, 180]
    # Chorded mouse buttons do not emit a second pointerdown in WebView2.
    for key in ['right','Escape','blur','lostpointercapture','pointercancel']:
        panel=openpage("capture",800,600)
        panel.get_by_text("文字提取",exact=True).wait_for()
        panel.mouse.move(200,200)
        panel.mouse.down()
        panel.mouse.move(850,610)
        assert panel.locator('.area').bounding_box()==dict(x=200,y=200,width=600,height=400)
        if key=='right':
            panel.mouse.click(411,420,button="right")
        elif key=='Escape':
            panel.keyboard.press(key)
        elif key=='blur':
            panel.evaluate("dispatchEvent(new Event('blur'))")
        else:
            panel.locator('.screen').dispatch_event(key,{'pointerId':1})
        panel.mouse.up()
        assert not panel.evaluate("window.snap")
        if key in ['right','Escape']:
            assert panel.evaluate("commands.filter(c=>c==='plugin:window|destroy').length")==1
        else:
            panel.mouse.click(20,10)
            panel.get_by_text("选区太小",exact=False).wait_for()
            panel.mouse.move(20,10)
            panel.mouse.down()
            panel.mouse.move(40,50)
            panel.mouse.up()
            assert panel.evaluate('region')==[20,10,20,40]
        panel.close()

    dual=openpage('capture&display=800,160,800,440&display=0,0,800,600',1600,600)
    dual.get_by_text("文字提取",exact=True).wait_for()
    assert dual.locator('.prompt').bounding_box()['x']>800
    dual.mouse.move(120,80)
    assert dual.locator('.prompt').bounding_box()['x']<800
    dual.mouse.down()
    dual.mouse.move(1598,220)
    dual.wait_for_timeout(100)
    badge=dual.locator('.size').bounding_box()
    assert badge['x']>=800 and badge['y']>=220 and badge['x']+badge['width']<=1600
    dual.mouse.up()
    assert dual.evaluate('region')==[120,80,1478,140]
    dual.close()
    # A right-click tray command can select a page in an already open window.
    def tray(name):
        cfg.evaluate("(name)=>{window.tab=name;events['settings-page']({payload:null})}",name)
        cfg.locator(".pane > header").get_by_text(name,exact=True).wait_for()
    def change_settings(patch):
        cfg.evaluate("(change)=>{const p=JSON.parse(localStorage.preferences);Object.assign(p,change);localStorage.preferences=JSON.stringify(p);dispatchEvent(new StorageEvent('storage',{key:'preferences'}))}",patch)
    def lookup(t,translate=True,captured=False):
        reader.evaluate("payload=>{window.selection=payload;return events['selection-ready']({payload:null})}",{"text":t,"translate":translate,"captured":captured})
    tray("生词本")
    tray("快捷键设置")
    cfg.evaluate("window.paused=true;events['shortcut-status']({})")
    cfg.get_by_text("快捷键已暂停",exact=False).wait_for()
    assert cfg.get_by_label('文字提取快捷键',exact=True).is_disabled()
    cfg.evaluate("window.paused=false;events['shortcut-status']({})")
    cfg.get_by_title('清除文字提取快捷键').click()
    assert cfg.get_by_label('文字提取快捷键',exact=True).inner_text()=='未设置'
    cfg.get_by_label('文字提取快捷键',exact=True).click()
    cfg.keyboard.press("Alt+E")
    cfg.get_by_text("Alt+E").wait_for()
    cfg.get_by_label("暂停 / 恢复快捷键",exact=True).click()
    cfg.keyboard.press("Alt+F8")
    cfg.get_by_text("Alt+F8",exact=True).wait_for()
    assert cfg.evaluate("currentKeys[8]")=="Alt+F8"
    shot(cfg,"keys")
    tray("发音")
    cfg.get_by_label('默认英文口音').select_option("en-GB")
    cfg.get_by_label('音色 · en-GB').select_option('UK2')
    cfg.get_by_title('试听已保存的声音').click()
    cfg.wait_for_function("voices.length===1")
    assert cfg.evaluate('voices[0].voice')=='UK2'
    assert cfg.evaluate('voices[0].config') is None
    cfg.get_by_title('停止朗读',exact=True).click()
    cfg.get_by_label('自动朗读原文').select_option("word")
    shot(cfg,"speech")
    cfg.get_by_label('发音引擎').select_option('custom')
    cfg.get_by_label("API Key").fill("dummy-tts")
    cfg.get_by_text("保存并启用",exact=True).click()
    cfg.get_by_text("已保存并启用自定义服务").wait_for()
    cfg.get_by_title('试听已保存的声音').click()
    cfg.wait_for_function("voices.length===2")
    assert cfg.evaluate('voices[1].config.voice')=='alloy'
    assert 'dummy-tts' not in cfg.evaluate("JSON.stringify(localStorage)")
    cfg.get_by_label('发音引擎').select_option("system")
    tray("文字提取")
    cfg.get_by_label("识别语言",exact=False).first.select_option("zh-CN")
    cfg.get_by_text("合并识别结果中的换行",exact=True).click()
    shot(cfg,"ocr")
    new_capture=openpage("capture&mode=translate&display=0,0,1000,650",1000,650)
    new_capture.get_by_text("截图翻译",exact=True).wait_for()
    # A simulated background is visible through the transparent capture window.
    new_capture.evaluate("""()=>{
        const paper=document.createElement('article');
        paper.style.cssText='position:absolute;z-index:-1;inset:0;padding:140px 130px;background:#fbfaf6;color:#222d3b;line-height:1.7;font-family:Georgia,serif;font-size:22px;white-space:normal';
        paper.innerHTML='<small>READING  /  01</small><h1>In the library</h1><p>At the end of the long hall stood a wooden desk, its edges polished by generations of readers. A book lay open in a pool of warm light.</p><p>A single ray of sunlight fell across the page, and for a moment the little notes in the margin were easier to read than the printed words.</p>';
        document.body.prepend(paper);
    }""")
    shot(new_capture,"overlay")
    new_capture.mouse.move(117,313)
    new_capture.mouse.down()
    new_capture.mouse.move(873,420)
    assert not new_capture.evaluate("document.getAnimations().length")
    shot(new_capture,"selecting")
    new_capture.mouse.up()
    new_capture.wait_for_function('window.snap')
    assert new_capture.evaluate('snap')=={'rect':[117,313,756,107],'language':'zh-CN','vision':None}
    cfg.get_by_label('文字提取引擎').select_option('custom')
    cfg.get_by_label('完整接口地址').fill('https://example.com/v1/chat/completions')
    cfg.get_by_label('识别提示词').fill('测试专用')
    cfg.get_by_label('API Key').fill('dummy-ocr')
    cfg.get_by_text('保存并启用',exact=True).click()
    cfg.get_by_text('已保存并启用自定义服务').wait_for()
    assert 'dummy-ocr' not in cfg.evaluate("JSON.stringify(localStorage)")
    cloud=openpage("capture",800,600)
    cloud.get_by_text('选区将发送到 example.com').wait_for()
    cloud.mouse.move(100,100)
    cloud.mouse.down()
    cloud.mouse.move(200,300)
    cloud.mouse.up()
    cloud.wait_for_function('window.snap')
    assert cloud.evaluate('snap.vision.prompt')=='测试专用'
    assert cloud.evaluate('snap.vision.hasKey')
    change_settings({'network':'offline'})
    blocked=openpage('capture',800,600)
    blocked.get_by_text('仅离线模式',exact=False).wait_for()
    blocked.mouse.move(100,220)
    blocked.mouse.down()
    blocked.mouse.move(240,320)
    blocked.mouse.up()
    assert not blocked.evaluate('window.snap')
    blocked.get_by_role('button',name='识别设置').click()
    assert blocked.evaluate("commands.includes('open_ocr_settings') && commands.includes('plugin:window|destroy')")
    blocked.close()
    change_settings({'network':'system'})
    cfg.get_by_label('文字提取引擎').select_option('system')
    change_settings({"live":True,"order":["local","bing","bing_dict","cambridge_dict"],"enabled":["local","bing","bing_dict","cambridge_dict"],"configs":{}})
    reader.evaluate("calls=[];voices=[]")
    lookup("阅 读 使\n我 快 乐",False,True)
    reader.get_by_text('Windows 本机识别',exact=False).wait_for()
    assert reader.get_by_label('原文',exact=True).input_value()=='阅读使我快乐'
    reader.locator("textarea").fill("I agree.")
    reader.wait_for_timeout(750)
    assert not reader.evaluate("calls")
    assert not reader.evaluate("voices")
    reader.locator("textarea").press("Enter")
    reader.wait_for_function("calls.length>0")
    assert reader.evaluate("calls.map(a=>a.provider)")==['bing']
    reader.locator('.bar').get_by_text('文字提取',exact=True).wait_for()
    reader.evaluate("calls=[];Object.defineProperty(navigator,'clipboard',{configurable:true,value:{writeText: async t=>window.written=t}})")
    lookup("At the end of the long hall stood a wooden desk, its edges polished by generations of readers. A book lay open in a pool of warm light.",False,True)
    shot(reader,'extraction')
    change_settings({'copyExtracted':True})
    lookup('阅 读\nHello',False,True)
    assert reader.evaluate('written')=='阅读 Hello'
    change_settings({'copyExtracted':False})
    reader.get_by_title('还原识别原文').click()
    assert reader.locator('textarea').input_value()=='阅 读\nHello'
    reader.get_by_title('合并换行').click()
    assert reader.locator('textarea').input_value()=='阅读 Hello'
    reader.get_by_title('复制原文').click()
    reader.get_by_text('已复制',exact=True).wait_for()
    assert reader.evaluate('written')=='阅读 Hello'
    reader.get_by_title('清空').click()
    reader.locator('textarea').fill('Still editing')
    reader.locator('textarea').press('Shift+Enter')
    reader.wait_for_timeout(750)
    assert not reader.evaluate('calls')
    reader.set_viewport_size({'width':340,'height':250})
    assert reader.locator('main').evaluate('m=>m.scrollHeight<=m.clientHeight && m.scrollWidth<=m.clientWidth')
    reader.set_viewport_size({'width':374,'height':500})
    lookup('   ',True,True)
    reader.get_by_text('文字提取失败',exact=True).wait_for()
    reader.get_by_text('识别设置',exact=True).click()
    assert 'open_ocr_settings' in reader.evaluate('commands')
    reader.get_by_text('重新框选',exact=True).click()
    assert reader.evaluate('retryMode') is True
    assert not reader.evaluate('calls')
    reader.evaluate('calls=[]')
    lookup(" “hello!” ")
    reader.locator('[aria-label=bing_dict]').get_by_text("问候",exact=False).wait_for()
    assert reader.evaluate("calls.map(c=>[c.provider,c.text])")==[['local','hello'],['bing',' “hello!” '],['bing_dict','hello'],['cambridge_dict','hello']]
    assert reader.evaluate('voices[0].lang')=='en-GB'
    reader.locator('[aria-label=bing_dict]').get_by_title('美式发音').first.click()
    assert reader.evaluate('voices[1].lang')=='en-US'
    reader.get_by_label('查询场景').select_option("sentence")
    reader.locator('[aria-label=bing_dict]').wait_for(state="detached")
    assert reader.locator(".manual-services button").count()==3
    reader.locator(".manual-services button").filter(has_text='必应词典').click()
    reader.locator('[aria-label=bing_dict]').get_by_text("问候",exact=False).wait_for()
    assert not reader.locator('[aria-label=cambridge_dict]').count()
    reader.evaluate('window.testBing="<title>Just a moment...</title><div id=b_captcha>block</div>"')
    lookup("challenged")
    reader.get_by_text('词典要求网页验证',exact=False).wait_for()
    reader.locator('[aria-label=bing_dict]').get_by_text('网络检测',exact=True).click()
    assert 'open_diagnostics' in reader.evaluate('commands')
    reader.evaluate('window.testBing="<meta name=description content=必应词典：提供免费的英语词典服务>"')
    lookup("other")
    reader.get_by_text('必应未返回有效词条',exact=False).wait_for()
    reader.evaluate("window.testBing=undefined;calls=[]")
    change_settings({"live":False,"order":["bing","local","google"],"enabled":["bing","local","google"],"configs":{"local":{"after":"bing"},"google":{"scope":"manual"}}})
    lookup("failure")
    reader.locator("[aria-label=local]").get_by_text("备用",exact=True).wait_for()
    assert reader.evaluate("calls.map(c=>c.provider)")==["bing","local"]
    reader.evaluate("calls=[]")
    lookup("success")
    reader.locator('[aria-label=bing]').get_by_text("你好世界").wait_for()
    assert reader.evaluate("calls.map(c=>c.provider)")==["bing"]
    tray("服务设置")
    cfg.get_by_text("必应翻译",exact=True).first.click()
    cfg.get_by_label("查询范围").select_option("sentence")
    assert cfg.get_by_label('何时查询').locator('option').count()==2
    cfg.get_by_text("保存并启用").click()
    cfg.get_by_label("启用必应翻译").wait_for()
    cfg.get_by_text("谷歌翻译",exact=True).first.click()
    cfg.get_by_label('谷歌翻译站点').select_option('web')
    cfg.get_by_text('保存并启用').click()
    cfg.get_by_label('启用谷歌翻译').wait_for()
    cfg.get_by_text('检测服务',exact=True).click()
    cfg.evaluate("samples=[]")
    cfg.get_by_text('检测全部',exact=True).click()
    cfg.get_by_text("已完成 9 项",exact=False).wait_for()
    assert cfg.evaluate("samples.length")==9
    assert cfg.evaluate("samples.every(x=>!x.key&&!x.config.model)")
    assert cfg.evaluate("samples.find(x=>x.provider==='google').config.site")=='web'
    assert "失败 1 项" in cfg.locator('.ok[role=status]').inner_text()
    shot(cfg,"network")
    # A different site may be tested without changing the saved provider or enabling it.
    cfg.get_by_label("谷歌翻译检测站点").select_option("")
    assert cfg.evaluate("JSON.parse(localStorage.preferences).configs.google.site")=="web"
    assert not cfg.get_by_text("保存站点",exact=True).count()
    cfg.get_by_title("检测谷歌翻译",exact=True).click()
    cfg.get_by_text("保存站点",exact=True).click()
    assert not cfg.evaluate("JSON.parse(localStorage.preferences).configs.google.site")
    assert cfg.evaluate("JSON.parse(localStorage.preferences).configs.google.scope")=="manual"
    cfg.get_by_label("必应词典检测站点").select_option("global")
    cfg.get_by_title("检测必应词典",exact=True).click()
    cfg.get_by_text("保存站点",exact=True).click()
    assert cfg.evaluate("JSON.parse(localStorage.preferences).configs.bing_dict.site")=="global"
    assert not cfg.evaluate("JSON.parse(localStorage.preferences).enabled.includes('bing_dict')")
    cfg.get_by_label('连接方式').select_option('offline')
    cfg.get_by_text('应用网络设置').click()
    cfg.get_by_text('网络设置已生效').wait_for()
    cfg.evaluate("samples=[]")
    cfg.get_by_text('检测离线词典',exact=True).click()
    cfg.get_by_text('已完成 1 项',exact=False).wait_for()
    assert cfg.evaluate("samples.map(c=>c.provider)")==['local']
    reader.evaluate("calls=[]")
    lookup('How are you?')
    reader.get_by_text("离线模式仅支持英汉查词").wait_for()
    assert not reader.evaluate('calls')
    change_settings({"configs":{},"enabled":["local","bing"],"order":["local","bing"],"pronounce":"off"})
    lookup("I enjoy reading books.")
    assert not reader.evaluate("calls")
    reader.locator('.choices').get_by_text("reading",exact=True).click()
    reader.locator('.headword').wait_for()
    assert reader.evaluate("calls.map(c=>[c.provider,c.text])")==[['local','reading']]
    reader.get_by_title('返回原文 · Alt+←').click()
    assert reader.locator("textarea").input_value()=="I enjoy reading books."
    reader.locator('.choices').get_by_text("reading",exact=True).wait_for()
    lookup("reading")
    reader.locator('.headword').wait_for()
    assert reader.evaluate("calls.map(c=>c.provider)")==['local']
    shot(reader,"reader")
    change_settings({"theme":"dark"})
    reader.locator("[data-theme=dark]").wait_for()
    shot(reader,"reader-dark")
    tray("服务设置")
    shot(cfg,"settings-dark")
    change_settings({"network":"system","theme":"light"})
    cfg.locator('input[accept=".potext"]').set_input_files({"name":"sample.potext","mimeType":"application/zip","buffer":b"example"})
    cfg.get_by_text("安装插件",exact=True).wait_for()
    cfg.get_by_label("允许访问的站点").fill("https://example.com")
    cfg.get_by_label("API Key").fill("plugin-test-key")
    cfg.get_by_text("安装插件",exact=True).click()
    cfg.get_by_label("启用Sample").wait_for()
    assert cfg.evaluate("extensionConfig.scope")=="manual"
    assert 'plugin-test-key' not in cfg.evaluate("JSON.stringify(localStorage)")
    lookup('hello there')
    reader.locator(".manual-services button").filter(has_text='Sample').wait_for()
    assert not reader.evaluate('calls.some(x=>x.provider.startsWith("plugin-"))')
    reader.locator(".manual-services button").filter(has_text='Sample').click()
    reader.wait_for_function('calls.some(x=>x.provider.startsWith("plugin-"))')
    cfg.get_by_text("Sample",exact=True).click()
    cfg.once("dialog",lambda dialog:dialog.accept())
    cfg.get_by_text("移除插件",exact=True).click()
    cfg.get_by_label("启用Sample").wait_for(state='detached')
    assert not cfg.evaluate('localStorage.preferences.includes("fakehash")')

    # Selecting a word does not send a query until Ctrl+Enter or the button is used.
    change_settings({"network":"system","keepContext":True,"order":["local","bing"],"enabled":["local","bing"],"configs":{},"pronounce":"off"})
    reader.evaluate("calls=[]")
    lookup("The first sentence. I enjoy reading every day. More text.")
    reader.get_by_label("bing").get_by_text("你好世界").wait_for()
    source=reader.get_by_label("原文",exact=True)
    source.focus()
    source.evaluate("t=>{const i=t.value.indexOf('reading');t.setSelectionRange(i,i+7)}")
    reader.get_by_title("查选中的词",exact=False).wait_for()
    assert reader.evaluate("calls.length")==1
    source.press('Control+Enter')
    reader.locator(".headword").wait_for()
    assert source.input_value()=='reading'
    reader.get_by_label('local').get_by_title("加入生词本").click()
    assert reader.evaluate("JSON.parse(localStorage.vocabulary)[0].context")=="I enjoy reading every day."
    count=reader.evaluate("calls.length")
    reader.keyboard.press('Alt+ArrowLeft')
    reader.get_by_label("bing").get_by_text("你好世界").wait_for()
    assert source.input_value().startswith('The first sentence.')
    assert count==reader.evaluate("calls.length")
    assert not reader.locator(".headword").count()
    source.focus()
    source.evaluate("t=>{const i=t.value.indexOf('enjoy');t.setSelectionRange(i,i+5)}")
    reader.get_by_title("查选中的词",exact=False).click()
    assert source.input_value()=="enjoy"
    reader.get_by_title("返回原文",exact=False).click()
    assert source.input_value().startswith("The first sentence.")
    change_settings({"enabled":["local"],"network":"offline","theme":"light"})
    lookup("implement")
    reader.locator(".headword").wait_for()
    shot(reader,"dictionary")
    reader.set_viewport_size({"width":340,"height":320})
    assert reader.locator('.reader main').evaluate("x=>x.scrollWidth-x.clientWidth")<=1
    cfg.set_viewport_size({"width":740,"height":500})
    for name in ['常规设置','翻译设置','快捷键设置','服务设置','历史记录','生词本','文字提取','发音','网络检测','关于']:
        tray(name)
        assert cfg.locator('.pane main').evaluate("e=>e.scrollWidth-e.clientWidth")<=1,name
    tray("服务设置")
    cfg.get_by_text("添加内置服务").click()
    cfg.get_by_placeholder("搜索服务").fill("DeepL")
    assert cfg.locator(".tile").count()==1
    cfg.locator(".tile").click()
    address=cfg.get_by_label("DeepL API 地址")
    assert address.input_value()==""
    address.fill("https://translate.example/v2/translate")
    cfg.locator("[type=password]").fill("test-only-secret")
    assert cfg.get_by_text("测试连接").is_disabled()
    change_settings({"network":"system"})
    cfg.get_by_text("测试连接").click()
    cfg.get_by_text("测试成功",exact=False).wait_for()
    assert cfg.evaluate("samples.at(-1).config.url")=="https://translate.example/v2/translate"
    cfg.get_by_text("保存并启用").click()
    cfg.get_by_label("启用DeepL API").wait_for()
    assert "test-only-secret" not in cfg.evaluate("JSON.stringify(localStorage)")
    cfg.get_by_text("DeepL API",exact=True).first.click()
    assert address.input_value()=="https://translate.example/v2/translate"
    address.fill("https://new.example")
    before=cfg.evaluate("samples.length")
    cfg.get_by_text("测试连接").click()
    cfg.get_by_text("接口已更改，请重新输入密钥").wait_for()
    assert cfg.evaluate("samples.length")==before
    # A saved translation opens locally, including older rows with no language fields.
    entries=[dict(text=f'Read {i}',result=f'阅读 {i}',provider='bing',time=1700000000000-i,
                  source='en',target='zh-Hans') for i in range(21)]
    entries[-1]=dict(text='legacy',result='旧记录',provider='ecdict',time=1000)
    def update_library(key,items):
        cfg.evaluate("""([key,items])=>{
            localStorage.setItem(key,JSON.stringify(items))
            dispatchEvent(new StorageEvent('storage',{key}))
        }""",[key,items])
    update_library('history',entries)
    tray('历史记录')
    assert cfg.locator('.record').count()==20
    # Reopen before the previous dialog's asynchronous close event runs.
    cfg.locator('.record').first.click()
    cfg.evaluate('''async () => {
        const dialog=document.querySelector('dialog');
        const closed=new Promise(resolve=>dialog.addEventListener('close',resolve,{once:true}));
        dialog.close();
        document.querySelectorAll('.record')[1].click();
        await closed;
    }''')
    assert cfg.get_by_label('历史原文').input_value()=='Read 1'
    cfg.get_by_title('关闭详情').click()
    cfg.get_by_title('下一页').click()
    assert cfg.locator('.record').count()==1
    cfg.get_by_text('legacy',exact=True).click()
    assert cfg.get_by_label('历史译文').input_value()=='旧记录'
    cfg.keyboard.press('Escape')
    cfg.get_by_role('dialog').wait_for(state='hidden')
    cfg.get_by_placeholder('搜索原文或译文').fill('阅读 17')
    assert cfg.locator('.record').count()==1
    cfg.locator('.record').press('Enter')
    assert cfg.get_by_label('历史原文').input_value()=='Read 17'
    cfg.get_by_label('历史译文').fill('读过 17')
    cfg.get_by_role('dialog').get_by_text('保存',exact=True).click()
    cfg.get_by_title('清除搜索').click()
    cfg.get_by_text('读过 17',exact=True).click()
    cfg.get_by_title('移除记录').click()
    assert len(cfg.evaluate("JSON.parse(localStorage.history)"))==20
    # Unmount the history page before its queued close callback fires.
    cfg.locator('.record').first.click()
    cfg.evaluate('''async () => {
        const dialog=document.querySelector('dialog');
        const closed=new Promise(resolve=>dialog.addEventListener('close',resolve,{once:true}));
        dialog.close();
        document.querySelectorAll('aside button')[5].click();
        await closed;
    }''')
    cfg.locator('.pane > header').get_by_text('生词本',exact=True).wait_for()
    words=[dict(text=f'word {i}',result='释义'*((i%4+1)*8),name='必应翻译',
                provider='bing',time=1700000000000-i) for i in range(10)]
    words[0]['context']='A note in the margin.'
    update_library('vocabulary',words)
    cfg.locator('.word').first.wait_for()
    cfg.bring_to_front()
    # A fixed delay can sample the placeholder grid before ResizeObserver runs.
    # Verify both review modes, the column count and every vertical gap after layout.
    for hidden in (False, True):
        cfg.get_by_role('checkbox',name='隐藏释义').set_checked(hidden)
        for w, columns in [(740,2),(1100,3)]:
            cfg.set_viewport_size({'width':w,'height':500})
            cfg.wait_for_function("""({columns,hidden})=>{
                const cards = [...document.querySelectorAll('.shelf .word')];
                return cards.length===10 && cards.every(card=>
                    card.style.gridRowEnd && card.querySelector('details').open !== hidden
                ) && new Set(cards.map(c=>c.offsetLeft)).size===columns
            }""",arg={'columns':columns,'hidden':hidden})
            cfg.evaluate("()=>new Promise(done=>requestAnimationFrame(()=>requestAnimationFrame(()=>done(true))))")
            gaps=cfg.locator('.word').evaluate_all("""cards=>{
                const ends = new Map(), gaps=[];
                for(const card of cards) {
                    const r=card.getBoundingClientRect();
                    if (ends.has(r.left)) gaps.push(r.top-ends.get(r.left));
                    ends.set(r.left,r.bottom)
                }
                return gaps
            }""")
            assert len(gaps)==10-columns and all(6<=gap<=12 for gap in gaps),(w,hidden,gaps)
    cfg.get_by_placeholder('搜索生词、释义或原句').fill('margin')
    assert cfg.locator('.word').count()==1
    cfg.get_by_text('导出 CSV').click()
    assert 'word 0' in cfg.evaluate('savedFile.content') and 'word 1' not in cfg.evaluate('savedFile.content')

    tray('服务设置')
    cfg.set_viewport_size({'width':740,'height':500})
    providers=['local','bing','cambridge_dict','google','bing_dict','niutrans','openai','chatglm','deepseek_cloud']
    change_settings({'order':providers,'enabled':['local','bing']})
    cfg.locator('.grip').first.wait_for()
    assert not cfg.get_by_title('上移').count() and not cfg.get_by_title('下移').count()
    grip=cfg.locator('.grip').first.bounding_box()
    x,y=grip['x']+10,grip['y']+15
    def drag_to(dest):
        cfg.mouse.move(x,y)
        cfg.mouse.down()
        cfg.mouse.move(x,dest,steps=6)
    drag_to(y+100)
    cfg.keyboard.press('Escape')
    cfg.mouse.up()
    assert cfg.evaluate('JSON.parse(localStorage.preferences).order')==providers
    drag_to(y+100)
    cfg.mouse.up()
    assert cfg.evaluate('JSON.parse(localStorage.preferences).order.slice(0,3)')==['bing','cambridge_dict','local']
    assert cfg.evaluate('JSON.parse(localStorage.preferences).enabled')==['bing','local']
    cfg.locator('.grip').nth(2).press('ArrowUp')
    assert cfg.evaluate('JSON.parse(localStorage.preferences).order[1]')=='local'
    drag_to(496)
    cfg.wait_for_function("document.querySelector('main').scrollTop>120")
    cfg.mouse.up()
    assert cfg.evaluate('JSON.parse(localStorage.preferences).order.at(-1)')=='bing'
    cfg.reload()
    cfg.locator('.grip').first.wait_for()
    assert cfg.locator('.order .pick').last.inner_text()=='必应翻译'
    print("errors", errors)
    assert not errors
    print("Dual window mock OK")
    b.close()
