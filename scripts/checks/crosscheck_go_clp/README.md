# Cross-check against go-clp

A comparison, run weekly in CI, of `chemilva-classify` (CLP rule book) with
[go-clp](https://github.com/cpouldev/go-clp) v0.1.0 (Apache-2.0, `ClassifyMixture`).
Nothing from go-clp is copied into this repository: the helper downloads it with
`go build`, and the inputs are generated synthetic mixtures.

```sh
cd scripts/checks/crosscheck_go_clp
go build -o /tmp/xcheck .                           # needs network to fetch go-clp
cargo build --release -p chemilva-cli
python3 compare.py ../../../target/release/chemilva /tmp/xcheck \
  --check ../../../validation/results/classification-accuracy.json
```

`--out FILE` writes the results instead of checking them. The run is
deterministic for a seed; about 30 s on 4 cores.

## What is run

| Part | Input | What is checked |
|---|---|---|
| `single` | 10,000 mixtures of single concentrations, 13 endpoints each | every result lands in exactly one bucket: agree, sub-category not compared, known difference, unexplained, undetermined, refused. The total must equal cases x 13 |
| `ranges` | 1,000 mixtures with concentration ranges; 20 compositions sampled inside the ranges (uniform, at the corners, one ingredient pushed to an end), each summing to 100 % | go-clp classifies each composition. A determinate verdict must equal go-clp at every point; a held (`straddles`) verdict must contain every point between `at_lower` and `at_upper`. Points outside are failures |
| `missing` | the `single` mixtures with one ingredient no longer stating an endpoint, or left out of an incomplete mixture | a result that was reached must not become `not_classified` (it may become `undetermined`) |
| `invalid` | 10 malformed inputs | each is refused or held, never classified |

go-clp does not derive sub-categories (1A, 1B, 1C), so those are compared by
their digit and counted as `subcategory_not_compared`, not as agreement.
Every ingredient states every endpoint in `single` and `ranges`, so those parts
do not exercise missing data; `missing` does.

## Known differences

Each is decided from the input, not from the size of the difference:

- `aquatic-single-class`: go-clp returns one aquatic class; where Acute 1 holds
  (both engines agree on it) it hides Chronic.
- `stot-summed`: go-clp adds the STOT ingredients of a category together;
  Annex I Table 3.8.3 tests each ingredient. Known only when at least two
  ingredients carry the endpoint and chemilva equals an independent encoding of
  the table.
- `aspiration-small-ingredients`: chemilva leaves out Aspiration 1 ingredients
  below the 1 % relevant-ingredient limit; go-clp adds them to the 10 % total.

The first run also found that chemilva dropped ingredients below 1 % from the
acute toxicity sum although their ATE was known; that is fixed (CLP 3.1.3.6.1 (a)).
This is a comparison of two implementations of the same text, not a validation
against an authority; neither side is taken as right where the text is silent.
