"""LARAS FROZEN 1. Observer only, never issues DONE."""
import csv, ctypes as C, hashlib, json, os, re, shutil, signal, struct, subprocess as sp
import sys, time, traceback
from pathlib import Path

F = Path(__file__).resolve().parent / 'frozen'
E = Path('/evidence')
T = Path('/tmp/laras')
BIN = T / 'target/release/laras'
ENV = dict(PATH='/rust/bin:/usr/bin:/bin', HOME=str(T), CARGO_HOME=str(T/'cargo'),
           CARGO_TARGET_DIR=str(T/'target'), LC_ALL='C', TMPDIR=str(T))
MATRIX = 'ade6f5221c94c9a1ef1aed1d3cba15340035ca02af258603ce31b6dfc8e5711f'
class Fail(Exception): pass
class Block(Exception): pass

def require(ok, reason, exc=Fail):
    if not ok:
        raise exc(reason)

def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()

def save(path, obj):
    path.write_text(json.dumps(obj, indent=2)+'\n')

def run(folder, tag, argv, uid=10001, timeout=30):
    argv = list(map(str, argv))
    save(folder/(tag+'.argv'), argv)
    with (folder/(tag+'.stdout')).open('wb') as out, (folder/(tag+'.stderr')).open('wb') as err:
        proc = sp.run(argv, stdout=out, stderr=err, stdin=sp.DEVNULL, env=ENV,
                      user=uid, group=uid, extra_groups=[], timeout=timeout)
    (folder/(tag+'.rc')).write_text(str(proc.returncode)+'\n')
    return proc.returncode

def elf(data):
    require(data[:6]==b'\x7fELF\x02\x01' and len(data)>=64, 'ELF64 LE')
    typ,mach,_,entry,off = struct.unpack_from('<HHIQQ',data,16)
    size,n = struct.unpack_from('<HH',data,54)
    require((typ,mach)==(2,62) and size==56 and off+size*n<=len(data),'ELF header')
    spans=[]
    for i in range(n):
        kind,flags,start,addr,_,length,mem,_=struct.unpack_from('<IIQQQQQQ',data,off+i*size)
        require(kind!=3,'PT_INTERP')
        if kind==1 and flags&1:
            require(length<=mem and start+length<=len(data),'PT_LOAD bounds')
            spans.append((addr,addr+length,start))
    require(any(lo<=entry<hi for lo,hi,_ in spans),'entry outside executable PT_LOAD')
    return spans

lib=C.CDLL(None,use_errno=True)
lib.ptrace.restype=C.c_long
def ptr(op,pid=0,addr=0,arg=0):
    C.set_errno(0)
    v=lib.ptrace(op,pid,C.c_void_p(addr),C.c_void_p(arg))
    if v==-1 and C.get_errno():
        raise Block(f'ptrace {op}: errno {C.get_errno()}')
    return v

def trace(path,log,probe=False):
    # x86-64 Linux user_regs_struct. Only the direct child is traced.
    steps=[]
    pid=os.fork()
    if pid==0:
        try:
            os.setgroups([])
            os.setgid(10002)
            os.setuid(10002)
            ptr(0)
            os.execve(str(path),[str(path)],ENV)
        except BaseException:
            os._exit(125)
    def wait():
        nonlocal alive
        status=os.waitpid(pid,0)[1]
        alive=os.WIFSTOPPED(status)
        return status
    alive=True
    old=signal.signal(signal.SIGALRM,lambda *_: (_ for _ in ()).throw(Block('trace timeout')))
    signal.alarm(15)
    try:
        s=wait()
        require(alive and os.WSTOPSIG(s)==signal.SIGTRAP,'trace exec unavailable',Block)
        ptr(0x4200,pid,0,1<<20) # PTRACE_O_EXITKILL
        if probe:
            ptr(7,pid)
            require(wait()==0,'trace preflight',Block)
            return
        while len(steps)<20000:
            regs=(C.c_ulonglong*27)()
            ptr(12,pid,0,C.addressof(regs))
            pc=regs[16]
            code=(ptr(1,pid,pc)&((1<<64)-1)).to_bytes(8,'little')
            steps.append(dict(rip=hex(pc),code=code.hex(),rax=regs[10],rcx=regs[11],flags=regs[18]))
            ptr(9,pid)
            s=wait()
            require(alive,'trap expected, got wait status '+str(s))
            sig=os.WSTOPSIG(s)
            if sig==signal.SIGTRAP:
                continue
            ptr(12,pid,0,C.addressof(regs))
            require(sig==signal.SIGILL and regs[16]==pc and code[:2]==b'\x0f\x0b','wrong signal or RIP')
            ptr(7,pid,0,sig)
            final=wait()
            save(log/'wait.json',dict(stop=s,rip=hex(pc),bytes=code[:2].hex(),final=final))
            require(os.WIFSIGNALED(final) and os.WTERMSIG(final)==signal.SIGILL,'SIGILL not delivered')
            return steps
        raise Block('trace budget')
    finally:
        signal.alarm(0)
        signal.signal(signal.SIGALRM,old)
        if alive:
            try:
                os.kill(pid,signal.SIGKILL)
                os.waitpid(pid,0)
            except ProcessLookupError:
                pass
        if not probe:
            save(log/'trace.json',steps)

