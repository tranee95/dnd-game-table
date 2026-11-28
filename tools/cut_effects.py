"""Cuts the pictures under the fires out of DnDavid maps.

Usage: python3 tools/cut_effects.py <folder with the maps> <output folder>
"""
import colorsys, math, sys
from PIL import Image, ImageFilter
U=sys.argv[1].rstrip('/')+'/'
out=sys.argv[2]

def feather(mask, r=1.2):
    return mask.filter(ImageFilter.GaussianBlur(r))

# 1. Hearth (Cabin With A Secret): half ellipse of stones and the firebox, wall on the right.
im=Image.open(U+'Cabin With A Secret (DnDavid).jpg').convert('RGB').crop((1210,800,1450,1140))
w,h=im.size
m=Image.new('L',(w,h),0); mp=m.load()
cx,cy,rx,ry=104,160,98,120
for y in range(h):
    for x in range(w):
        if x<=cx and ((x-cx)/rx)**2+((y-cy)/ry)**2<=1: mp[x,y]=255
im.putalpha(feather(m))
im=im.crop((0,cy-ry-2,cx+2,cy+ry+2)).rotate(90,expand=True)  # counterclockwise: wall side to the top
im.save(out+'/hearth.png')

# 2. Fire pit (Orc Camp): ash, sticks, stones; sand keyed out.
im=Image.open(U+'Orc Camp (DnDavid).jpg').convert('RGB').crop((727,927,907,1107))
w,h=im.size; px=im.load()
sand=(0,0,0); n=0
for y in range(h):
    for x in range(w):
        if min(x,y,w-1-x,h-1-y)<6:
            r,g,b=px[x,y]; sand=(sand[0]+r,sand[1]+g,sand[2]+b); n+=1
sand=tuple(c/n for c in sand)
m=Image.new('L',(w,h),0); mp=m.load()
cx,cy=90,95
for y in range(h):
    for x in range(w):
        d=math.hypot(x-cx,y-cy)
        if d>58: continue
        r,g,b=px[x,y]
        dist=math.sqrt((r-sand[0])**2+(g-sand[1])**2+(b-sand[2])**2)
        a=max(0,min(1,(dist-40)/30))
        if d<30: a=1  # the ash bed itself
        hh,l,sat=colorsys.rgb_to_hls(r/255,g/255,b/255)
        if l>0.68 and sat<0.5: a=0  # bones and skulls: not in a campfire
        mp[x,y]=int(255*a)
im.putalpha(feather(m,0.8))
im.crop((cx-60,cy-60,cx+60,cy+60)).save(out+'/fire_pit.png')

# 3. Lamp (Baku Inn table): brass frame and glowing glass; the cloth keyed out.
im=Image.open(U+'Baku Inn (DnDavid).jpg').convert('RGB').crop((872,3140,952,3220))
w,h=im.size; px=im.load()
m=Image.new('L',(w,h),0); mp=m.load()
for y in range(h):
    for x in range(w):
        d=math.hypot(x-40,y-40)
        if d>19: continue
        r,g,b=[c/255 for c in px[x,y]]
        hh,l,s=colorsys.rgb_to_hls(r,g,b)
        # Cloth: light and pale. Lamp: dark brass or saturated orange.
        cloth = l>0.62 and s<0.75 and (r-b)<0.45
        mp[x,y]=0 if cloth else 255
im.putalpha(feather(m,0.7))
im.crop((20,20,60,60)).save(out+'/lantern.png')
