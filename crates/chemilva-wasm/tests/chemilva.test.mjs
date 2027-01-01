// Runs on the package built by scripts/release/build_npm.sh:
// node --test crates/chemilva-wasm/tests/chemilva.test.mjs
import assert from 'node:assert/strict';
import test from 'node:test';
import { readFileSync } from 'node:fs';

const pkg = new URL('../pkg/', import.meta.url);
const w = await import(new URL('chemilva_wasm.js', pkg));
w.initSync({ module: readFileSync(new URL('chemilva_wasm_bg.wasm', pkg)) });

const input = name =>
  readFileSync(new URL(`../../../tests/chemilva/inputs/${name}`, import.meta.url), 'utf8');
const day = '2026-12-27';

// The first tests cover what chematic-wasm offered, with the same calls.

test('regulatory lookups select the edition in force on the date', () => {
  const r = JSON.parse(w.regulatory_screen_json('{"cas":"108-10-1"}', 'jp_ishl', '2027-04-01'));
  assert.equal(r.status, 'needs_review');
  assert.equal(r.matches[0].entry.codes.label_threshold_percent_raw, '0.1');
  const listed = JSON.parse(w.regulatory_lookup_json('{"cas":"71-43-2"}', 'JP', day));
  assert.equal(listed.matches[0].cas, '71-43-2');
});

test('GHS lookups need local data and keep qualifiers', () => {
  const data = input('synthetic-catalog.json');
  const query = '{"name":"Synthetic QA material"}';
  assert.throws(() => w.ghs_lookup_json('{"cas":"71-43-2"}', 'JP', day));
  const r = JSON.parse(w.ghs_lookup_json(query, 'TEST', day, data));
  assert.equal(r.state, 'found');
  const published = r.matches.find(m => m.record.classifications[0].label_elements_reported);
  const liquid = published.record.classifications[0];
  assert.ok(liquid.hazard_statements.some(s => s.code === 'H225'));
  assert.deepEqual(liquid.signal_words, ['危険', '警告']);
  const catalog = new w.GhsCatalog(data);
  assert.deepEqual(JSON.parse(catalog.lookup(query, 'TEST', day)), r);
  assert.equal(JSON.parse(catalog.lookup(query, 'TEST', '2026-12-28')).state, 'outside_source_period');
  catalog.free();
});

test('SDS roundtrip and checks do not fill in missing text', () => {
  const text = input('synthetic-sds.json');
  assert.deepEqual(JSON.parse(w.sds_roundtrip_json(text)), JSON.parse(text));
  assert.equal(JSON.parse(w.sds_validate_json(text)).consistent, true);
  assert.throws(() => w.sds_roundtrip_json(text.replace('"min": 100', '"min": 0.099999999999999999999')));
  const draft = JSON.parse(text);
  draft.sections[0].text = '';
  const report = JSON.parse(w.sds_validate_json(JSON.stringify(draft)));
  assert.equal(report.consistent, false);
  assert.ok(report.issues.some(i => i.code === 'required'));
});

test('mixture rules keep exact decimal boundaries and unknown exclusions', () => {
  const rules = JSON.parse(input('synthetic-rules.json'));
  const mixture = JSON.parse(input('synthetic-mixture.json'));
  const assess = () =>
    JSON.parse(w.mixture_evaluate_json(JSON.stringify(mixture), day, JSON.stringify(rules))).assessments[0];
  assert.equal(assess().status, 'applicable');
  assert.equal(assess().total.min, '0.3');
  rules.rules[0].threshold.inclusive = false;
  assert.equal(assess().status, 'not_applicable');
  mixture.facts = [];
  rules.rules[0].threshold.inclusive = true;
  assert.equal(assess().status, 'insufficient_information');
  const bundled = JSON.parse(w.mixture_evaluate_json(JSON.stringify(mixture), day));
  assert.equal(bundled.assessments.length, 649);
});