def trap_case(exe,log,row,spans,data):
    # Keep child streams separate from the observer.
    with (log/'native.stdout').open('wb') as out, (log/'native.stderr').open('wb') as err:
        orig=[os.dup(1),os.dup(2)]
        try:
            os.dup2(out.fileno(),1)
            os.dup2(err.fileno(),2)
            steps=trace(exe,log)
        finally:
            for fd,src in enumerate(orig,1):
                os.dup2(src,fd)
                os.close(src)
    pc=int(steps[-1]['rip'],16)
    require(any(lo<=pc and pc+2<=hi and data[off+pc-lo:off+pc-lo+2]==b'\x0f\x0b'
                for lo,hi,off in spans),'UD2 outside mapped code')
    # Actual backend uses AL,CL and near Jcc. Unknown encoding requires review.
    signed=row['fn']=='checked_add_i8'
    sub=row['id']=='holdout_6'
    flag=2048 if signed else 1
    cc='0f80' if signed else '0f82'
    args=list(map(int,row['args'].split(',')))
    if row['id']=='holdout_5':
        args=[200,56]
    elif row['fn'].startswith('sc_'):
        args=[255,1]
    for i in reversed(range(1,len(steps)-1)):
        b=steps[i]
        if not b['code'].startswith(cc):
            continue
        target=int(b['rip'],16)+6+int.from_bytes(bytes.fromhex(b['code'])[2:6],'little',signed=True)
        if not b['flags']&flag or int(steps[i+1]['rip'],16)!=target:
            continue
        ops=('28c8','2ac1') if sub else ('00c8','02c1')
        for j in reversed(range(i)):
            a=steps[j]
            if a['code'][:4] not in ops:
                continue
            require((a['rax']&255,a['rcx']&255)==tuple(x&255 for x in args[:2]),'unexpected trap operands',Block)
            require(steps[j+1]['flags']&flag,'overflow flag absent')
            save(log/'overflow.json',dict(operation=a,branch=b,target=hex(target),trap=hex(pc)))
            return
    raise Block('inspect trace for alternative instruction sequence')

def rejection(row,rc,msg):
    expected=row['expected']
    require(rc==(3 if expected.startswith('ERR_POLICY') else 1),'wrong rejection status')
    if expected.startswith('ERR_POLICY'):
        require(expected in msg and (row['feature'] or row['target']) in msg,'policy reason')
    elif expected=='UnsupportedExtraParam':
        require(expected in msg,'ABI reason')
    else:
        require('BUILD_ERR semantic:' in msg,'wrong stage')
        markers={'neg_wrong_type_add':'no common lossless type','neg_non_bool_branch_cond':'if condition must be bool',
                 'neg_use_before_init':'uninitialized binding','neg_branch_join_uninit':'uninitialized binding',
                 'neg_invalid_branch_target':'unknown jump target','neg_break_outside_loop':'outside of loop'}
        require(markers[row['id']] in msg,'review semantic diagnostic',Block)

