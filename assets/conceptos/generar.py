"""Genera los SVG de los conceptos del logo de Tabula (negro primero, luego color)."""
import pathlib

AQUI = pathlib.Path(__file__).parent
ACENTO = "#2EC98A"
TILE = "#1F1F21"
CLARO = "#F2F2F0"
GRIS = "#B9B9BE"


def rr(x, y, w, h, r):
    """Rectángulo redondeado como subtrayecto (sentido horario)."""
    return (f"M{x + r} {y}H{x + w - r}A{r} {r} 0 0 1 {x + w} {y + r}V{y + h - r}"
            f"A{r} {r} 0 0 1 {x + w - r} {y + h}H{x + r}A{r} {r} 0 0 1 {x} {y + h - r}"
            f"V{y + r}A{r} {r} 0 0 1 {x + r} {y}Z")


def svg(cuerpo, titulo):
    return (f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 256 256" width="256" height="256">'
            f'<title>{titulo}</title>{cuerpo}</svg>\n')


def p(d, color="#000"):
    return f'<path fill="{color}" fill-rule="evenodd" d="{d}"/>'


# A · Hoja de Folio con tabla: la misma hoja con la esquina doblada, pero con celdas; la fila de
# encabezado en acento (como la línea naranja de Folio).
def concepto_a():
    x, y, w, h, r, d = 44, 28, 168, 200, 20, 48  # hoja, radio, tamaño del doblez
    hoja = (f"M{x + r} {y}H{x + w - d}L{x + w} {y + d}V{y + h - r}A{r} {r} 0 0 1 {x + w - r} {y + h}"
            f"H{x + r}A{r} {r} 0 0 1 {x} {y + h - r}V{y + r}A{r} {r} 0 0 1 {x + r} {y}Z")
    doblez = f"M{x + w - d} {y}L{x + w} {y + d}H{x + w - d + 10}A10 10 0 0 1 {x + w - d} {y + d - 10}Z"
    cols = [(66, 36), (110, 36), (154, 36)]
    filas = [96, 132, 168]
    celdas = [[rr(cx, fy, cw, 24, 6) for cx, cw in cols] for fy in filas]
    negro = p(hoja + "".join(sum(celdas, []))) + p(doblez)
    color = (p(hoja, CLARO) + p(doblez, GRIS) + p("".join(celdas[0]), ACENTO)
             + p("".join(celdas[1] + celdas[2]), GRIS))
    return negro, color


# B · T en la cuadrícula: 3×3 celdas; las que forman la T son llenas, el resto anillos.
def concepto_b():
    t, g, o = 56, 12, 32  # tamaño de celda, espacio, origen
    llenas, anillos = [], []
    for fila in range(3):
        for col in range(3):
            cx, cy = o + col * (t + g), o + fila * (t + g)
            if fila == 0 or col == 1:
                llenas.append(rr(cx, cy, t, t, 12))
            else:
                anillos.append(rr(cx, cy, t, t, 12) + rr(cx + 9, cy + 9, t - 18, t - 18, 5))
    negro = p("".join(llenas)) + p("".join(anillos))
    arriba = "".join(rr(o + c * (t + g), o, t, t, 12) for c in range(3))
    tallo = "".join(rr(o + (t + g), o + f * (t + g), t, t, 12) for f in (1, 2))
    color = p(arriba, ACENTO) + p(tallo, CLARO) + p("".join(anillos), GRIS)
    return negro, color


# C · Paneles fijos: marco con la fila de encabezado y la primera columna fijas; la esquina llena.
def concepto_c():
    x, y, s, r, k = 32, 32, 192, 36, 16  # marco, radio, grosor
    marco = rr(x, y, s, s, r) + rr(x + k, y + k, s - 2 * k, s - 2 * k, r - k)
    lin_h = f"M{x + k} {y + 70}H{x + s - k}V{y + 70 + k}H{x + k}Z"
    lin_v = f"M{x + 70} {y + k}H{x + 70 + k}V{y + s - k}H{x + 70}Z"
    esquina = (f"M{x + k + r - k} {y + k}H{x + 70}V{y + 70}H{x + k}V{y + r}"
               f"A{r - k} {r - k} 0 0 1 {x + r} {y + k}Z")
    negro = p(marco) + p(lin_h) + p(lin_v) + p(esquina)
    color = p(marco, CLARO) + p(lin_h, CLARO) + p(lin_v, CLARO) + p(esquina, ACENTO)
    return negro, color


# D · Mezcla: la hoja de Folio (A) con los paneles fijos (C) adentro.
def concepto_d():
    x, y, w, h, r, d = 44, 28, 168, 200, 20, 48
    hoja = (f"M{x + r} {y}H{x + w - d}L{x + w} {y + d}V{y + h - r}A{r} {r} 0 0 1 {x + w - r} {y + h}"
            f"H{x + r}A{r} {r} 0 0 1 {x} {y + h - r}V{y + r}A{r} {r} 0 0 1 {x + r} {y}Z")
    doblez = f"M{x + w - d} {y}L{x + w} {y + d}H{x + w - d + 10}A10 10 0 0 1 {x + w - d} {y + d - 10}Z"
    # La hoja partida de borde a borde en cuatro paneles (encabezado y primera columna fijos).
    vx0, vx1, hy0, hy1 = 100, 114, 92, 106  # hueco vertical y horizontal
    x1, y1 = x + w, y + h
    sup_izq = f"M{x + r} {y}H{vx0}V{hy0}H{x}V{y + r}A{r} {r} 0 0 1 {x + r} {y}Z"
    sup_der = f"M{vx1} {y}H{x1 - d}L{x1} {y + d}V{hy0}H{vx1}Z"
    inf_izq = f"M{x} {hy1}H{vx0}V{y1}H{x + r}A{r} {r} 0 0 1 {x} {y1 - r}Z"
    inf_der = f"M{vx1} {hy1}H{x1}V{y1 - r}A{r} {r} 0 0 1 {x1 - r} {y1}H{vx1}Z"
    negro = p(sup_izq + sup_der + inf_izq + inf_der) + p(doblez)
    color = p(sup_der + inf_izq + inf_der, CLARO) + p(doblez, GRIS) + p(sup_izq, ACENTO)
    return negro, color


def en_tile(cuerpo_color):
    return p(rr(0, 0, 256, 256, 56), TILE) + f'<g transform="translate(128 128) scale(0.78) translate(-128 -128)">{cuerpo_color}</g>'


for letra, f in (("a", concepto_a), ("b", concepto_b), ("c", concepto_c), ("d", concepto_d)):
    negro, color = f()
    (AQUI / f"{letra}-negro.svg").write_text(svg(negro, f"Tabula concepto {letra.upper()}"), encoding="utf-8")
    (AQUI / f"{letra}-icono.svg").write_text(svg(en_tile(color), f"Tabula icono {letra.upper()}"), encoding="utf-8")
print("listo")