test('hierarchical formulations expand to substance ranges and refuse cycles', () => {
  const exact = p => ({ min: p, max: p });
  const cas = (n, p) => ({ component: { kind: 'cas', cas: n }, percent: exact(p) });
  const item = (id, p) => ({ component: { kind: 'item', id }, percent: exact(p) });
  const mass = (id, lines) => ({ id, basis: 'mass_percent', lines });
  const input = {
    product: 'P',
    items: [
      mass('A', [cas('71-43-2', '70'), cas('108-88-3', '30')]),
      mass('B', [cas('71-43-2', '20'), cas('7732-18-5', '80')]),
      mass('P', [item('A', '60'), item('B', '40')]),
    ],
  };
  const r = JSON.parse(w.composition_expand_json(JSON.stringify(input)));
  const totals = Object.fromEntries(r.substances.map(s => [s.cas, s.total.min]));
  assert.deepEqual(totals, { '71-43-2': '50', '108-88-3': '18', '7732-18-5': '32' });
  assert.equal(r.unknown, null);
  input.items[0].lines.push(item('P', '0'));
  assert.throws(() => w.composition_expand_json(JSON.stringify(input)), /cycle/);
});

test('handled amounts follow the issued quantities and formulations', () => {
  const r = JSON.parse(w.prtr_handled_json(JSON.stringify({
    fiscal_year: 2026,
    issues: [{ item: 'P', quantity: { value: '30', unit: 'kg' } }],
    items: [{ id: 'P', basis: 'mass_percent', composition_complete: true, lines: [
      { component: { kind: 'cas', cas: '108-88-3' }, percent: { min: '70', max: '70' } },
      { component: { kind: 'cas', cas: '7732-18-5' }, percent: { min: '30', max: '30' } },
    ] }],
  })));
  assert.equal(r.status, 'assessed');
  assert.deepEqual(r.substances.map(s => [s.cas, s.handled_kg]), [['108-88-3', { min: '21', max: '21' }]]);
});

test('name candidates and bundled laws come from the bundled lists', () => {
  const found = JSON.parse(w.regulatory_suggest_json('べんぜん', 3));
  assert.equal(found.length, 3);
  assert.deepEqual(found[0].cas_numbers, ['71-43-2']);
  assert.ok(found[0].laws.includes('jp_prtr'));
  assert.deepEqual(JSON.parse(w.regulatory_suggest_json('zzzz-no-such-name', 3)), []);
  const laws = JSON.parse(w.regulatory_laws_json());
  assert.equal(laws.length, 7);
  assert.equal(laws.find(l => l.law === 'jp_prtr').screen, false);
  assert.ok(laws.every(l => l.editions.every(e => e.coverage.from)));
});

test('source identifiers stay distinct from CAS numbers', () => {
  const data = input('synthetic-international.json');
  const code = ['accession_number', 'QA-ACCESSION', 'us_tsca', day];
  const r = JSON.parse(w.regulatory_code_lookup_json(...code, data));
  assert.equal(r.status, 'needs_review');
  assert.deepEqual(r.matches[0].entry.cas_numbers, []);
  const registry = new w.RegulatoryRegistry(data);
  assert.deepEqual(JSON.parse(registry.screen_code(...code)), r);
  const named = registry.screen('{"name":"Original synthetic QA only"}', 'us_tsca', day);
  assert.equal(JSON.parse(named).matches.length, 1);
  registry.free();
  assert.throws(() => w.regulatory_code_lookup_json('CAS', ...code.slice(1), data));
});

// New in this package.

test('a registry without an argument uses the bundled Japanese lists', () => {
  const registry = new w.RegulatoryRegistry();
  const query = '{"cas":"108-10-1"}';
  assert.equal(registry.screen(query, 'jp_ishl', day), w.regulatory_screen_json(query, 'jp_ishl', day));
  registry.free();
});

