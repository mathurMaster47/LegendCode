import os, sys
root = sys.argv[1] if len(sys.argv) > 1 else '.'
hits = 0
for dp, dns, fns in os.walk(root):
    dns[:] = [d for d in dns if d not in ('.git', 'target', 'node_modules', '__pycache__')]
    for fn in fns:
        p = os.path.join(dp, fn)
        try:
            for i, line in enumerate(open(p, encoding='utf-8', errors='ignore'), 1):
                if 'TODO' in line or 'FIXME' in line:
                    print(f'{p}:{i}: {line.strip()[:120]}'); hits += 1
        except Exception:
            pass
print(f'{hits} TODO/FIXME line(s)')
