import asyncio, base64, pathlib
from playwright.async_api import async_playwright
S="/home/claude/scratch/"
mark=open("/home/claude/ferroflow/brand/ferroflow-mark.svg").read()
mark_light=open("/home/claude/ferroflow/brand/ferroflow-mark-light.svg").read()
def img(p): return "data:image/png;base64,"+base64.b64encode(open(S+p,"rb").read()).decode()
CARDS=[
 dict(file="01-hero", theme="light", shot="p_canvas_light.png", kicker="Open source · AGPL-3.0",
      title="AI workflow automation in a single Rust binary.",
      bullets=["Visual editor like n8n","AI agents with tools & memory","Self-hosted, one file, no stack"]),
 dict(file="02-editor", theme="dark", shot="p_ndv_dark.png", kicker="Feels like n8n",
      title="Drag a field. Get an expression.",
      bullets=["Input · Parameters · Output","{{ $json.field }} works as you expect","Schema, table and JSON views"]),
 dict(file="03-marketplace", theme="light", shot="p_market_light.png", kicker="Ready-made automations",
      title="Install a workflow in one click.",
      bullets=["Lead scoring, support agents, digests","WhatsApp, Slack, Sheets, Notion, GitHub…","Bring your own catalog"]),
 dict(file="04-private", theme="dark", shot="p_canvas_dark.png", kicker="Your server · your models",
      title="Automations that never leave your network.",
      bullets=["Local AI with Ollama","Credentials encrypted with AES-256","Sign-in, roles and sessions"]),
]
def html(c):
    dark=c["theme"]=="dark"
    bg="#1f1e1d" if dark else "#faf9f5"; fg="#faf9f5" if dark else "#141413"; mut="#b8b6ad" if dark else "#5e5d59"
    dot="rgba(250,249,245,.08)" if dark else "rgba(31,30,29,.09)"
    m=mark_light if dark else mark
    bul="".join(f'<li><span class="d"></span>{b}</li>' for b in c["bullets"])
    return f"""<html><head><style>
    *{{box-sizing:border-box}} body{{margin:0}}
    .c{{width:1200px;height:675px;background:{bg};color:{fg};position:relative;overflow:hidden;font-family:ui-sans-serif,system-ui,-apple-system,'Segoe UI',Roboto,sans-serif;
       background-image:radial-gradient(circle,{dot} 1.2px,transparent 1.3px);background-size:22px 22px}}
    .l{{position:absolute;left:64px;top:60px;width:430px;bottom:56px;display:flex;flex-direction:column}}
    .brand{{display:flex;align-items:center;gap:12px;font-family:Georgia,'Times New Roman',serif;font-size:26px}}
    .brand svg{{width:40px;height:40px}}
    .k{{margin-top:44px;font-size:15px;font-weight:600;letter-spacing:.02em;color:#d97757;text-transform:uppercase}}
    h1{{font-family:Georgia,'Times New Roman',serif;font-weight:400;font-size:46px;line-height:1.1;letter-spacing:-.01em;margin:14px 0 26px}}
    ul{{list-style:none;padding:0;margin:0;display:grid;gap:12px;font-size:19px;color:{mut}}}
    li{{display:flex;align-items:center;gap:12px}} .d{{width:8px;height:8px;border-radius:2px;background:#d97757;flex:none}}
    .u{{margin-top:auto;font-size:17px;color:{mut};font-family:ui-monospace,Menlo,monospace}}
    .f{{position:absolute;left:540px;top:70px;width:900px;border-radius:14px;overflow:hidden;
       box-shadow:0 30px 80px -20px rgba(0,0,0,{.7 if dark else .28}),0 0 0 1px {'rgba(250,249,245,.12)' if dark else 'rgba(31,30,29,.12)'}}}
    .bar{{height:34px;background:{'#30302e' if dark else '#f0efe8'};display:flex;align-items:center;gap:7px;padding:0 14px}}
    .bar i{{width:11px;height:11px;border-radius:99px;background:{'#4a4945' if dark else '#d6d4cb'};display:block}}
    .f img{{display:block;width:100%}}
    </style></head><body><div class="c">
    <div class="l"><div class="brand">{m}<span>Ferroflow</span></div>
      <div class="k">{c['kicker']}</div><h1>{c['title']}</h1><ul>{bul}</ul>
      <div class="u">github.com/Mahmutcano/ferroflow</div></div>
    <div class="f"><div class="bar"><i></i><i></i><i></i></div><img src="{img(c['shot'])}"></div>
    </div></body></html>"""
async def main():
    async with async_playwright() as p:
        b=await p.chromium.launch()
        pg=await b.new_page(viewport={"width":1200,"height":675},device_scale_factor=2)
        for c in CARDS:
            await pg.set_content(html(c)); await pg.wait_for_timeout(300)
            await pg.screenshot(path=f"/home/claude/promo/ferroflow-{c['file']}.png")
        await b.close()
asyncio.run(main())
