# side-by-side sheets of two runs of `treeworld views`: python tools/cmp.py <tagA> <tagB> [view numbers...]
import sys
from PIL import Image
import glob, os
a, b = sys.argv[1], sys.argv[2]
want = sys.argv[3:]
for fa in sorted(glob.glob(f'out/views/{a}/[0-9]*.png')):
    name = os.path.basename(fa)
    if want and name[:2] not in want: continue
    fb = f'out/views/{b}/{name}'
    if not os.path.exists(fb): continue
    A = Image.open(fa).convert('RGB'); B = Image.open(fb).convert('RGB')
    w, h = A.size
    im = Image.new('RGB', (w * 2, h)); im.paste(A, (0, 0)); im.paste(B, (w, 0))
    im = im.resize((w, h // 2), Image.LANCZOS)
    os.makedirs(f'out/views/{b}/cmp', exist_ok=True)
    im.save(f'out/views/{b}/cmp/{name[:-4]}.jpg', quality=88)
