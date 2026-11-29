"""Draw the logo as SVG pages for shot.js to render.

Usage (from tools/logo, fonts in ../fonts): python gen.py && node shot.js
Writes B.html (transparent, the logo) and B_bg.html (over a starry sky, for a preview).
"""
import sys, pathlib
F = pathlib.Path('../fonts').resolve()
defs = open('defs.svgpart').read()
css = f"""
@font-face{{font-family:CD;src:url('file://{F}/cinzeldecorative-CinzelDecorative-Black.ttf')}}
@font-face{{font-family:CZ;src:url('file://{F}/cinzel-Cinzel[wght].ttf')}}
@font-face{{font-family:NR;src:url('file://{F}/newrocker-NewRocker-Regular.ttf')}}
"""
def stack(inner, attrs, plate=30, outline=10):
    t = lambda extra: f'<text {attrs} {extra}>{inner}</text>'
    return "\n".join([
      t(f'stroke="#000" stroke-width="{plate}" stroke-linejoin="round" fill="#000" filter="url(#shadow)"'),
      t(f'stroke="url(#stoneG)" stroke-width="{plate}" stroke-linejoin="round" fill="url(#stoneG)" filter="url(#stone)"'),
      t(f'stroke="#1d1209" stroke-width="{outline}" stroke-linejoin="round" fill="#1d1209"'),
      t('fill="url(#gold)" filter="url(#bevel)"'),
    ])
def d20(cx, cy, r, id_):
    import math
    pts=[(cx+r*math.cos(math.radians(a-90)), cy+r*math.sin(math.radians(a-90))) for a in range(0,360,60)]
    tri=[(cx, cy-r*0.55),(cx+r*0.5,cy+r*0.3),(cx-r*0.5,cy+r*0.3)]
    P=lambda ps:" ".join(f"{x:.1f},{y:.1f}" for x,y in ps)
    facets=[]
    cols=["#c77dff","#9d4edd","#7b2cbf","#5a189a","#9d4edd","#e0aaff"]
    for i in range(6):
        a,b=pts[i],pts[(i+1)%6]
        # connect outer edge to nearest triangle vertex
        facets.append(f'<polygon points="{P([a,b,tri[[0,1,1,2,2,0][i]]])}" fill="{cols[i]}"/>')
    extra=[f'<polygon points="{P([pts[1],tri[0],tri[1]])}" fill="#b06cf0"/>',f'<polygon points="{P([pts[3],tri[1],tri[2]])}" fill="#4a1080"/>',f'<polygon points="{P([pts[5],tri[2],tri[0]])}" fill="#d9a0ff"/>']
    return f'''<g id="{id_}">
<polygon points="{P(pts)}" fill="#1d1209" stroke="#1d1209" stroke-width="{r*0.5:.0f}" stroke-linejoin="round" filter="url(#shadow)"/>
<polygon points="{P(pts)}" fill="url(#gold)" stroke="url(#gold)" stroke-width="{r*0.32:.0f}" stroke-linejoin="round" filter="url(#bevel)"/>
{''.join(facets)}{''.join(extra)}
<polygon points="{P(tri)}" fill="#f3d9ff" opacity="0.95"/>
<polygon points="{P(pts)}" fill="none" stroke="#2a0d45" stroke-width="2"/>
<text x="{cx}" y="{cy+r*0.2:.1f}" font-family="CD" font-size="{r*0.55:.0f}" text-anchor="middle" fill="#3a1060">&amp;</text>
</g>'''

W,H=1600,560
B = f'''
<ellipse cx="800" cy="270" rx="640" ry="270" fill="url(#glow)"/>
<path d="M 330 395 Q 800 345 1270 395 L 1235 445 L 1290 505 Q 800 450 310 505 L 365 445 Z" fill="#000" filter="url(#shadow)"/>
<path d="M 330 395 Q 800 345 1270 395 L 1235 445 L 1290 505 Q 800 450 310 505 L 365 445 Z" fill="url(#stoneG)" stroke="url(#stoneG)" stroke-width="14" stroke-linejoin="round" filter="url(#stone)"/>
<path d="M 330 395 Q 800 345 1270 395 L 1235 445 L 1290 505 Q 800 450 310 505 L 365 445 Z" fill="none" stroke="#1d1209" stroke-width="5"/>
<path id="arcB" d="M 360 470 Q 800 418 1240 470" fill="none"/>
{stack('<textPath href="#arcB" startOffset="50%">TABLE MASTER</textPath>','font-family="CZ" font-weight="900" font-size="78" letter-spacing="10" text-anchor="middle"', plate=0, outline=8)}
{stack('D', 'x="560" y="350" font-family="NR" font-size="330" text-anchor="middle"', plate=36, outline=12)}
{stack('D', 'x="1040" y="350" font-family="NR" font-size="330" text-anchor="middle"', plate=36, outline=12)}
{d20(800, 225, 120, "die")}
'''
def svg(body, bg):
    back = '' if not bg else '<rect width="100%" height="100%" fill="url(#sky)"/><g id="stars"></g>'
    sky = '''<radialGradient id="sky" cx="0.5" cy="0.45" r="0.8"><stop offset="0" stop-color="#7a45c9"/><stop offset="0.55" stop-color="#3b1d78"/><stop offset="1" stop-color="#140a2e"/></radialGradient>'''
    return f'<svg xmlns="http://www.w3.org/2000/svg" width="{W}" height="{H}" viewBox="0 0 {W} {H}">{defs.replace("<defs>","<defs>"+sky)}{back}{body}</svg>'
import random
random.seed(3)
stars="".join(f'<circle cx="{random.uniform(0,W):.0f}" cy="{random.uniform(0,H):.0f}" r="{random.choice([0.8,1,1.3,1.8])}" fill="#fff" opacity="{random.uniform(.3,.9):.2f}"/>' for _ in range(260))
for name, body in [('B',B)]:
    for bg in (True, False):
        s = svg(body, bg).replace('<g id="stars"></g>', stars)
        pathlib.Path(f'{name}{"_bg" if bg else ""}.html').write_text(f'<!doctype html><html><head><style>{css} html,body{{margin:0;background:transparent}}</style></head><body>{s}</body></html>')
