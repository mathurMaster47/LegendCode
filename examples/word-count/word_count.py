import sys
p = sys.argv[1] if len(sys.argv) > 1 else ''
try:
    t = open(p, encoding='utf-8', errors='replace').read()
except Exception as e:
    print('word-count:', e); raise SystemExit
print(f'{p}')
print(f'lines: {t.count(chr(10)) + (1 if t else 0)}  words: {len(t.split())}  chars: {len(t)}')
