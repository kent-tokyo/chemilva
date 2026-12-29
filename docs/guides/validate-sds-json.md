# Check a safety data sheet (SDS) held as JSON

**English** | [日本語](validate-sds-json_ja.md)

Validate a sixteen-section safety data sheet (SDS) written as structured JSON: missing or out-of-order sections, inconsistent composition, unsupported claims and more. It runs offline and does not write SDS text.

Start from the example [`synthetic-sds.json`](../../tests/chemilva/inputs/synthetic-sds.json) (save it as `sds.json`).

```bash
chemilva sds sds.json              # overall consistency report
chemilva sds sds.json --detailed   # per area; exit 0 passed, 1 failed, 3 needs review
chemilva sds sds.json --screen --as-of 2026-12-27   # also check components against Japan's lists
```

The report has `status` (`passed`, `needs_review` or `failed`), one entry per check in `checks` and a list of `issues` with the path of each problem. The example gives `needs_review` because it has no regulatory claim; a file with section 16 removed gives `failed` with `section_sequence`.

## Related

- Japanese MHLW exchange format: `--from-mhlw` and `--to-mhlw`, or [`chemilva-mhlw`](../../crates/chemilva-mhlw/README.md)
- Comparing two revisions: `chemilva sds old.json --compare new.json`
- Document model: [`chemilva-sds`](../../crates/chemilva-sds/README.md)

A clean report does not show that the sheet is legally sufficient or that its facts are true.

[All guides](README.md)
