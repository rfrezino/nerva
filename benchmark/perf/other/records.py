from typing import NamedTuple

class Point(NamedTuple):
    x: int
    y: int

p = Point(0, 0)
for n in range(200000):
    p = p._replace(x=p.x + n, y=p.y - n)
print(p.x, p.y)
