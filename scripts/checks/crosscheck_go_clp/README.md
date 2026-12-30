# Cross-check against go-clp

A comparison, run weekly in CI, of `chemilva-classify` (CLP rule book) with
[go-clp](https://github.com/cpouldev/go-clp) v0.1.0 (Apache-2.0, `ClassifyMixture`).
Nothing from go-clp is copied into this repository: the helper downloads it with
`go build`, and the inputs are generated synthetic mixtures.

```sh
cd scripts/checks/crosscheck_go_clp
GOFLAGS=-mod=mod go build -o /tmp/xcheck .          # needs network to fetch go-clp
cargo build --release -p chemilva-cli
python3 compare.py ../../../target/release/chemilva /tmp/xcheck --cases 2000
```

Half of the cases are random compositions, half put one ingredient at a limit
(minus, at and plus 0.1 percentage point). Every ingredient states every
endpoint, so chemilva never answers `undetermined` and every result is compared.
Compared: acute toxicity (oral), skin, eye, respiratory and skin sensitisation,
mutagenicity, carcinogenicity, reproductive toxicity, STOT, aspiration and
aquatic hazards. go-clp does not derive sub-categories, so categories are
compared by their digit.

The script prints agreement, differences that are understood (`KNOWN`) and
anything else (`DIFF`, exit status 2). Understood differences:

- go-clp returns one aquatic class, so Acute 1 hides Chronic.
- go-clp adds the STOT ingredients of a category together; Annex I 3.8.3.4.1 and
  Table 3.8.3 test each ingredient.

The first run also found that chemilva dropped ingredients below 1 % from the
acute toxicity sum although their ATE was known; that is fixed (CLP 3.1.3.6.1 (a)).
This is a comparison of two implementations of the same text, not a validation
against an authority; neither side is taken as right where the text is silent.
