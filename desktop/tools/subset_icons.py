"""Material Symbols degisken fontundan yalniz kullanilan simgeleri duz bir TTF'e ayiklar (yalniz standart kutuphane).
Kullanim: python3 subset_icons.py KAYNAK.ttf KAYNAK.codepoints CIKTI.ttf SIMGE..."""
import struct, sys
src, cps, out, names = sys.argv[1], sys.argv[2], sys.argv[3], sys.argv[4:]
d = open(src, "rb").read()
n = struct.unpack(">H", d[4:6])[0]
T = {}
for i in range(n):
    tag, _, off, ln = struct.unpack(">4sIII", d[12 + 16 * i:28 + 16 * i])
    T[tag.decode()] = d[off:off + ln]
code = dict(l.split() for l in open(cps))
want = {int(code[x], 16) for x in names}
# cmap format 12 (tam Unicode) ya da 4
cm, gid = T["cmap"], {}
for i in range(struct.unpack(">H", cm[2:4])[0]):
    o = struct.unpack(">I", cm[8 + 8 * i:12 + 8 * i])[0]
    f = struct.unpack(">H", cm[o:o + 2])[0]
    if f == 12:
        for k in range(struct.unpack(">I", cm[o + 12:o + 16])[0]):
            s, e, g = struct.unpack(">III", cm[o + 16 + 12 * k:o + 28 + 12 * k])
            gid.update({c: g + c - s for c in want if s <= c <= e})
    elif f == 4:
        sc = struct.unpack(">H", cm[o + 6:o + 8])[0] // 2
        a = lambda p, t: struct.unpack(f">{sc}{t}", cm[p:p + 2 * sc])
        ends, starts, deltas, ro = a(o + 14, "H"), a(o + 16 + 2 * sc, "H"), a(o + 16 + 4 * sc, "h"), o + 16 + 6 * sc
        offs = a(ro, "H")
        for c in want:
            for k in range(sc):
                if starts[k] <= c <= ends[k]:
                    if offs[k]:
                        p = ro + 2 * k + offs[k] + 2 * (c - starts[k])
                        g = struct.unpack(">H", cm[p:p + 2])[0]
                        g = (g + deltas[k]) & 0xFFFF if g else 0
                    else:
                        g = (c + deltas[k]) & 0xFFFF
                    gid.setdefault(c, g)
                    break
assert set(gid) == want and all(gid.values()), "eksik simge"
long = struct.unpack(">h", T["head"][50:52])[0]
num = struct.unpack(">H", T["maxp"][4:6])[0]
loca = struct.unpack(f">{num + 1}{'I' if long else 'H'}", T["loca"][:(num + 1) * (4 if long else 2)])
if not long:
    loca = [x * 2 for x in loca]
nh = struct.unpack(">H", T["hhea"][34:36])[0]
def metric(g):
    if g < nh: return T["hmtx"][4 * g:4 * g + 4]
    p = 4 * nh + 2 * (g - nh)
    return T["hmtx"][4 * nh - 4:4 * nh - 2] + T["hmtx"][p:p + 2]
order = [0] + [gid[c] for c in sorted(want)]
glyf, nloca, hm = b"", [0], b""
for g in order:
    b = T["glyf"][loca[g]:loca[g + 1]]
    assert not b or struct.unpack(">h", b[:2])[0] >= 0, "bilesik simge desteklenmiyor"
    glyf += b + b"\0" * (-len(b) % 4); nloca.append(len(glyf)); hm += metric(g)
grp = b"".join(struct.pack(">III", c, c, i + 1) for i, c in enumerate(sorted(want)))
new = {
    "OS/2": T["OS/2"], "glyf": glyf, "hmtx": hm, "loca": struct.pack(f">{len(nloca)}I", *nloca),
    "cmap": struct.pack(">HHHHI", 0, 1, 3, 10, 12) + struct.pack(">HHIII", 12, 0, 16 + len(grp), 0, len(want)) + grp,
    "head": T["head"][:8] + b"\0" * 4 + T["head"][12:50] + struct.pack(">h", 1) + T["head"][52:],
    "hhea": T["hhea"][:34] + struct.pack(">H", len(order)),
    "maxp": T["maxp"][:4] + struct.pack(">H", len(order)) + T["maxp"][6:],
    "name": T["name"], "post": struct.pack(">I", 0x30000) + T["post"][4:32],
}
def csum(b):
    b += b"\0" * (-len(b) % 4)
    return sum(struct.unpack(f">{len(b) // 4}I", b)) & 0xFFFFFFFF
k = len(new); e = k.bit_length() - 1; r = 16 << e
hdr, body, off = struct.pack(">IHHHH", 0x10000, k, r, e, 16 * k - r), b"", 12 + 16 * k
for t in sorted(new):
    hdr += struct.pack(">4sIII", t.encode(), csum(new[t]), off + len(body), len(new[t]))
    body += new[t] + b"\0" * (-len(new[t]) % 4)
f = bytearray(hdr + body)
h = struct.unpack(">I", f[12 + 16 * sorted(new).index("head") + 8:][:4])[0]
f[h + 8:h + 12] = struct.pack(">I", (0xB1B0AFBA - csum(bytes(f))) & 0xFFFFFFFF)
open(out, "wb").write(f)
print(out, len(f), "bayt,", len(want), "simge")
