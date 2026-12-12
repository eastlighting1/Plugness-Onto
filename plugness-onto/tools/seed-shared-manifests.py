"""Import the pre-existing independently reviewed projected oracles; never compile."""
import json,shutil,re
from pathlib import Path
root=Path(__file__).resolve().parents[2]
baseline=(root/'docs/design/SRS-Annexes/F-verification-specification.md').read_text(encoding='utf-8')
for source in sorted((root/'conformance/yaml/scenarios').iterdir()):
    if not (source/'expected.projected.json').is_file():continue
    target=root/'conformance/scenarios'/source.name;target.mkdir(parents=True,exist_ok=True)
    if (target/'scenario.json').exists():continue
    expected=json.loads((source/'expected.projected.json').read_text(encoding='utf-8'))
    block=baseline.split('**SC-'+source.name+'**',1)[1].split('**SC-',1)[0]
    codes=json.loads((source/'expected.diagnostics.json').read_text(encoding='utf-8'))
    manifest={'id':'SC-'+source.name,'expect':'ir','frontends':['yaml','onto'],'kinds':sorted({r['kind'] for r in expected}),'components':sorted(set(re.findall(r'\b[A-Z]{3}\b',block.split('- *Input.*')[0]))),'verifies':sorted(set(re.findall(r'(?:FR|DR|RS|IR)-[A-Z0-9-]+',block))),'milestone':'M7','compareLocation':False,'variants':[],'coreDiagnostics':codes}
    (target/'scenario.json').write_text(json.dumps(manifest,indent=2)+'\n',encoding='utf-8')
    shutil.copyfile(source/'expected.projected.json',target/'expected.ir.json')
    shutil.copyfile(source/'intent.md',target/'intent.md')
