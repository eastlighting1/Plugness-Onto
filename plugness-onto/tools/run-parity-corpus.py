"""Run each stored scenario once; retain every failure instead of aborting early.

This is local diagnostic orchestration, not a retry-to-pass policy. The native
matrix owns all assertions. Exit 1 if any row fails or no result is produced.
"""
import argparse, concurrent.futures, json, os, subprocess
from pathlib import Path

p=argparse.ArgumentParser()
for key in ('runner','yaml','onto','core','runtime','out'):p.add_argument('--'+key,required=True,type=Path)
p.add_argument('--jobs',type=int,default=2)
p.add_argument('--names',nargs='*')
a=p.parse_args();root=Path(__file__).resolve().parents[2];corpus=root/'conformance/scenarios'
assert 1<=a.jobs<=4
for key in ('runner','yaml','onto','core','runtime'):setattr(a,key,getattr(a,key).resolve(strict=True))
a.out=a.out.resolve();a.out.mkdir(parents=True,exist_ok=False)
names=sorted(x.parent.name for x in corpus.glob('*/scenario.json'))
if a.names:
 assert set(a.names)<=set(names),'unknown scenario'
 names=sorted(set(a.names))
assert names
def run(name):
 report=a.out/(name+'.json');env=dict(os.environ,PLUGNESS_PARITY_FILTER=name)
 cmd=[str(a.runner),str(a.yaml),str(a.onto),str(report),'--core',str(a.core),'--runtime',str(a.runtime),'--corpus',str(corpus)]
 try:
  result=subprocess.run(cmd,capture_output=True,timeout=600,env=env)
  (a.out/(name+'.log')).write_bytes(result.stdout+result.stderr)
  value=json.loads(report.read_text(encoding='utf-8')) if report.exists() else None
  passed=result.returncode==0 and value is not None and len(value['rows'])==1 and value['rows'][0]['scenario']=='SC-'+name and value['rows'][0]['status'] in ('passed','internal_passed')
  return {'scenario':'SC-'+name,'passed':passed,'exit':result.returncode,'report':report.name if report.exists() else None,'internal_only':bool(value and value['rows'][0]['status']=='internal_passed')}
 except subprocess.TimeoutExpired as error:
  (a.out/(name+'.log')).write_bytes((error.stdout or b'')+(error.stderr or b'')+b'\nHARNESS TIMEOUT\n')
  return {'scenario':'SC-'+name,'passed':False,'reason':'timeout'}
rows=[]
with concurrent.futures.ThreadPoolExecutor(max_workers=a.jobs) as pool:
 for result in pool.map(run,names):
  rows.append(result);print(json.dumps(result),flush=True)
  (a.out/'progress.json').write_text(json.dumps(rows,indent=2)+'\n',encoding='utf-8')
report={'schema':1,'qualification':'internal assertions; explicit external conditions remain unevaluated','scope':'selected' if a.names else 'all stored scenario manifests','passed':all(r['passed'] for r in rows),'count':len(rows),'rows':rows}
(a.out/'result.json').write_text(json.dumps(report,indent=2)+'\n',encoding='utf-8')
raise SystemExit(0 if report['passed'] else 1)
