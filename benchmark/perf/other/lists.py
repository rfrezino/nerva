xs = [n for n in map(lambda n: n * n, range(200000)) if n & 1 == 0]
print(sum(xs))
