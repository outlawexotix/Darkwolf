"""Create the Windows icon and repository banner from the supplied artwork.

Requires Pillow. The original image is retained in assets/darkwolf-artwork.png.
"""
from pathlib import Path
import math
from PIL import Image, ImageDraw, ImageFont, ImageOps

ROOT = Path(__file__).resolve().parents[1]
ASSETS = ROOT / 'assets'
source = Image.open(ASSETS / 'darkwolf-artwork.png').convert('RGB')
icon = Image.new('RGB', (512, 512), '#09151b')
fit = ImageOps.contain(source, icon.size, Image.Resampling.LANCZOS)
icon.paste(fit, ((512-fit.width)//2, (512-fit.height)//2))
icon.save(ASSETS / 'darkwolf.ico', sizes=[(n,n) for n in (16,24,32,48,64,128,256)])
icon.resize((256,256), Image.Resampling.LANCZOS).save(ASSETS / 'darkwolf-icon.png')

W,H = 1600,500
banner = Image.new('RGB',(W,H))
pix = banner.load()
for y in range(H):
    for x in range(W):
        glow = max(0,1-math.hypot((x-1190)/690,(y-250)/410))
        pix[x,y] = (int(7+5*glow),int(16+27*glow),int(23+22*glow))
draw = ImageDraw.Draw(banner,'RGBA')
for x in range(0,W,48):
    draw.line((x,0,x,H),fill=(64,144,134,38),width=1)
for y in range(0,H,48):
    draw.line((0,y,W,y),fill=(64,144,134,38),width=1)
for radius in (180,222,265,315):
    draw.arc((1190-radius,250-radius,1190+radius,250+radius),205,335,fill=(72,220,164,95),width=2)
    draw.arc((1190-radius,250-radius,1190+radius,250+radius),25,150,fill=(72,220,164,70),width=2)
art = ImageOps.contain(source,(470,490),Image.Resampling.LANCZOS).convert('RGBA')
mask = Image.new('L',art.size)
mp = mask.load()
for y in range(art.height):
    for x in range(art.width):
        edge = min(x,y,art.width-1-x,art.height-1-y)
        mp[x,y] = int(255*min(1,edge/24))
art.putalpha(mask)
banner.paste(art,(955,(H-art.height)//2),art)
draw = ImageDraw.Draw(banner,'RGBA')
fonts = Path('C:/Windows/Fonts')
def font(name,size):
    try: return ImageFont.truetype(str(fonts/name),size)
    except OSError: return ImageFont.truetype('DejaVuSans.ttf',size)
def spaced(x,y,s,f,color,space):
    for char in s:
        draw.text((x,y),char,font=f,fill=color,stroke_width=0)
        x += draw.textlength(char,font=f)+space
draw.rounded_rectangle((74,75,80,383),radius=3,fill=(65,220,159,255))
spaced(105,75,'DARKWOLF  /  WINDOWS',font('consola.ttf',20),(93,226,173,255),2)
draw.text((101,112),'Darkwolf',font=font('segoeuib.ttf',106),fill=(235,246,242,255))
draw.text((107,253),'A spatial browser workspace',font=font('segoeui.ttf',38),fill=(183,211,204,255))
draw.line((108,332,775,332),fill=(66,142,127,140),width=1)
spaced(108,352,'CHROMIUM   /   EXTENSIONS   /   RUST AGENTS',font('consola.ttf',18),(100,216,175,255),1)
draw.text((108,419),'DESKTOP PREVIEW     •     OPEN DEVELOPMENT',font=font('consola.ttf',16),fill=(128,157,152,255))
banner.save(ASSETS / 'darkwolf-banner.png',optimize=True)
print('Created Darkwolf icon and banner.')
