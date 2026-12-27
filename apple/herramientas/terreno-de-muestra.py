# Un terreno con una casa, como nube de puntos con su color (XYZRGB), para las fotos.
import math, random
random.seed(4)
def p(x, y, z, c): print(f"{500000+x:.3f} {8000000+y:.3f} {z:.3f} {c[0]} {c[1]} {c[2]}")
for _ in range(160000):
    x, y = random.uniform(0, 60), random.uniform(0, 40)
    z = 100 + 3 * math.sin(x / 9) + 2 * math.cos(y / 7)
    k = random.randint(-12, 12)
    p(x, y, z, (110 + k, 140 + k, 80 + k) if abs(y - 20) > 3 else (120 + k, 118 + k, 115 + k))
for _ in range(60000):
    a, b, h = random.uniform(0, 12), random.uniform(0, 9), random.uniform(0, 6)
    x, y = [(a, 0), (a, 9), (0, b), (12, b)][random.randrange(4)]
    p(20 + x, 26 + y, 101 + h, (205, 190, 165))
for _ in range(30000):
    a, b = random.uniform(0, 12), random.uniform(0, 9)
    p(20 + a, 26 + b, 107 + 2.4 * (1 - abs(b - 4.5) / 4.5), (170, 80, 60))
