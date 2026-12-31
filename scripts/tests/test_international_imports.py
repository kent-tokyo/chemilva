import csv
import io
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch
import zipfile
from scripts.generators.international_sources import china_hazchem,pdf,tabular
from scripts.generators import acquire_international_regulatory as acquire
from scripts.generators import import_international_regulatory as importer
from scripts.checks.check_international_sources import verify_tsca

class InternationalImportTests(unittest.TestCase):
    def archive(self,root,extra=False):
        path=root/'qa.zip'
        with zipfile.ZipFile(path,'w') as z:
            for table,columns in tabular.TSCA_COLUMNS.items():
                fields=sorted(columns)+(['UNREVIEWED'] if extra else [])
                row={k:'' for k in fields};row.update(ID='QA-1',ACTIVITY='INACTIVE',FLAG='QA FLAG')
                if table=='TSCAINV':row.update(CASRN='9999999-99-5',ChemName='Synthetic QA only',DEF='QA definition',UVCB='UVCB')
                else:row.update(GenericName='Synthetic confidential QA family',ACCNO='QA-ACCESSION',PMNNO='QA-PMN')
                stream=io.StringIO();w=csv.DictWriter(stream,fieldnames=fields);w.writeheader();w.writerow(row);z.writestr(table+'_QA.csv',stream.getvalue())
        return path

    def test_all_epa_fields_generic_identity_and_inactive_flags_are_preserved(self):
        with tempfile.TemporaryDirectory() as tmp:
            data=importer.transform('us-tsca-zip',self.archive(Path(tmp)),'2026-12-27')
            self.assertEqual(len(data['entries']),2)
            verify_tsca(data,Path(tmp)/'qa.zip')
            generic=next(e for e in data['entries'] if e['codes'].get('confidential_identity'))
            self.assertEqual(generic['cas_numbers'],[])
            self.assertEqual(generic['codes']['accession_number'],'QA-ACCESSION')
            self.assertEqual(generic['codes']['ACTIVITY'],'INACTIVE')
            for e in data['entries']:
                raw=json.loads(e['codes']['source_row_json'])
                for k,v in raw.items():self.assertEqual(e['codes'][k],v)
            data['entries'][0]['codes']['FLAG']='lost flag'
            with self.assertRaisesRegex(AssertionError,'flag/column'):verify_tsca(data,Path(tmp)/'qa.zip')
            with self.assertRaisesRegex(ValueError,'headers'):importer.transform('us-tsca-zip',self.archive(Path(tmp),extra=True),'2026-12-27')

    def test_merged_reach_entries_and_cross_page_restrictions_are_not_lost(self):
        class Page:
            def get_text(self):return '02006R1907 — EN — 11.05.2026 — 068.001'
        class Table:
            col_count=2
            def extract(self):return [['28. Synthetic QA carcinogen\n29. Synthetic QA mutagen\n30. Synthetic QA reproductive toxicant','Common QA limitation'],['','Continued QA exemption'],['18a. QA lettered entry','Lettered QA restriction']]
        with patch.object(pdf,'tables',return_value=iter([(1,Page(),[Table()])])):
            entries,_=pdf.reach(Path('unused'),'2026-12-27',17)
        self.assertEqual([e['codes']['entry_number'] for e in entries],['28','29','30','18a'])
        for e in entries[:3]:self.assertIn('Continued QA exemption',e['codes']['restriction_conditions_raw'])

    def test_error_page_download_is_recorded_as_incomplete_not_importable_data(self):
        with tempfile.TemporaryDirectory() as tmp:
            out=Path(tmp)/'new-archive'
            def download(args,**kwargs):
                Path(args[args.index('--output')+1]).write_text('upstream error page')
            with patch('sys.argv',['acquire','eu-clp-annex6-pdf','--download','--rights-reviewed','--output',str(out)]),patch('subprocess.run',side_effect=download):
                with self.assertRaisesRegex(ValueError,'format'):acquire.main()
            self.assertFalse(json.loads((out/'acquisition.json').read_text())['complete'])

    def test_carbon_ranges_and_clp_index_numbers_are_not_cas_tokens(self):
        import re
        self.assertEqual(re.findall(pdf.CAS,'C16-18-2 and 601-014-00-0'),[])
        self.assertEqual(re.findall(pdf.CAS,'CAS No 71-43-2'),['71-43-2'])

    def test_explicit_network_and_rights_flags_are_required_before_any_download(self):
        for args in [['us-tsca-zip','--output','/unused'],['us-tsca-zip','--download','--output','/unused']]:
            with patch('sys.argv',['acquire']+args),patch('subprocess.run') as network:
                with self.assertRaises(SystemExit):acquire.main()
                network.assert_not_called()
        with patch('sys.argv',['import','us-tsca-zip','/unused','--retrieved-on','2026-12-27','--output','/unused']),patch.object(importer,'transform') as run:
            with self.assertRaises(SystemExit):importer.main()
            run.assert_not_called()

    def hazchem_pages(self,rows):
        class Page:
            def get_text(self,kind='text',clip=None):return clip
        class Row:
            def __init__(self,english):self.cells=[None,None,None,english]
        class Table:
            col_count=7
            def __init__(self):
                self.data=[['序号','品名','别名','英文名','CAS 号','危险性类别','备注']]+rows
                # The clip returns the wrapped text with the spaces extraction drops.
                self.rows=[Row((r[3] or '').replace('|','')) for r in self.data]
            def extract(self):return [[c.replace(' \n','\n').replace('|','') if c else c for c in r] for r in self.data]
        return patch.object(china_hazchem,'tables',return_value=iter([(1,Page(),[Table()])]))

    def test_hazchem_forms_wrapped_identifiers_and_remarks_are_kept(self):
        rows=[['1','合 成 甲\n物','别名一；别名二[甲;乙]','qa sub\nstance;more \nthan one','71-43-2;1\n2141-20-7','易燃液体,类别2','剧毒'],
              [None,'合成甲物[溶液]',None,'qa solution',None,'易燃液体,类别3',None],
              ['2','含易燃溶剂的制品','','products','','易燃液体,类别2\n判断。',''],
              [None,'常见品种如下：',None,None,None,None,None],
              [None,'1.涂料','漆','paints','',None,None],
              ['2','2.胶','','glue','','',''],
              ['','3.油墨','','ink','','判断。','']]
        with self.hazchem_pages(rows),patch.object(china_hazchem,'NUMBERS',2):
            entries,meta=china_hazchem.catalogue(Path('unused'),'2026-12-31')
        self.assertEqual(meta['law'],'cn_hazchem')
        first,last=entries
        self.assertEqual(first['names'],['合成甲物','别名一','别名二[甲;乙]','qa substance','more than one','合成甲物[溶液]','qa solution'])
        # A number wrapped inside the cell must not become another substance's CAS.
        self.assertEqual(first['cas_numbers'],['71-43-2','12141-20-7'])
        self.assertEqual(first['designation'],'hazardous_chemical_highly_toxic')
        self.assertEqual(first['codes']['classification_raw'],'合成甲物:\n易燃液体,类别2\n\n合成甲物[溶液]:\n易燃液体,类别3')
        self.assertEqual(last['names'],['含易燃溶剂的制品','products','涂料','漆','paints','胶','glue','油墨','ink'])
        self.assertEqual(last['codes']['classification_raw'],'易燃液体,类别2\n判断。')
        self.assertEqual((last['designation'],last['cas_numbers']),('hazardous_chemical',[]))

    def test_hazchem_missing_numbers_and_unnamed_rows_are_refused(self):
        row=lambda number,name:[number,name,'','','','','']
        for rows,message in [([row('1','甲'),row('3','丙')],'out of order'),([row('1','甲')],'found 1'),([row('1','')],'without a name'),([row('','甲')],'no number')]:
            with self.hazchem_pages(rows),patch.object(china_hazchem,'NUMBERS',3),self.assertRaisesRegex(ValueError,message):
                china_hazchem.catalogue(Path('unused'),'2026-12-31')

    def test_hazchem_notices_need_their_own_wording(self):
        import gzip
        cells=lambda *v:'<tr>'+''.join(f'<td><p>{c}</p></td>' for c in v)+'</tr>'
        items=[('1','甲','','624-65-7',''),('2','乙','别名一</p><p>别名二','71-43-2','剧毒')]+[(str(n),f'丙{n}','','71-43-2','') for n in (3,4,5)]
        html='<script>x</script><p>发布日期：</p><p>2026年04月16日</p><p>2026年</p><p>第 3 号</p><p>本公告自公布之日起施行。</p><table>'+cells('序号','品名','别名','CAS号','备注')+''.join(cells(*i) for i in items)+'</table>'
        with tempfile.TemporaryDirectory() as tmp:
            path=Path(tmp)/'notice.html';path.write_bytes(gzip.compress(html.encode()))
            entries=importer.transform('cn-hazchem-2026-additions-html',path,'2026-12-31')['entries']
            self.assertEqual([e['cas_numbers'][0] for e in entries[:2]],['624-65-7','71-43-2'])
            self.assertEqual(entries[1]['names'],['乙','别名一','别名二'])
            self.assertEqual(entries[1]['designation'],'hazardous_chemical_highly_toxic')
            self.assertEqual(entries[0]['effective']['from'],'2026-04-16')
            for broken in [html.replace('第 3 号','第 4 号'),html.replace('发布日期',''),html.replace('<p>5</p>','<p>6</p>')]:
                path.write_text(broken,encoding='utf-8')
                with self.assertRaises(ValueError):importer.transform('cn-hazchem-2026-additions-html',path,'2026-12-31')
        class Page:
            def __init__(self,text):self.text=text
            def get_text(self):return self.text
        notice='2022 年 第8号 将“1674 柴油[闭杯闪点≤60℃]”调整为“1674 柴\n油”。本公告自 2023 年 1 月 1 日起施行。'
        with patch.object(china_hazchem,'tables',return_value=iter([(1,Page(notice),[])])):
            entries,_=china_hazchem.diesel(Path('unused'),'2026-12-31')
        self.assertEqual((entries[0]['names'],entries[0]['effective']['from']),(['柴油'],'2023-01-01'))
        with patch.object(china_hazchem,'tables',return_value=iter([(1,Page('other'),[])])),self.assertRaisesRegex(ValueError,'wording'):
            china_hazchem.diesel(Path('unused'),'2026-12-31')

if __name__=='__main__':unittest.main()
