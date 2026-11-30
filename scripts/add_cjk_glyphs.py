"""Append the CJK glyphs the app uses but ui/fonts/NotoSansSC-UI.ttf lacks (see ui/fonts/README.md).

Usage: python scripts/add_cjk_glyphs.py <NotoSansSC[wght].ttf from google/fonts ofl/notosanssc>
Needs fonttools. Checks that outlines, deltas and all old characters are unchanged before saving.
"""
import os, sys, glob, copy
from fontTools.ttLib import TTFont
from fontTools import subset
from fontTools.varLib import instancer
sys.stdout.reconfigure(encoding='utf-8')
R = os.path.dirname(os.path.dirname(os.path.abspath(__file__))) + '/'
SRC = sys.argv[1]
dst = TTFont(R + 'ui/fonts/NotoSansSC-UI.ttf')
dst.ensureDecompiled()  # before the glyph order grows
cmap = dict(dst.getBestCmap())
old_ids = {c: dst.getGlyphID(n) for c, n in cmap.items()}
need = set()
files = [f for d in ('src', 'ui') for f in glob.glob(R + d + '/**/*', recursive=True) if f.endswith(('.rs', '.slint'))]
files += [R + 'assets/explain/tweaks.json', R + 'assets/wintune/i18n.json']
for f in files:
    for ch in open(f, encoding='utf8', errors='ignore').read():
        o = ord(ch)
        if 0x2E80 <= o <= 0x9FFF or 0xFF00 <= o <= 0xFFEF or 0xF900 <= o <= 0xFAFF:
            if o not in cmap: need.add(o)
print('missing', len(need), ''.join(chr(c) for c in sorted(need)))
if not need: sys.exit()
src = TTFont(SRC)
o = subset.Options(); o.layout_features = []; o.name_IDs = ['*']; o.notdef_outline = True; o.hinting = False
sub = subset.Subsetter(o); sub.populate(unicodes=need); sub.subset(src)
axes = {a.axisTag: (a.minValue, a.defaultValue, a.maxValue) for a in dst['fvar'].axes}
src = instancer.instantiateVariableFont(src, {'wght': (axes['wght'][0], axes['wght'][2])})
assert {a.axisTag: (a.minValue, a.defaultValue, a.maxValue) for a in src['fvar'].axes} == axes, (axes, [(a.axisTag, a.minValue, a.defaultValue, a.maxValue) for a in src['fvar'].axes])
assert src['head'].unitsPerEm == dst['head'].unitsPerEm
# gvar deltas are in normalized coordinates; the weight mapping of both fonts must agree.
da = dst['avar'].segments.get('wght') if 'avar' in dst else None
sa = src['avar'].segments.get('wght') if 'avar' in src else None
assert da == sa, (da, sa)
order = list(dst.getGlyphOrder())
scm = src.getBestCmap()
names = {}
for c in sorted(need):
    g = scm.get(c)
    assert g, hex(c)
    if src['glyf'][g].isComposite():
        raise SystemExit('composite glyph ' + g)
    n = 'm_%04X' % c
    assert n not in order
    names[c] = (g, n)
for c, (g, n) in names.items():
    order.append(n)
    dst['glyf'].glyphs[n] = copy.deepcopy(src['glyf'][g])
    dst['hmtx'].metrics[n] = src['hmtx'].metrics[g]
    if 'vmtx' in dst: dst['vmtx'].metrics[n] = src['vmtx'].metrics[g]
    if g in src['gvar'].variations: dst['gvar'].variations[n] = copy.deepcopy(src['gvar'].variations[g])
dst.setGlyphOrder(order)
dst['glyf'].glyphOrder = order
for t in dst['cmap'].tables:
    if t.isUnicode():
        for c, (g, n) in names.items():
            if c <= 0xFFFF or t.format == 12: t.cmap[c] = n
out = R + 'ui/fonts/NotoSansSC-UI.ttf'
OUT_TMP = out + '.tmp'
dst.save(OUT_TMP)
dst.close()
chk = TTFont(OUT_TMP)
cm = chk.getBestCmap()
# Glyph names are renumbered on saving, so compare glyph ids.
assert all(c in cm for c in need) and all(chk.getGlyphID(cm[c]) == i for c, i in old_ids.items())
for c, (g, n) in names.items():
    n = cm[c]
    a, b = chk['glyf'][n], src['glyf'][g]
    ca, cb = list(a.getCoordinates(chk['glyf'])[0]), list(b.getCoordinates(src['glyf'])[0])
    # The instancer keeps fractions; the file stores whole units.
    assert len(ca) == len(cb) and all(abs(p - q) <= 0.5 for u, v in zip(ca, cb) for p, q in zip(u, v)), n
    assert len(chk['gvar'].variations.get(n, [])) == len(src['gvar'].variations.get(g, [])), n
chk.close()
os.replace(OUT_TMP, out)
print('added', len(need), 'size', os.path.getsize(out))
