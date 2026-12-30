/-!
# Outward rounding of a share of a share

Model of `of` in `crates/chemilva-regulatory/src/composition.rs`: the share of
a part (`[pl, ph]`) of a whole (`[wl, wh]`), all in integer units of a percent
where `F` units are 100 %. The lower end is rounded down and the upper end up,
so the stated interval must contain the exact product `w * p / F`.

This is a statement about the model, not about the Rust code.
-/

namespace Classify

/-- The model of `of`: lower end rounded down, upper end rounded up. -/
def ofLo (F wl pl : Nat) : Nat := wl * pl / F
def ofHi (F wh ph : Nat) : Nat := (wh * ph + (F - 1)) / F

/-- The stated interval contains the exact product (compared as `F * lo ≤ w * p ≤ F * hi`,
so no division is involved in the statement). -/
theorem of_contains (F wl wh pl ph w p : Nat) (hF : 0 < F)
    (hw : wl ≤ w ∧ w ≤ wh) (hp : pl ≤ p ∧ p ≤ ph) :
    F * ofLo F wl pl ≤ w * p ∧ w * p ≤ F * ofHi F wh ph := by
  obtain ⟨hw1, hw2⟩ := hw
  obtain ⟨hp1, hp2⟩ := hp
  have lo : wl * pl ≤ w * p := Nat.mul_le_mul hw1 hp1
  have hi : w * p ≤ wh * ph := Nat.mul_le_mul hw2 hp2
  constructor
  · have := Nat.mul_div_le (wl * pl) F
    unfold ofLo
    omega
  · have h := Nat.div_add_mod (wh * ph + (F - 1)) F
    have hr := Nat.mod_lt (wh * ph + (F - 1)) hF
    unfold ofHi
    generalize F * ((wh * ph + (F - 1)) / F) = q at h ⊢
    omega

end Classify