test('errors are thrown as strings', () => {
  const thrown = call => {
    try { call(); } catch (e) { return e; }
    assert.fail('nothing was thrown');
  };
  assert.match(thrown(() => w.regulatory_screen_json('{"cas":"bad"}', 'jp_ishl', day)), /cas/i);
  assert.equal(
    thrown(() => w.regulatory_lookup_json(JSON.stringify({ name: 'x'.repeat(5000) }), 'JP', day)),
    'query exceeds 4096 bytes');
  assert.equal(typeof thrown(() => w.sds_validate_json('{"schema_version":99}')), 'string');
});

test('SDS review, comparison, screening and list changes', () => {
  const text = input('synthetic-sds.json');
  assert.equal(JSON.parse(w.sds_validate_detailed_json(text)).outcome, 'needs_review');
  const same = w.sds_compare_json(text, text);
  const newer = JSON.parse(text);
  newer.sections[3].text += ' Revised.';
  assert.notEqual(w.sds_compare_json(text, JSON.stringify(newer)), same);
  assert.equal(typeof JSON.parse(w.sds_screen_json(text, day)), 'object');
  const page = '3. Composition/information on ingredients\nToluene\t108-88-3\t99 wt%\n4. First aid measures';
  assert.equal(JSON.parse(w.sds_extract_json(JSON.stringify({ text: page }))).status, 'complete');
  const lists = input('synthetic-international.json');
  assert.equal(typeof JSON.parse(w.sds_assess_changes_json(`[${text}]`, lists, lists)), 'object');
});

test('MHLW exchange format in both directions', () => {
  const { mhlw, not_written } = JSON.parse(w.sds_to_mhlw_json(input('synthetic-sds.json')));
  assert.ok(Array.isArray(not_written));
  assert.equal(JSON.parse(w.sds_from_mhlw_json(JSON.stringify(mhlw))).document.sections.length, 16);
});

test('labels', () => {
  assert.equal(typeof w.regulatory_label('jp_ishl', 'ja'), 'string');
  assert.notEqual(w.regulatory_label('jp_ishl', 'ja'), w.regulatory_label('jp_ishl', 'en'));
  assert.equal(w.regulatory_label('no_such_code', 'ja'), undefined);
  assert.throws(() => w.regulatory_label('jp_ishl', 'xx'));
  assert.equal(w.ghs_endpoint_label('flammable_liquid', 'ko'), '인화성 액체');
});

test('HS lookup, search and suggestions', () => {
  const table = new w.HsTable('import');
  assert.equal(JSON.parse(table.lookup('2914.11', '2026-12-28')).entry.name, 'アセトン');
  assert.equal(JSON.parse(table.search('methanol', '2026-12-28', 1)).matches[0].code, '290511');
  const product = {
    smiles: 'CC(C)=O', composition: { kind: 'substance' }, direction: 'import', as_of: '2026-12-28',
  };
  // A structure and a listed CAS number both reach the line here.
  const first = p => JSON.parse(table.suggest(JSON.stringify(p))).candidates[0].code;
  assert.equal(first(product), '291411');
  assert.equal(first({ ...product, smiles: undefined, cas: '67-64-1' }), '291411');
  assert.throws(() => table.suggest(JSON.stringify({ ...product, direction: 'export' })));
  table.free();
  assert.throws(() => new w.HsTable('transit'));
});

test('mixture classification matches the shared golden result', () => {
  const expected = JSON.parse(
    readFileSync(new URL('../../../tests/chemilva/classify-expected.json', import.meta.url), 'utf8'));
  const report = JSON.parse(w.classify_mixture_json(input('synthetic-classify.json'), 'clp'));
  assert.deepEqual(report, expected);
  assert.throws(() => w.classify_mixture_json(input('synthetic-classify.json'), 'nope'));
});

