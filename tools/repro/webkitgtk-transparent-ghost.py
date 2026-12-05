#!/usr/bin/python3
# pyright: reportMissingImports=false
# (python3-gi is a system package of /usr/bin/python3, not of the editor's interpreter.)
"""Minimal repro: a transparent WebKitGTK view keeps pixels of content that was hidden.

Shows five small squares one after another in a transparent 320x320 window. Correct
output: one square at a time. With the bug, squares accumulate. No Tauri involved.

Usage: /usr/bin/python3 webkitgtk-transparent-ghost.py [layers|single|canvas]
Needs python3-gi with the WebKit2 4.0 or 4.1 typelib.
"""
import sys

import gi

gi.require_version('Gtk', '3.0')
gi.require_version('Gdk', '3.0')
try:
    gi.require_version('WebKit2', '4.1')
except ValueError:
    gi.require_version('WebKit2', '4.0')
from gi.repository import Gdk, Gtk, WebKit2  # noqa: E402

SWAP = {
    # Two <img> layers swapped with the hidden attribute (what the U2AC overlay does).
    'layers': "const L=[a,b]; let act=0; setInterval(async()=>{const v=L[act],n=L[1-act];"
              " n.src=svg(i%5); await n.decode(); v.hidden=true; n.hidden=false; act=1-act; i++;},700);",
    # One <img>, only its src changes.
    'single': "b.remove(); a.hidden=false; setInterval(async()=>{const n=new Image(); n.src=svg(i%5);"
              " await n.decode(); a.src=n.src; i++;},700);",
    # A canvas cleared with clearRect before each draw.
    'canvas': "a.remove(); b.remove(); const c=document.createElement('canvas'); c.width=c.height=320;"
              " document.body.append(c); const x=c.getContext('2d'); setInterval(async()=>{"
              "const n=new Image(); n.src=svg(i%5); await n.decode(); x.clearRect(0,0,320,320);"
              " x.drawImage(n,0,0); i++;},700);",
}[sys.argv[1] if len(sys.argv) > 1 else 'layers']

HTML = """<html><head><style>
html,body{margin:0;width:100%;height:100%;background:transparent;overflow:hidden}
[hidden]{display:none!important}
img,canvas{position:absolute;inset:0;width:100%;height:100%}
</style></head><body><img id=a hidden><img id=b hidden><script>
const colors=['red','blue','orange','purple','black'];
const pos=[[60,60],[180,60],[60,180],[180,180],[120,240]];
function svg(i){return 'data:image/svg+xml;utf8,'+encodeURIComponent(
  `<svg xmlns="http://www.w3.org/2000/svg" width="320" height="320">`+
  `<rect x="${pos[i][0]}" y="${pos[i][1]}" width="60" height="60" fill="${colors[i]}"/></svg>`)}
let i=0;""" + SWAP + "</script></body></html>"

window = Gtk.Window(title='WebKitGTK transparent ghost repro')
window.set_default_size(320, 320)
window.set_visual(window.get_screen().get_rgba_visual())
window.set_app_paintable(True)
window.set_decorated(False)
view = WebKit2.WebView()
transparent = Gdk.RGBA()
transparent.parse('rgba(0,0,0,0)')
view.set_background_color(transparent)
window.add(view)
view.load_html(HTML, 'file:///')
window.connect('destroy', Gtk.main_quit)
window.show_all()
Gtk.main()
