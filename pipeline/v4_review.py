import json
from pathlib import Path

import cv2
import numpy as np
from PIL import Image, ImageDraw, ImageFont

root = Path('out/work')
settings = json.loads(Path('pipeline/settings.json').read_text())
background = np.array(settings['background_bgr'])
rng = np.random.default_rng(42)


def finish(angle):
    path = root/f'raw_{angle}.png'
    image = cv2.imread(str(path),cv2.IMREAD_UNCHANGED)
    if image is None:
        raise FileNotFoundError(f'Missing or unreadable render: {path}')
    alpha = image[:,:,3:]/255.
    base = image[:,:,:3]*alpha+background*(1-alpha)

    lab = cv2.cvtColor(base.astype('f')/255, cv2.COLOR_BGR2Lab)
    light = lab[:,:,0]
    darkness = np.clip((48-light)/20,0,1)
    light += darkness*(np.interp(light,settings['input_L'],settings['output_L'])-light)
    frame = cv2.cvtColor(lab,cv2.COLOR_Lab2BGR)*255
    glow = cv2.GaussianBlur(np.maximum(frame-185,0),(0,0),len(frame)*.009)
    grain = rng.normal(0,1.45,light.shape)
    result = np.clip(frame+.045*glow+grain[:,:,None],0,255).astype('uint8')
    if not cv2.imwrite(str(root/f'portrait_{angle}.png'),result):
        raise OSError('Failed to save the portrait')
    return image[:,:,3]


def sheet(name, items, columns, size):
    font_size = max(17,size//28)
    try:
        font = ImageFont.truetype('DejaVuSans.ttf',font_size)
    except OSError:
        font = ImageFont.load_default(size=font_size)
    step = size+font_size+33
    board = Image.new('RGB',((size+12)*columns+12,step*((len(items)+columns-1)//columns)+12),'#17181c')
    draw = ImageDraw.Draw(board)
    for i,(label,path) in enumerate(items):
        left, top = 12+i%columns*(size+12), 12+i//columns*step
        with Image.open(path) as im:
            board.paste(im.convert('RGB').resize((size,size),Image.Resampling.LANCZOS),(left,top))
        draw.text((left+3,top+size+9),label,fill='#f5f0e9',font=font)
    board.save(root/name,quality=95)


def outline(alpha):

    mask = cv2.resize(alpha,(400,400),interpolation=cv2.INTER_AREA)[20:300] > 127
    assert mask.any(axis=1).all()
    return np.stack([mask.argmax(1),399-mask[:,::-1].argmax(1)])


if (root/'bevy/neutral_00.png').exists():
    sheet('expressions.jpg',[(f'{ex.title()}   {a}°', root/f'bevy/{ex}_{a:02d}.png')
          for ex in ('neutral','blink','smile','jaw') for a in (0,38,80,180)],4,370)
if (root/'turn/swing_5.png').exists():
    sheet('turn.jpg',[(f'{s} s',root/f'turn/swing_{i}.png')
          for i,s in enumerate([0,.12,.25,.4,.7,3])],3,420)

baseline = np.load('pipeline/inputs/outlines.npz')
metrics = {}
for angle in ('00','35'):
    a = finish(angle)
    b = baseline[angle]
    metrics[angle] = float(np.abs(outline(a)-b).mean())
(root/'outline.json').write_text(json.dumps(metrics,indent=2))
sheet('pair.jpg',[('V4   /   Front',root/'portrait_00.png'),
                  ('V4   /   Three-quarter',root/'portrait_35.png')],2,810)
print('Mean V2 outline difference at 400 px', metrics)
