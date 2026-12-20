from pathlib import Path
import hashlib, json, sys, tempfile, shutil, subprocess, runpy, collections
src = Path(sys.argv[1]).resolve()
def read(p):return json.loads(p.read_text())
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
def run(*args):
 return subprocess.run([sys.executable,*args],capture_output=True,text=True,cwd=d)
ev=src/'evidence/r00_r12'
rows=[json.loads(x) for x in (ev/'observations.jsonl').read_text().splitlines()]
print('original raw hashes',collections.Counter('none' if not x['raw_log'] else 'ok' if (src/x['raw_log']).is_file() and sha(src/x['raw_log'])==x['raw_sha256'] else 'bad' for x in rows))
print('original distinct timestamps',len(set(x['timestamp_utc'] for x in rows)))
o=read(ev/'obligations.json')
print('original obligations',collections.Counter(x['status'] for x in o['obligations']))
with tempfile.TemporaryDirectory() as t:
 d=Path(t)
 for p in ['tools','R00-R12/contract','tests/a4','tests/m14_m21','tests/m21']:
  shutil.copytree(src/p,d/p)
 shutil.copy(src/'R00-R12/SELFTEST.txt',d/'R00-R12/SELFTEST.txt')
 out=d/'evidence/r00_r12';(out/'replay').mkdir(parents=True)
 shutil.copy(ev/'inputs.json',out)
 shutil.copy(ev/'obligations.json',out)
 for label in ['absent','explicit failure']:
  if label!='absent':(out/'replay/r08_replay_all.log').write_text('AGGREGATE REPLAY FAILED (1 script(s) failed)\n')
  r=run('tools/generate_r00_r12_deliverables.py')
  g=[json.loads(x) for x in (out/'observations.jsonl').read_text().splitlines()]
  print('generator',label,'rc',r.returncode,'PASS',sum(x['status']=='PASS' for x in g),'MISSING',sum(x['raw_sha256']=='MISSING' for x in g),'aggregate',g[-1]['summary'],read(out/'decision.json')['verdict'])
 for label in ['valid','empty expectations','deleted ID']:
  if label=='empty expectations':
   for x in o['obligations']:x.update(expected_positive='',expected_negative='')
  if label=='deleted ID':o['obligations'].pop()
  (d/'matrix.json').write_text(json.dumps(o))
  r=run('tools/check_r00_obligations.py','matrix.json','R00-R12/contract/requirements.json')
  print('matrix',label,r.returncode,r.stdout[:95])
 factory=runpy.run_path(str(d/'tools/test_r01_judges.py'))['make_valid_a7_payload']
 print('initial payload fields',list(factory()))
 for label in ['standard','failed','mutation replaced','rc127 rejection','both identities changed','bad digest','recovered']:
  a=factory();x=a['observations'][0]
  if label=='failed': x['status']='FAIL'
  if label=='mutation replaced':
   a.pop('required_cases',None);a.pop('expected_keys',None);x['mutation']='unrelated'
  if label=='rc127 rejection':x.update(status='REJECTED_AS_EXPECTED',rc=127,reason='MISSING_CARGO')
  if label=='both identities changed':
   x['case']='substitute'
   a['required_counts']={k.replace('A1|A|test|test|','A1|A|test|substitute|'):v for k,v in a['required_counts'].items()}
   for k in ['required_cases','expected_keys']:
    for z in a.get(k,[]):
     if z[:2]==['A1','A']:z[3]='substitute'
  if label=='bad digest':a.update(root_a_candidate_sha256='x',root_b_candidate_sha256='x')
  (d/'data.json').write_text(json.dumps(a))
  r=run('tools/adjudicate_a1_a7.py','data.json');ans=json.loads(r.stdout)
  print('adjudicator',label,r.returncode,ans['verdict'],ans.get('policy_mode'),ans.get('release_authorised'),ans['errors'][:1])
 r=run('tools/test_r01_judges.py')
 print('repo controls',r.returncode,r.stdout.splitlines()[-1],r.stderr[:90])
