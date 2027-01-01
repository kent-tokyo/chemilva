/-!
# Pinning the two free ingredients that the reduction leaves

`reduce` (`Search.lean`) leaves at most one ingredient per slope class strictly
inside its range, so at most two: `x`, whose concentration is known, and `y`,
whose concentration counts towards the unknown share. With the others fixed,
the region left is a box cut by a band on the sum:

* `lx ≤ x ≤ hx` and `ly ≤ y ≤ hy`, the stated ranges;
* `l ≤ x + y ≤ s`: the sum of all ingredients is at most 100 %, and is 100 %
  for a complete composition;
* the unknown share at most, or above, 10 % involves `y` alone, so it is a
  tighter `ly` or `hy`.

`pin` proves that a linear score takes no lower value inside the region than at
a point where two of these limits are reached: a corner of the box, or an end
of one range on a limit of the sum. Those are the compositions the engine
tries. With the weights negated it is the same for the highest value.
-/

namespace Classify.Pin

structure Box where
  lx : Int
  hx : Int
  ly : Int
  hy : Int
  l : Int
  s : Int

def Feasible (b : Box) (x y : Int) : Prop :=
  b.lx ≤ x ∧ x ≤ b.hx ∧ b.ly ≤ y ∧ b.hy ≥ y ∧ b.l ≤ x + y ∧ x + y ≤ b.s

def AtX (b : Box) (x : Int) : Prop := x = b.lx ∨ x = b.hx
def AtY (b : Box) (y : Int) : Prop := y = b.ly ∨ y = b.hy
def AtSum (b : Box) (x y : Int) : Prop := x + y = b.l ∨ x + y = b.s

/-- Two limits that together fix the point. -/
def Vertex (b : Box) (x y : Int) : Prop :=
  (AtX b x ∧ AtY b y) ∨ (AtX b x ∧ AtSum b x y) ∨ (AtY b y ∧ AtSum b x y)

private theorem down (w a a' : Int) (hw : 0 ≤ w) (h : a' ≤ a) : w * a' ≤ w * a :=
  Int.mul_le_mul_of_nonneg_left h hw

private theorem up (w a a' : Int) (hw : w ≤ 0) (h : a ≤ a') : w * a' ≤ w * a :=
  Int.mul_le_mul_of_nonpos_left hw h

/-- With `x` at an end of its range, move `y`. -/
private theorem pin_y (b : Box) (u v x y : Int) (h : Feasible b x y) (hx : AtX b x) :
    ∃ y', Feasible b x y' ∧ Vertex b x y' ∧ u * x + v * y' ≤ u * x + v * y := by
  unfold Feasible at h
  rcases Int.le_total 0 v with hv | hv
  · -- lower `y` to its own limit or to the lower limit of the sum
    refine ⟨max b.ly (b.l - x), ?_, ?_, ?_⟩
    · unfold Feasible; omega
    · by_cases c : b.l - x ≤ b.ly
      · exact Or.inl ⟨hx, Or.inl (by omega)⟩
      · exact Or.inr (Or.inl ⟨hx, Or.inl (by omega)⟩)
    · exact Int.add_le_add_left (down v y _ hv (by omega)) _
  · refine ⟨min b.hy (b.s - x), ?_, ?_, ?_⟩
    · unfold Feasible; omega
    · by_cases c : b.hy ≤ b.s - x
      · exact Or.inl ⟨hx, Or.inr (by omega)⟩
      · exact Or.inr (Or.inl ⟨hx, Or.inr (by omega)⟩)
    · exact Int.add_le_add_left (up v y _ hv (by omega)) _

/-- With `y` at an end of its range, move `x`. -/
private theorem pin_x (b : Box) (u v x y : Int) (h : Feasible b x y) (hy : AtY b y) :
    ∃ x', Feasible b x' y ∧ Vertex b x' y ∧ u * x' + v * y ≤ u * x + v * y := by
  unfold Feasible at h
  rcases Int.le_total 0 u with hu | hu
  · refine ⟨max b.lx (b.l - y), ?_, ?_, ?_⟩
    · unfold Feasible; omega
    · by_cases c : b.l - y ≤ b.lx
      · exact Or.inl ⟨Or.inl (by omega), hy⟩
      · exact Or.inr (Or.inr ⟨hy, Or.inl (by omega)⟩)
    · exact Int.add_le_add_right (down u x _ hu (by omega)) _
  · refine ⟨min b.hx (b.s - y), ?_, ?_, ?_⟩
    · unfold Feasible; omega
    · by_cases c : b.hx ≤ b.s - y
      · exact Or.inl ⟨Or.inr (by omega), hy⟩
      · exact Or.inr (Or.inr ⟨hy, Or.inr (by omega)⟩)
    · exact Int.add_le_add_right (up u x _ hu (by omega)) _

/-- Moving `t` from `y` to `x` keeps the sum and changes the score by
`(u - v) * t`. -/
private theorem shift (u v x y t : Int) (h : (u - v) * t ≤ 0) :
    u * (x + t) + v * (y - t) ≤ u * x + v * y := by
  rw [Int.sub_mul] at h
  rw [Int.mul_add, Int.mul_sub]
  omega

theorem pin (b : Box) (u v x y : Int) (h : Feasible b x y) :
    ∃ x' y', Feasible b x' y' ∧ Vertex b x' y' ∧ u * x' + v * y' ≤ u * x + v * y := by
  have hf := h
  unfold Feasible at hf
  -- Move along the line of constant sum until one range ends.
  have step : ∃ x' y', Feasible b x' y' ∧ (AtX b x' ∨ AtY b y') ∧
      u * x' + v * y' ≤ u * x + v * y := by
    rcases Int.le_total v u with huv | huv
    · let t := min (x - b.lx) (b.hy - y)
      have ht : 0 ≤ t := by omega
      refine ⟨x + -t, y - -t, ?_, ?_, ?_⟩
      · unfold Feasible; omega
      · by_cases c : x - b.lx ≤ b.hy - y
        · exact Or.inl (Or.inl (by omega))
        · exact Or.inr (Or.inr (by omega))
      · exact shift u v x y (-t) (Int.mul_nonpos_of_nonneg_of_nonpos (by omega) (by omega))
    · let t := min (b.hx - x) (y - b.ly)
      have ht : 0 ≤ t := by omega
      refine ⟨x + t, y - t, ?_, ?_, ?_⟩
      · unfold Feasible; omega
      · by_cases c : b.hx - x ≤ y - b.ly
        · exact Or.inl (Or.inr (by omega))
        · exact Or.inr (Or.inl (by omega))
      · exact shift u v x y t (Int.mul_nonpos_of_nonpos_of_nonneg (by omega) ht)
  obtain ⟨x1, y1, h1, ha, hs⟩ := step
  rcases ha with hx | hy
  · obtain ⟨y2, h2, hv, hs2⟩ := pin_y b u v x1 y1 h1 hx
    exact ⟨x1, y2, h2, hv, Int.le_trans hs2 hs⟩
  · obtain ⟨x2, h2, hv, hs2⟩ := pin_x b u v x1 y1 h1 hy
    exact ⟨x2, y1, h2, hv, Int.le_trans hs2 hs⟩

end Classify.Pin