test('ten concentration ranges are searched and the search is reported', t => {
  const components = Array.from({ length: 10 }, (_, i) => ({
    id: `c${i}`, concentration: { min: '0', max: '9' }, basis: 'mass_percent',
    classifications: {}, ate: { oral: 100 * (i + 1) },
  }));
  const mixture = JSON.stringify({ id: 'ranges', complete: false, components });
  const started = performance.now();
  const report = JSON.parse(w.classify_mixture_json(mixture, 'clp'));
  // Recorded, not asserted: the time depends on the machine.
  t.diagnostic(`10 ranged components: ${(performance.now() - started).toFixed(1)} ms`);
  const oral = report.outcomes.find(o => o.endpoint === 'acute_toxicity_oral');
  assert.equal(oral.search.ranged_components, 10);
  assert.equal(oral.search.limit_reached, false);
  assert.ok(oral.search.points_evaluated > 0);
});

test('road transport matches the shared golden result', () => {
  const expected = JSON.parse(
    readFileSync(new URL('../../../tests/chemilva/transport-expected.json', import.meta.url), 'utf8'));
  const report = JSON.parse(w.check_jp_road_transport_json(input('synthetic-transport.json')));
  assert.deepEqual(report, expected);
  assert.throws(() => w.check_jp_road_transport_json('{"id":"x","items":[]}'));
});

test('US transport answers match the shared golden result', () => {
  const expected = JSON.parse(
    readFileSync(new URL('../../../tests/chemilva/us49-expected.json', import.meta.url), 'utf8'));
  assert.deepEqual(JSON.parse(w.us49_transport_json(input('synthetic-us49.json'))), expected);
});

test('SDS section 14 is compared with the US table', () => {
  const report = JSON.parse(w.sds_check_us49_json(input('synthetic-sds.json')));
  assert.equal(report.status, 'not_evaluated');
});

test('official statement wording is returned or absent, never translated', () => {
  assert.equal(w.ghs_statement('H225', 'de'), 'Flüssigkeit und Dampf leicht entzündbar.')
  assert.equal(w.ghs_statement('H999', 'en'), undefined)
  assert.equal(w.ghs_signal_word('warning', 'fr'), 'Attention')
  assert.equal(w.ghs_sds_heading('2', 'en'), 'Hazards identification')
  assert.throws(() => w.ghs_statement('H225', 'zh-cn'))
})

test('statement texts of MHLW JSON are compared and filled', () => {
  const doc = JSON.stringify({HazardStatement: [{HazardStatementCode: 'H225', FullText: 'old'}]})
  assert.equal(JSON.parse(w.sds_check_statements_json(doc, 'en'))[0].status, 'differs')
  assert.match(w.sds_with_published_statements_json(doc, 'en'), /Highly flammable/)
  assert.equal(w.ghs_detect_sds_language('nothing here'), undefined)
})

test('label elements and text sources', () => {
  const request = { classifications: [{ endpoint: 'flammable_liquid', category: '2' }], languages: ['de'] }
  const label = JSON.parse(w.ghs_label_json(JSON.stringify(request)))
  assert.deepEqual(label.pictograms, ['GHS02'])
  assert.equal(label.signal, 'danger')
  assert.match(JSON.parse(w.ghs_statement_source('ja')).title, /Rev\.7/)
  assert.ok(w.ghs_statement_languages('H225').includes('de'))
  assert.deepEqual(JSON.parse(w.ghs_check_sds_headings('危険有害性の要約', 'ja')).found, [2])
  assert.equal(JSON.parse(w.ghs_detect_language('Sicherheitsdatenblatt')), null)
})

test('printed label check', () => {
  const elements = { classifications: [{ endpoint: 'flammable_liquid', category: '2' }], languages: ['en'] }
  const result = JSON.parse(w.ghs_check_label_json(JSON.stringify({ elements, printed: {} })))
  assert.equal(result.status, 'incomplete')
  assert.ok(result.issues.some(i => i.code === 'pictogram_missing'))
})

test('PFAS definitions', () => {
  const report = JSON.parse(w.pfas_screen_json('OC(=O)C(F)(F)F'));
  assert.deepEqual(report.definitions.map((d) => d.outcome), ['matched', 'not_matched']);
});
