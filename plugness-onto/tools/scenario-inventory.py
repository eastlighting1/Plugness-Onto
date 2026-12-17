"""Audit Annex F scenario names against actual central and frontend source files."""
import json,re,sys
from pathlib import Path
root=Path(__file__).resolve().parents[2]
text=(root/'docs/design/SRS-Annexes/F-verification-specification.md').read_text(encoding='utf-8')
section=text.split('### 4.3 Scenario catalog')[1].split('### 4.4')[0]
rows=[]
for match in re.finditer(r'^\*\*(SC-[\w-]+)\*\*[^\n]*\n(.*?)(?=^\*\*SC-|\Z)',section,re.M|re.S):
    name=match[1][3:];heading=match[0].splitlines()[0]
    has_y=bool(re.search(r'\bY\b',heading));has_o=bool(re.search(r'\bO\b',heading))
    # Group C inherits Y+O from its introductory paragraph.
    group_c=section.index('Group C:') < match.start() < section.index('Group D:')
    applicable=['yaml','onto'] if (has_y and has_o) or group_c else ['yaml'] if has_y else ['onto'] if has_o else []
    manifest=root/'conformance/scenarios'/name/'scenario.json'
    paths={frontend:str(Path('conformance')/{'plugness-iac':'yaml','plugness-onto':'onto'}[repository]/'scenarios'/name/entry).replace('\\','/') for frontend,repository,entry in [('yaml','plugness-iac','plugness.yaml'),('onto','plugness-onto','plugness.onto.ttl')] if frontend in applicable}
    rows.append({'id':match[1],'frontends':applicable,'manifest':manifest.exists(),'sources':{frontend:{'path':path,'exists':(root/path).is_file()} for frontend,path in paths.items()}})
report={'schema':1,'catalogueCount':len(rows),'missingManifests':[r['id'] for r in rows if not r['manifest']],'missingSources':[f"{r['id']}:{f}" for r in rows for f,s in r['sources'].items() if not s['exists']],'rows':rows}
output=root/'target/WBS-scenario-inventory.json';output.parent.mkdir(exist_ok=True);output.write_text(json.dumps(report,indent=2)+'\n',encoding='utf-8')
print(json.dumps({k:v for k,v in report.items() if k!='rows'}))
if '--check' in sys.argv and (report['missingManifests'] or report['missingSources']):sys.exit(1)
