import json,hashlib,sys,subprocess,shutil,tempfile,collections,runpy
from pathlib import Path
repo=Path(sys.argv[1]).resolve()
E=repo/'evidence/r00_r12_v2';S=E/'run_final'
def rd(f):return json.loads(f.read_text())
def wr(f,d):f.write_text(json.dumps(d))
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
def cli(name,*a):return subprocess.run([sys.executable,'-I','-B',repo/'tools'/name,*a],cwd=repo,text=True,capture_output=True)
print('log digests',sum(sha(S/rd(p)['raw_log'])==rd(p)['raw_sha256'] for p in (S/'events').glob('*.json')))
print('derived',collections.Counter(x['derived_status'] for x in rd(E/'obligations_derived.json')['obligations']))
print('unlisted',set('replay_m%02d'%i for i in range(22))-set(rd(S/'run_manifest.json')['expected_unit_ids']))
with tempfile.TemporaryDirectory() as tmp:
 d=Path(tmp)
 for test in ['baseline','no_log','false_log_new_hash','expect127','omit_unit_joint','other_candidate','other_command','restored']:
  u=d/test;shutil.copytree(S,u)
  m=u/'run_manifest.json';m0=rd(m);f=u/'events/r06_vcgen.json';o=rd(f);l=u/o['raw_log']
  if test=='no_log':l.unlink()
  if test=='false_log_new_hash':
   l.write_text('R06_VCGEN: failed=7 total=7\n');o.update(raw_sha256=sha(l),raw_bytes=l.stat().st_size)
  if test=='expect127':
   o.update(returncode=127,expected_rc=127,status='REJECTED_AS_EXPECTED',reason='MISSING_TOOL')
  if test=='other_candidate':o['candidate_sha256']='a'*64
  if test=='other_command':o['argv']=['true']
  wr(f,o)
  if test=='omit_unit_joint':
   f.unlink();l.unlink();m0['expected_unit_ids'].remove('r06_vcgen');m0['event_files'].remove('events/r06_vcgen.json')
   for k in ['total','pass']:m0['counts'][k]-=1
   wr(m,m0)
  out=d/('out'+test)
  r=cli('generate_r00_r12_deliverables.py','--run-dir',u,'--out-dir',out)
  decision=rd(out/'decision.json')
  print(test,r.returncode,decision['integrity_valid'],decision['counts']['pass'],decision['counts']['rejected_as_expected'],decision['verdict'],str(decision['integrity_errors'])[:85])
 for test in ['baseline','empty','unrelated','fake_symbol']:
  o=rd(E/'obligations_initial.json')
  for x in o['obligations']:
   if test=='empty':x.update(expected_positive='',expected_negative='')
   if test=='unrelated':x.update(expected_positive='The fixture writes 127 bytes to an unrelated scratch directory.',expected_negative='The fixture exits with code 79 if the output path is malformed.')
   if test=='fake_symbol':x.update(consumer_symbol='definitely_not_a_real_hova_consumer')
  wr(d/'a',o)
  r=cli('check_r00_obligations.py',d/'a',repo/'R00-R12/contract/requirements.json','--faults',repo/'R00-R12_repair/contract/faults.json')
  print('matrix',test,r.returncode,(r.stdout+r.stderr).strip()[:105])
 factory=runpy.run_path(str(repo/'tools/test_f03_adjudicator.py'))['make_valid_payload']
 for test in ['no_policy','synthetic_STANDARD','bad_rc','joint_case','bad_elf','no_outcomes']:
  x,p=factory()
  if test=='bad_rc':x['observations'][-1]['rc']=127
  if test=='joint_case':
   x['observations'][0]['case']='substitute'
   p['expected_keys'][0][3]='substitute'
   for k in [x['required_counts'],p['expected_outcomes']]:
    for name in list(k):
     if name.startswith('A1|ROOT_A|'):k[name.replace('case_A1','substitute')]=k.pop(name)
  if test=='bad_elf':x['root_a_elf_digests']=x['root_b_elf_digests']={'bad':'x'}
  if test=='no_outcomes':p.pop('expected_outcomes')
  wr(d/'data',x);wr(d/'policy',p)
  args=[] if test=='no_policy' else ['--policy',d/'policy','--policy-sha256',sha(d/'policy')]
  r=cli('adjudicate_a1_a7.py',d/'data',*args);res=json.loads(r.stdout)
  print('judge',test,r.returncode,res['verdict'],res['release_authorised'],str(res['errors'])[:85])
