"""Offline structure check only. Never authorises qualification."""
import hashlib
import json
import re
import sys
from pathlib import Path

def require(ok, reason):
    if not ok:
        raise ValueError(reason)

def unique(pairs):
    obj = {}
    for k, v in pairs:
        require(k not in obj, 'duplicate field ' + k)
        obj[k] = v
    return obj

def invalid_number(value):
    raise ValueError('nonfinite number ' + value)

def parse(raw):
    return json.loads(raw.decode('utf8'), object_pairs_hook=unique, parse_constant=invalid_number)

def fields(obj, names):
    require(type(obj) is dict and set(obj) == set(names.split()), 'unexpected or missing fields')

def token(v):
    return type(v) is str and bool(re.fullmatch(r'[A-Za-z0-9][A-Za-z0-9_.:-]*', v))

def digest(v):
    return type(v) is str and bool(re.fullmatch('[a-f0-9]{64}', v))

def sha(raw):
    return hashlib.sha256(raw).hexdigest()

def required_ids():
    ids = {f'{i}.{j}' for i,n in enumerate([18,12,18,8,8,8,8,8,7,8,8],1) for j in range(1,n+1)}
    ids.update(f'R{i:02}' for i in range(13))
    ids.update(f'AUD-{i:02}' for i in range(1,9))
    ids.update(f'A{i}' for i in range(1,8))
    return ids | {'A4.1','A4.2','A7.1','A7.2'}

def check(policy_bytes, evidence_bytes, pin, index_bytes):
    require(digest(pin) and sha(policy_bytes) == pin, 'external policy digest mismatch')
    p, e, index = map(parse, (policy_bytes, evidence_bytes, index_bytes))
    fields(p, 'schema scope index candidate run roots checks')
    fields(e, 'schema policy candidate run observations')
    require(p['schema'] == e['schema'] == 'hova.preflight.1' and p['scope'] == 'R00-R12', 'schema or scope')
    require(p['index'] == sha(index_bytes) and type(index) is dict and set(index) == required_ids(), 'index')
    require(e['policy'] == pin and digest(p['candidate']) and p['candidate'] == e['candidate'], 'candidate or policy')
    require(token(p['run']) and p['run'] == e['run'], 'stale run')
    roots = p['roots']
    require(type(roots) is list and len(roots) == 2 and all(map(token, roots)) and len(set(roots)) == 2, 'roots')
    checks = p['checks']
    require(type(checks) is list and checks, 'empty policy')
    expected, covered = {}, set()
    for spec in checks:
        fields(spec,'key status rc reason phase')
        key = spec['key']
        require(type(key) is list and len(key) == 7 and all(map(token,key)), 'key')
        ob, root, phase, case, config, mutation, attempt = key
        require(ob in index and root in roots and phase in {f'R{i:02}' for i in range(13)}, 'outside scope')
        require(attempt == '1' and tuple(key) not in expected, 'duplicate or retry')
        require(token(spec['reason']) and token(spec['phase']), 'cause')
        require(type(spec['rc']) is int and 0 <= spec['rc'] <= 255, 'rc')
        require((spec['status'] == 'PASS' and spec['rc'] == 0 and spec['reason']=='OK' and mutation=='none') or
                (spec['status'] == 'REJECTED_AS_EXPECTED' and 0 < spec['rc'] < 126 and spec['reason']!='OK' and mutation!='none'), 'unsafe expectation')
        expected[tuple(key)] = spec
        covered.add((ob,root,spec['status']))
    for ob in index:
        for root in roots:
            for outcome in ['PASS','REJECTED_AS_EXPECTED']:
                require((ob,root,outcome) in covered, 'missing control '+ob)
    records = e['observations']
    require(type(records) is list and len(records) == len(checks), 'denominator')
    seen = set()
    for rec in records:
        fields(rec,'key status rc reason phase raw_sha256')
        require(type(rec['key']) is list and all(map(token,rec['key'])), 'observation key')
        key = tuple(rec['key'])
        require(key in expected and key not in seen, 'missing, extra or duplicate ID')
        seen.add(key)
        require(digest(rec['raw_sha256']), 'missing raw digest')
        require(type(rec['rc']) is int and all(rec[k] == v for k,v in expected[key].items()), 'outcome mismatch '+str(key))
    require(seen == set(expected), 'coverage mismatch')
    return len(seen)

if __name__ == '__main__':
    try:
        require(len(sys.argv)==4, 'usage: preflight.py POLICY EVIDENCE EXTERNAL_POLICY_SHA256')
        idx = Path(__file__).resolve().parents[1] / 'contract/requirements.json'
        size = check(Path(sys.argv[1]).read_bytes(),Path(sys.argv[2]).read_bytes(),sys.argv[3],idx.read_bytes())
    except Exception as ex:
        print('HOLD |', ex, file=sys.stderr)
        sys.exit(1)
    print('STRUCTURE_MATCH | observations', size, '| RELEASE_NOT_EVALUATED')
