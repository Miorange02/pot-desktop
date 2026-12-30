"""Run from desktop/ after npm run build. Requires Playwright and Chromium.
Uses simulated Tauri IPC. No remote service or account is contacted."""

from playwright.sync_api import sync_playwright
import http.server, threading, os, shutil

os.chdir("dist")


class Handler(http.server.SimpleHTTPRequestHandler):
    def log_message(self, *args):
        pass


server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler)
threading.Thread(target=server.serve_forever, daemon=True).start()
with sync_playwright() as p:
    b = p.chromium.launch(executable_path=shutil.which("chromium"), headless=True)
    ctx = b.new_context()
    ctx.add_init_script("""window.calls=[];window.commands=[];
 window.__TAURI_INTERNALS__={metadata:{currentWindow:{label:location.search.slice(1)}},transformCallback:()=>1,
 invoke:async(cmd,args)=>{
 commands.push(cmd); if(cmd==='capture')window.region=args.rect;
 if(cmd==='take_selection')return {text:'Hello World',translate:!location.hash};
 if(cmd==='hotkeys')return ['Alt+Q','Alt+W','Alt+E','Alt+R'];
 if(cmd==='account')return null;
 if(cmd==='export_data'){window.savedFile=args;return "PotExports/test."+args.kind;}
 if(cmd==='restore_hotkeys')return null;
 if(cmd==='test_service'){
   if(args.provider==='bing_dict')return '<div class="qdef"><li>n. 问候</li></div>';
   if(args.provider==='cambridge_dict')return '<div class="def-block"><span class="def">greeting</span><div class="def-body"><span class="trans">你好</span></div></div>';
   return '你好';
 }
 if(cmd==='translate'){
    calls.push(args);
    if(args.provider==='openai'){
        if(args.config.stream && args.text==='Hello World' && !window.firstStream){
            window.firstStream=true;
            args.progress.onmessage('你好，');
            await new Promise(resolve=>window.finishStream=resolve);
        }
        return '你好，世界';
    }
    if(args.provider==='google')throw Array(8).fill('error').join('\\n');
    return '你好世界';
 }
 return 1;
 }};""")
    errors = []

    def openpage(label, width, height):
        page = ctx.new_page()
        page.set_viewport_size({"width": width, "height": height})
        page.set_default_timeout(4000)
        page.on("pageerror", lambda e: errors.append(str(e)))
        page.goto("http://127.0.0.1:%s/?%s" % (server.server_port, label))
        return page

    reader = openpage("reader", 374, 500)
    reader.get_by_text("你好世界").wait_for()
    reader.get_by_title("偏好设置").click()
    assert "open_settings" in reader.evaluate("commands")
    cfg = openpage("settings", 900, 650)
    cfg.get_by_text("添加内置服务").click()
    assert cfg.locator(".tile").count() == 29
    cfg.get_by_text("免密钥", exact=True).first.click()
    assert cfg.locator(".tile").count() == 9
    cfg.get_by_text("词典", exact=True).click()
    assert cfg.locator(".tile").count() == 3
    for name, expected in [("剑桥词典", "greeting 你好"), ("必应词典", "n. 问候")]:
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
    reader.locator("[aria-label=google]").wait_for()
    reader.get_by_text("翻译", exact=True).click()
    reader.get_by_text("你好，", exact=True).wait_for()
    assert not reader.locator("[aria-label=openai]").get_by_title("加入生词本").count()
    reader.evaluate("finishStream()")
    reader.get_by_text("你好，世界", exact=True).wait_for()
    reader.get_by_text("展开全文").wait_for()

    reader.get_by_text("展开全文").click()
    assert reader.get_by_text("收起全文").is_visible()
    reader.locator("[aria-label=google]").get_by_title(
        "停用此服务，可在设置中恢复"
    ).click()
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
    assert "dummy-test-only" not in payload and "Hello World" not in payload
    cfg.locator("input[type=file]").set_input_files(
        {"name": "pot.json", "mimeType": "application/json", "buffer": payload.encode()}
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
    reader.locator("select").nth(1).select_option("fr")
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
    capture.get_by_text("框选区域提取文字", exact=False).wait_for()
    capture.mouse.move(460, 380)
    capture.mouse.down()
    capture.mouse.move(120, 200)
    capture.mouse.up()
    capture.wait_for_function("window.region")
    assert capture.evaluate("region") == [120, 200, 340, 180]
    print("errors", errors)
    assert not errors
    print("Dual window mock OK")
    b.close()
