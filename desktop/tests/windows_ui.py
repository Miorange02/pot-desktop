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
 if(cmd==='account')return {installed:true,saved:args.action==='save',logged:args.action==='login'};
 if(cmd==='translate'){
    calls.push(args);
    if(args.provider==='openai')return '你好，世界';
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
    cfg.get_by_text("验证并启用").wait_for()

    cfg.locator("[type=password]").fill("dummy-test-only")
    cfg.get_by_text("验证并启用").click()
    cfg.get_by_text("已验证模型", exact=False).wait_for()
    assert "dummy-test-only" not in cfg.evaluate("JSON.stringify(localStorage)")
    cfg.get_by_label("启用谷歌翻译").check()
    reader.get_by_text("翻译", exact=True).click()
    reader.get_by_text("展开全文").wait_for()

    reader.get_by_text("展开全文").click()
    assert reader.get_by_text("收起全文").is_visible()
    reader.locator("[aria-label=google]").get_by_title(
        "停用此服务，可在设置中恢复"
    ).click()
    cfg.wait_for_function(
        '!document.querySelector("[aria-label=启用谷歌翻译]").checked'
    )
    cfg.get_by_text("登录 ChatGPT", exact=True).click()
    cfg.get_by_text("使用 ChatGPT 登录").click()
    cfg.get_by_text("退出 ChatGPT").wait_for()
    cfg.get_by_text("退出 ChatGPT").click()
    cfg.get_by_text("常规设置", exact=True).first.click()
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
