/-!
# Acute toxicity of an incomplete mixture: two endpoints are not enough

Model of `acute` in `crates/chemilva-classify/src/engine.rs` (CLP 3.1.3.6) for
an oral mixture with two ingredients and `complete = false`. Concentrations
`a`, `b` are whole percent. Ingredient A has ATE 140 mg/kg, ingredient B has
ATE 100000 mg/kg, and the rest of the mixture is unknown. When more than
10 % is unknown, the numerator of the additivity formula is `100 - unknown`,
which is `a + b`; so

  ATEmix = (a + b) / (a / 140 + b / 100000),

and category 3 needs ATEmix ≤ 300. Written without division:
-/

namespace Classify

/-- Category 3 (oral): `(a + b) / (a / 140 + b / 100000) ≤ 300`, cleared of denominators. -/
def cat3 (a b : Nat) : Prop :=
  (a + b) * 140 * 100000 ≤ 300 * (a * 100000 + b * 140)

instance (a b : Nat) : Decidable (cat3 a b) := by unfold cat3; infer_instance

/-- A at 10–20 %, B at 20–40 %: both endpoints of the stated ranges miss category 3,
but a point inside the ranges reaches it. The result at the two endpoints
(all at the lower ends, all at the upper ends) is therefore not the result for the
whole range. This is the model of the behaviour of the current engine, which
compares only those two endpoints. -/
theorem endpoints_do_not_decide :
    ¬ cat3 10 20 ∧ ¬ cat3 20 40 ∧ cat3 20 20 := by
  decide

end Classify
