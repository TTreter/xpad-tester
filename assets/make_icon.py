"""Gera o ícone do Xpad Tester a partir do mesmo contorno usado em src/ui/controller.rs.

Saídas (nesta pasta):
  icon.ico       - ícone multi-tamanho embutido no .exe
  icon.png       - 512x512 para o README
  icon-128.rgba  - pixels crus 128x128 usados como ícone da janela

Uso:  python assets/make_icon.py   (requer Pillow)
"""

from pathlib import Path

from PIL import Image, ImageDraw, ImageFilter

OUT = Path(__file__).resolve().parent
S = 1024  # renderiza grande e reduz para ter bordas suaves

RIGHT_SEGS = [
    [(300, 90), (350, 89), (390, 86), (420, 88)],
    [(420, 88), (455, 90), (485, 104), (500, 128)],
    [(500, 128), (522, 165), (540, 215), (546, 262)],
    [(546, 262), (553, 320), (537, 374), (501, 377)],
    [(501, 377), (472, 379), (456, 358), (445, 335)],
    [(445, 335), (430, 312), (410, 300), (385, 298)],
    [(385, 298), (355, 296), (325, 292), (300, 292)],
]


def cubic(s, t):
    u = 1 - t
    w = (u * u * u, 3 * u * u * t, 3 * u * t * t, t * t * t)
    return (sum(w[i] * s[i][0] for i in range(4)), sum(w[i] * s[i][1] for i in range(4)))


def outline():
    right = []
    for k, s in enumerate(RIGHT_SEGS):
        for i in range(0 if k == 0 else 1, 41):
            right.append(cubic(s, i / 40))
    left = [(600 - x, y) for (x, y) in reversed(right[1:-1])]
    return right + left


def tf(p):
    # canvas x 54..546 / y 86..379  ->  ícone com margem
    scale = S * 0.80 / 492
    cx, cy = 300, 232
    return (S / 2 + (p[0] - cx) * scale, S / 2 + (p[1] - cy) * scale + S * 0.03)


def vgrad(size, top, bottom):
    g = Image.new("RGBA", size)
    d = ImageDraw.Draw(g)
    for y in range(size[1]):
        t = y / (size[1] - 1)
        d.line([(0, y), (size[0], y)], fill=tuple(int(top[i] + (bottom[i] - top[i]) * t) for i in range(4)))
    return g


def circle(d, c, r, **kw):
    x, y = tf(c)
    rr = r * S * 0.80 / 492
    d.ellipse([x - rr, y - rr, x + rr, y + rr], **kw)


def main():
    img = Image.new("RGBA", (S, S), (0, 0, 0, 0))

    # Fundo: quadrado arredondado escuro.
    bg_mask = Image.new("L", (S, S), 0)
    ImageDraw.Draw(bg_mask).rounded_rectangle([0, 0, S - 1, S - 1], radius=int(S * 0.22), fill=255)
    img.paste(vgrad((S, S), (34, 37, 45, 255), (14, 15, 19, 255)), (0, 0), bg_mask)

    pts = [tf(p) for p in outline()]

    # Sombra do controle.
    shadow = Image.new("L", (S, S), 0)
    ImageDraw.Draw(shadow).polygon([(x, y + S * 0.025) for x, y in pts], fill=150)
    shadow = shadow.filter(ImageFilter.GaussianBlur(S * 0.02))
    img.paste(Image.new("RGBA", (S, S), (0, 0, 0, 255)), (0, 0), shadow)

    # Corpo em degradê verde.
    body = Image.new("L", (S, S), 0)
    ImageDraw.Draw(body).polygon(pts, fill=255)
    img.paste(vgrad((S, S), (110, 230, 150, 255), (30, 140, 80, 255)), (0, 0), body)

    d = ImageDraw.Draw(img)
    dark = (16, 18, 22, 255)
    # Analógicos.
    for c in [(205, 168), (368, 242)]:
        circle(d, c, 34, fill=dark)
        circle(d, c, 20, fill=(52, 56, 66, 255))
    # D-pad.
    x, y = tf((232, 242))
    a, b = S * 0.022, S * 0.062
    d.rounded_rectangle([x - a, y - b, x + a, y + b], radius=int(a * 0.6), fill=dark)
    d.rounded_rectangle([x - b, y - a, x + b, y + a], radius=int(a * 0.6), fill=dark)
    # Botões A B X Y.
    for c in [(395, 200), (428, 168), (362, 168), (395, 136)]:
        circle(d, c, 12, fill=dark)
    # Botão central.
    circle(d, (300, 116), 16, fill=(235, 245, 238, 255))

    img.resize((512, 512), Image.LANCZOS).save(OUT / "icon.png")
    img.save(OUT / "icon.ico", sizes=[(16, 16), (20, 20), (24, 24), (32, 32), (40, 40), (48, 48), (64, 64), (128, 128), (256, 256)])
    (OUT / "icon-128.rgba").write_bytes(img.resize((128, 128), Image.LANCZOS).tobytes())
    print("ícones gerados em", OUT)


if __name__ == "__main__":
    main()
