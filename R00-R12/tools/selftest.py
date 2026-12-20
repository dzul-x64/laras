"""Synthetic challenges. Independent qualification remains mandatory."""
from pathlib import Path
import runpy
from copy import deepcopy
import json
base = Path(__file__).resolve().parent
api = runpy.run_path(str(base/'preflight.py'))
sha, check = api['sha'], api['check']
idx = (base.parent/'contract/requirements.json').read_bytes()
def pack(x):
    return json.dumps(x,sort_keys=True).encode()
p = dict(schema='hova.preflight.1',scope='R00-R12',index=sha(idx),candidate='a'*64,run='synthetic',roots=['A','B'],checks=[])
for i, spec in json.loads(idx).items():
    for root in p['roots']:
        for mut,rc in [('none',0),('fixture',16)]:
            p['checks'].append(dict(key=[i,root,spec['primary'],'demo','test',mut,'1'],status='PASS' if not rc else 'REJECTED_AS_EXPECTED',rc=rc,reason='OK' if not rc else 'HASH_MISMATCH',phase='child'))
pin = sha(pack(p))
e = dict(schema=p['schema'],policy=pin,candidate=p['candidate'],run=p['run'],observations=[dict(deepcopy(c),raw_sha256='b'*64) for c in p['checks']])
def valid():
    if check(pack(p),pack(e),pin,idx)!=572: raise RuntimeError('positive failed')
valid()
count = 0
def reject(label,ev,policy=p,lock=pin):
    global count
    try:
        check(pack(policy),ev if isinstance(ev,bytes) else pack(ev),lock,idx)
    except ValueError as ex:
        print('REJECT',label,str(ex)[:92])
        count+=1
        return
    raise RuntimeError('false acceptance '+label)
for status in ['FAIL','BLOCKED','UNPROVEN','PENDING','UNKNOWN','CLOSED']:
    v = deepcopy(e)
    v['observations'][0]['status']=status
    reject(status,v)
for label in ['missing','extra','duplicate','one','summary','attempt','mutated-id','wrong-phase','wrong-reason','rc127','no-digest','stale','candidate','bool-rc','false-pass']:
    v=deepcopy(e)
    r=v['observations']
    if label=='missing': r.pop()
    if label=='extra': r.append(r[0])
    if label=='duplicate': r[-1]=r[0]
    if label=='one': del r[1:]
    if label=='summary': v['obligation_statuses']={'A1':'CLOSED'}
    if label=='attempt': r[0]['key'][-1]='2'
    if label=='mutated-id': r[1]['key'][-2]='different'
    if label=='wrong-phase': r[1]['phase']='other'
    if label=='wrong-reason': r[1]['reason']='MISSING_TOOL'
    if label=='rc127': r[1]['rc']=127
    if label=='no-digest': r[0]['raw_sha256']=''
    if label=='stale': v['run']='old'
    if label=='candidate': v['candidate']='c'*64
    if label=='bool-rc': r[0]['rc']=False
    if label=='false-pass': r[1]['status']='PASS'
    reject(label,v)
q=deepcopy(p)
q['checks'].pop()
v=deepcopy(e)
v['observations'].pop()
v['policy']=sha(pack(q))
reject('joint-substitution',v,q)
reject('missing-control-even-with-new-pin',v,q,v['policy'])
reject('duplicate-json',b'{"run":"old",'+pack(e)[1:])
reject('truncated',pack(e)[:-1])
valid()
print('SYNTHETIC ONLY | valid and restored controls matched |',count,'adverse inputs rejected | NO RELEASE DECISION')