def attempt(row,mode,log):
    kind=row['kind']
    wd=T/log.name
    wd.mkdir()
    os.chown(wd,10001,10001)
    exe=wd/'result'
    if mode=='sentinel':
        exe.write_bytes(b'KEEP_EXISTING')
        os.chown(exe,10001,10001)
    def snapshot():
        if not os.path.lexists(exe): return 'absent'
        if exe.is_symlink() or not exe.is_file(): return 'nonregular'
        return digest(exe)
    before=snapshot()
    cmd=[BIN,'build',F/row['file'],'-o',exe,'--target',row['target'],'--opt','none']
    for key in ('fn','args','feature'):
        if row[key]: cmd.extend(['--'+key,row[key]])
    if kind=='EXIT':cmd.append('--exit-status')
    rc=run(log,'build',cmd)
    after=snapshot()
    save(log/'files.json',dict(before=before,after=after,source=digest(F/row['file'])))
    if kind=='REJECT':
        require(before==after,'output changed')
        rejection(row,rc,(log/'build.stderr').read_text(errors='replace'))
        return
    require(rc==0 and before=='absent' and after not in ('absent','nonregular'),'build failed')
    data=exe.read_bytes()
    spans=elf(data)
    require(run(log,'header',['readelf','-h','-l',exe])==0,'readelf failed',Block)
    (log/'image.elf').write_bytes(data)
    save(log/'invocation.json',[str(exe)])
    if kind=='TRAP':
        require(run(log,'disasm',['objdump','-d','-M','intel',exe])==0,'objdump failed',Block)
        trap_case(exe,log,row,spans,data)
    else:
        status=run(log,'native',[exe],10002,10)
        if kind=='EXIT':
            require(status==132,'expected normal exit 132')
        else:
            require(status==0 and (log/'native.stdout').read_bytes()==(row['expected']+'\n').encode(),'value or exit mismatch')
    require(snapshot()==after,'executable changed',Block)

def plan():
    require(digest(F/'SHA256SUMS')=='c7a0b50dde4b18bb07d9fececd24d754b95b5dfa938656dc38a00d2cc07888e7','frozen manifest',Block)
    for line in (F/'SHA256SUMS').read_text().splitlines():
        h,path=line.split('  ',1)
        require(digest(F/path)==h,path,Block)
    require(digest(F/'V01.tsv')==MATRIX,'matrix',Block)
    rows=list(csv.DictReader((F/'V01.tsv').read_text().splitlines(),delimiter='\t'))
    require(len(rows)==len({r['id'] for r in rows})==65,'case identities',Block)
    jobs=[(r,m) for r in rows for m in (('fresh','sentinel') if r['kind']=='REJECT' else ('native',))]
    require(len(jobs)==79 and sum(m=='native' for _,m in jobs)==51,'inventory',Block)
    return jobs

def main():
    jobs=plan()
    T.mkdir(mode=0o755)
    os.chown(T,10001,10001)
    trace(Path('/usr/bin/true'),E,True)
    save(E/'tools.json',{name:digest(Path(shutil.which(name,path=ENV['PATH']))) for name in
                         ['rustc','cargo','ld','cc','objdump','readelf','python3']})
    for name,option in [('rustc','-Vv'),('cargo','-V'),('ld','--version'),('uname','-a')]:
        require(run(E,name,[name,option])==0,'tool '+name,Block)
    require(run(E,'cargo-build',['cargo','build','--locked','--release','--manifest-path',
                'compiler/Cargo.toml','-p','laras-cli','--bin','laras'],timeout=900)==0,
            'D0 build failed: inspect cargo-build.stderr for source vs environment',Block)
    require(BIN.is_file() and not BIN.is_symlink(),'no binary',Block)
    binary=digest(BIN)
    save(E/'D0.json',dict(binary=binary,matrix=MATRIX,ld=shutil.which('ld',path=ENV['PATH'])))
    shutil.copyfile(BIN,E/'laras.bin')
    shutil.copyfile(F/'V01.tsv',E/'V01.tsv')
    records=[]
    for row,mode in jobs:
        folder=E/(row['id']+'.'+mode)
        folder.mkdir()
        label='MATCH'
        reason=''
        try:
            require(digest(BIN)==binary,'compiler identity changed',Block)
            attempt(row,mode,folder)
        except Fail as exc:
            label,reason='FAIL',str(exc)
        except Exception as exc:
            label,reason='BLOCKED',str(exc)
            (folder/'exception.txt').write_text(traceback.format_exc())
        records.append(dict(case=row,mode=mode,status=label,reason=reason))
        save(E/'results.json',records)
    require(digest(BIN)==binary,'final compiler identity',Block)
    require([(x['case']['id'],x['mode']) for x in records]==[(r['id'],m) for r,m in jobs],'D5',Block)
    bad=[x for x in records if x['status']!='MATCH']
    if bad:
        state='FAIL' if any(x['status']=='FAIL' for x in bad) else 'BLOCKED'
        ids=', '.join(dict.fromkeys(x['case']['id'] for x in bad))
        (E/'status.txt').write_text(f'{state} — {ids}\n')
        return 1
    (E/'status.txt').write_text('65 IDs, 79 builds, 51 native observations matched. D5 reviewer decision pending.\n')
    return 0

if __name__=='__main__':
    try:
        sys.exit(main())
    except Exception as exc:
        traceback.print_exc()
        (E/'status.txt').write_text('BLOCKED — inspect observer.log and D0 evidence.\n')
        sys.exit(2)
