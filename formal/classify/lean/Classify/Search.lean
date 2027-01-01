/-!
# Searching concentration ranges: at most one free ingredient per slope class

Model of the reduction behind `acute_pair` in `crates/chemilva-classify/src/engine.rs`.

The acute toxicity category of a mixture is decided by inequalities that are
linear in the concentrations once the region is fixed (the unknown share is at
most 10 %, or above). The ingredients fall into at most two *slope classes*:
how a unit of concentration changes the unknown share is the same within a class.
Moving concentration between two ingredients of one class changes neither the
sum of the concentrations nor the unknown share, and changes any linear score
by the difference of the two weights.

`reduce` proves what that gives, for any number of ingredients and any integer
weights: a composition inside the ranges can be replaced by one with the same
sum, no larger score, and at most one ingredient strictly inside its range.
`reduce_ge` is the same for a score that does not become smaller. So the extremes
of a linear score are met where all ingredients of a class but one sit at an end
of their range, which is why the engine tries only such compositions.

This is a statement about the model. It does **not** prove that the candidate
compositions the engine builds (corners, edges meeting the 100 % plane or the
10 % plane, faces meeting both) are all that are needed after this step (see
`Pin.lean` for that), nor that the Rust code builds them as intended.
-/

namespace Classify

/-- An ingredient: its range `[lo, hi]`, the weight `w` of the linear score and
its concentration `x`, in integer units. -/
structure Pt where
  lo : Int
  hi : Int
  w : Int
  x : Int

def Pt.ok (p : Pt) : Prop := p.lo ≤ p.x ∧ p.x ≤ p.hi

/-- Strictly inside the range: not at an end. -/
def Pt.inner (p : Pt) : Bool := decide (p.lo < p.x ∧ p.x < p.hi)

def tot : List Pt → Int
  | [] => 0
  | p :: l => p.x + tot l

def score : List Pt → Int
  | [] => 0
  | p :: l => p.w * p.x + score l

def nInner : List Pt → Nat
  | [] => 0
  | p :: l => (if p.inner then 1 else 0) + nInner l

def AllOk : List Pt → Prop
  | [] => True
  | p :: l => p.ok ∧ AllOk l

/-- Same ingredients, other concentrations. -/
def Same (p q : Pt) : Prop := p.lo = q.lo ∧ p.hi = q.hi ∧ p.w = q.w

def SameList : List Pt → List Pt → Prop
  | [], [] => True
  | p :: l, q :: m => Same p q ∧ SameList l m
  | _, _ => False

theorem SameList.length_eq : ∀ {l m : List Pt}, SameList l m → l.length = m.length
  | [], [], _ => rfl
  | _ :: l, _ :: m, h => by simp [SameList.length_eq (l := l) (m := m) h.2]
  | [], _ :: _, h => by simp [SameList] at h
  | _ :: _, [], h => by simp [SameList] at h

theorem Same.refl (p : Pt) : Same p p := ⟨rfl, rfl, rfl⟩

private theorem step_le (a b w1 w2 d : Int) (hd : 0 ≤ d) (hw : w2 ≤ w1) :
    w1 * (a - d) + w2 * (b + d) ≤ w1 * a + w2 * b := by
  have h : d * (w2 - w1) ≤ 0 := Int.mul_nonpos_of_nonneg_of_nonpos hd (by omega)
  have e : w1 * (a - d) + w2 * (b + d) = w1 * a + w2 * b + d * (w2 - w1) := by
    simp only [Int.mul_sub, Int.mul_add, Int.mul_comm d w1, Int.mul_comm d w2]
    omega
  omega

/-- Two ingredients strictly inside their ranges: concentration can be moved
from one to the other, keeping their sum and not raising the score, until one of
them is at an end of its range. -/
theorem exchange (p q : Pt) (hp : p.ok) (hq : q.ok) (ip : p.inner = true) (iq : q.inner = true) :
    ∃ p' q' : Pt, Same p p' ∧ Same q q' ∧ p'.ok ∧ q'.ok ∧ p'.x + q'.x = p.x + q.x ∧
      p'.w * p'.x + q'.w * q'.x ≤ p.w * p.x + q.w * q.x ∧ ¬ (p'.inner = true ∧ q'.inner = true) := by
  simp [Pt.inner] at ip iq
  obtain ⟨⟨pl, ph, pw, px⟩, rfl⟩ : ∃ r : Pt, r = p := ⟨p, rfl⟩
  obtain ⟨⟨ql, qh, qw, qx⟩, rfl⟩ : ∃ r : Pt, r = q := ⟨q, rfl⟩
  simp only [Pt.ok] at hp hq ip iq ⊢
  by_cases hw : qw ≤ pw
  · -- move d from p to q: the score changes by d * (qw - pw) ≤ 0
    by_cases hd : px - pl ≤ qh - qx
    · refine ⟨⟨pl, ph, pw, pl⟩, ⟨ql, qh, qw, qx + (px - pl)⟩, ⟨rfl, rfl, rfl⟩, ⟨rfl, rfl, rfl⟩, ?_, ?_, by simp only; omega, ?_, ?_⟩
      · simp only; omega
      · simp only; omega
      · have := step_le (px) qx pw qw (px - pl) (by omega) hw
        simp only
        have e : pw * pl + qw * (qx + (px - pl)) = pw * (px - (px - pl)) + qw * (qx + (px - pl)) := by
          have : px - (px - pl) = pl := by omega
          rw [this]
        omega
      · simp [Pt.inner]
    · refine ⟨⟨pl, ph, pw, px - (qh - qx)⟩, ⟨ql, qh, qw, qh⟩, ⟨rfl, rfl, rfl⟩, ⟨rfl, rfl, rfl⟩, by simp only; omega, by simp only; omega, by simp only; omega, ?_, ?_⟩
      · have := step_le px qx pw qw (qh - qx) (by omega) hw
        simp only
        have e : qx + (qh - qx) = qh := by omega
        rw [e] at this
        exact this
      · simp [Pt.inner]
  · -- move d from q to p: the score changes by d * (pw - qw) < 0
    have hw' : pw ≤ qw := by omega
    by_cases hd : qx - ql ≤ ph - px
    · refine ⟨⟨pl, ph, pw, px + (qx - ql)⟩, ⟨ql, qh, qw, ql⟩, ⟨rfl, rfl, rfl⟩, ⟨rfl, rfl, rfl⟩, by simp only; omega, by simp only; omega, by simp only; omega, ?_, ?_⟩
      · have := step_le qx px qw pw (qx - ql) (by omega) hw'
        simp only
        have e : qx - (qx - ql) = ql := by omega
        rw [e] at this
        omega
      · simp [Pt.inner]
    · refine ⟨⟨pl, ph, pw, ph⟩, ⟨ql, qh, qw, qx - (ph - px)⟩, ⟨rfl, rfl, rfl⟩, ⟨rfl, rfl, rfl⟩, by simp only; omega, by simp only; omega, by simp only; omega, ?_, ?_⟩
      · have := step_le qx px qw pw (ph - px) (by omega) hw'
        simp only
        have e : px + (ph - px) = ph := by omega
        rw [e] at this
        omega
      · simp [Pt.inner]


theorem same_trans {p q r : Pt} (h : Same p q) (h' : Same q r) : Same p r :=
  ⟨h.1.trans h'.1, h.2.1.trans h'.2.1, h.2.2.trans h'.2.2⟩

theorem sameList_trans : ∀ {a b c : List Pt}, SameList a b → SameList b c → SameList a c
  | [], [], [], _, _ => trivial
  | p :: a, q :: b, r :: c, h, h' => ⟨same_trans h.1 h'.1, sameList_trans h.2 h'.2⟩
  | [], _ :: _, _, h, _ => by simp [SameList] at h
  | _ :: _, [], _, h, _ => by simp [SameList] at h
  | _ :: _, _ :: _, [], _, h' => by simp [SameList] at h'
  | [], [], _ :: _, _, h' => by simp [SameList] at h'

theorem Same.symm {p q : Pt} (h : Same p q) : Same q p := ⟨h.1.symm, h.2.1.symm, h.2.2.symm⟩

theorem SameList.refl : ∀ l : List Pt, SameList l l
  | [] => trivial
  | p :: l => ⟨Same.refl p, SameList.refl l⟩

/-- A composition with one ingredient strictly inside its range: a further
ingredient strictly inside can be moved against it, and the result still has at
most one such ingredient. -/
theorem join : ∀ (t : List Pt), AllOk t → nInner t ≤ 1 → ∀ p : Pt, p.ok → p.inner = true →
    ∃ p' : Pt, ∃ t' : List Pt, SameList (p' :: t') (p :: t) ∧ AllOk (p' :: t') ∧
      tot (p' :: t') = tot (p :: t) ∧ score (p' :: t') ≤ score (p :: t) ∧ nInner (p' :: t') ≤ 1
  | [], _, _, p, hp, ip => by
      refine ⟨p, [], ⟨Same.refl p, trivial⟩, ⟨hp, trivial⟩, rfl, Int.le_refl _, ?_⟩
      simp [nInner, ip]
  | r :: t, hok, hn, p, hp, ip => by
      obtain ⟨hr, ht⟩ := hok
      by_cases ir : r.inner = true
      · -- two ingredients strictly inside: exchange; the rest has none
        have h0 : nInner t = 0 := by simp [nInner, ir] at hn; omega
        obtain ⟨p', r', hs1, hs2, hp', hr', hsum, hsc, hni⟩ := exchange p r hp hr ip ir
        refine ⟨p', r' :: t, ⟨hs1.symm, hs2.symm, SameList.refl t⟩, ⟨hp', hr', ht⟩, ?_, ?_, ?_⟩
        · simp only [tot]; omega
        · simp only [score]; omega
        · simp only [nInner, h0]
          by_cases a : p'.inner = true <;> by_cases b : r'.inner = true
          · exact absurd ⟨a, b⟩ hni
          all_goals simp [a, b]
      · have hn' : nInner t ≤ 1 := by simp [nInner, ir] at hn; omega
        obtain ⟨p', t', hs, ho, htot, hsc, hni⟩ := join t ht hn' p hp ip
        refine ⟨p', r :: t', ⟨hs.1, Same.refl r, hs.2⟩, ⟨ho.1, hr, ho.2⟩, ?_, ?_, ?_⟩
        · simp only [tot] at htot ⊢; omega
        · simp only [score] at hsc ⊢; omega
        · simp only [nInner] at hni ⊢; simp [ir]; omega

/-- Any composition inside the ranges can be replaced by one with the same
sum, a score that is not larger and at most one ingredient strictly inside
its range. -/
theorem reduce : ∀ l : List Pt, AllOk l →
    ∃ l' : List Pt, SameList l' l ∧ AllOk l' ∧ tot l' = tot l ∧ score l' ≤ score l ∧ nInner l' ≤ 1
  | [], _ => ⟨[], trivial, trivial, rfl, Int.le_refl _, by simp [nInner]⟩
  | p :: l, ⟨hp, hl⟩ => by
      obtain ⟨l', hs, ho, htot, hsc, hni⟩ := reduce l hl
      by_cases ip : p.inner = true
      · obtain ⟨p', t', hs', ho', htot', hsc', hni'⟩ := join l' ho hni p hp ip
        refine ⟨p' :: t', ⟨hs'.1, ?_⟩, ho', ?_, ?_, hni'⟩
        · -- the tails agree with `l` because both are the shape of `l'`
          exact sameList_trans hs'.2 hs
        · simp only [tot] at htot htot' ⊢; omega
        · simp only [score] at hsc hsc' ⊢; omega
      · refine ⟨p :: l', ⟨Same.refl p, hs⟩, ⟨hp, ho⟩, ?_, ?_, ?_⟩
        · simp only [tot]; omega
        · simp only [score]; omega
        · simp [nInner, ip]; exact hni

/-! ### The other direction: a score that does not become smaller -/

/-- The same ingredients with the sign of every weight changed. -/
def negW (l : List Pt) : List Pt := l.map fun p => { p with w := -p.w }

theorem negW_nil : negW [] = [] := rfl
theorem negW_cons (p : Pt) (l : List Pt) : negW (p :: l) = { p with w := -p.w } :: negW l := rfl

theorem tot_negW : ∀ l : List Pt, tot (negW l) = tot l
  | [] => rfl
  | p :: l => by rw [negW_cons]; simp only [tot]; rw [tot_negW l]

theorem score_negW : ∀ l : List Pt, score (negW l) = - score l
  | [] => rfl
  | p :: l => by
      rw [negW_cons]; simp only [score]; rw [score_negW l]
      simp [Int.neg_mul, Int.neg_add]

theorem nInner_negW : ∀ l : List Pt, nInner (negW l) = nInner l
  | [] => rfl
  | p :: l => by
      rw [negW_cons]; simp only [nInner]; rw [nInner_negW l]; rfl

theorem allOk_negW : ∀ l : List Pt, AllOk l → AllOk (negW l)
  | [], _ => trivial
  | p :: l, ⟨hp, hl⟩ => by rw [negW_cons]; exact ⟨hp, allOk_negW l hl⟩

theorem sameList_negW : ∀ {a b : List Pt}, SameList a b → SameList (negW a) (negW b)
  | [], [], _ => trivial
  | p :: a, q :: b, h => by
      rw [negW_cons, negW_cons]
      exact ⟨⟨h.1.1, h.1.2.1, by simp [h.1.2.2]⟩, sameList_negW h.2⟩
  | [], _ :: _, h => by simp [SameList] at h
  | _ :: _, [], h => by simp [SameList] at h

theorem negW_negW : ∀ l : List Pt, negW (negW l) = l
  | [] => rfl
  | p :: l => by rw [negW_cons, negW_cons, negW_negW l]; simp

/-- As `reduce`, for a score that does not become smaller. -/
theorem reduce_ge (l : List Pt) (h : AllOk l) :
    ∃ l' : List Pt, SameList l' l ∧ AllOk l' ∧ tot l' = tot l ∧ score l ≤ score l' ∧ nInner l' ≤ 1 := by
  obtain ⟨m, hs, ho, ht, hsc, hn⟩ := reduce (negW l) (allOk_negW l h)
  refine ⟨negW m, ?_, allOk_negW m ho, ?_, ?_, ?_⟩
  · have := sameList_negW hs
    rw [negW_negW] at this
    exact this
  · rw [tot_negW, ht, tot_negW]
  · rw [score_negW]; rw [score_negW] at hsc; omega
  · rw [nInner_negW]; exact hn

/-! ### Two slope classes

Ingredients are of two kinds: those whose concentration moves the unknown share
by `sa` per unit, and those that move it by `sb`. The sum of the concentrations
is `tot a + tot b`; the unknown share is `c + sa * tot a + sb * tot b`. -/

/-- A composition inside the ranges can be replaced by one with the same sum
of concentrations and the same unknown share (so in the same region of the
formula), a linear score that is not larger, and at most one ingredient of each
class strictly inside its range. -/
theorem search_reduction (sa sb c : Int) (a b : List Pt) (ha : AllOk a) (hb : AllOk b) :
    ∃ a' b' : List Pt, SameList a' a ∧ SameList b' b ∧ AllOk a' ∧ AllOk b' ∧
      tot a' + tot b' = tot a + tot b ∧
      c + sa * tot a' + sb * tot b' = c + sa * tot a + sb * tot b ∧
      score a' + score b' ≤ score a + score b ∧ nInner a' ≤ 1 ∧ nInner b' ≤ 1 := by
  obtain ⟨a', sa', oa, ta, sca, na⟩ := reduce a ha
  obtain ⟨b', sb', ob, tb, scb, nb⟩ := reduce b hb
  refine ⟨a', b', sa', sb', oa, ob, ?_, ?_, ?_, na, nb⟩
  · omega
  · rw [ta, tb]
  · omega

/-- The same for a score that does not become smaller (the least severe end). -/
theorem search_reduction_ge (sa sb c : Int) (a b : List Pt) (ha : AllOk a) (hb : AllOk b) :
    ∃ a' b' : List Pt, SameList a' a ∧ SameList b' b ∧ AllOk a' ∧ AllOk b' ∧
      tot a' + tot b' = tot a + tot b ∧
      c + sa * tot a' + sb * tot b' = c + sa * tot a + sb * tot b ∧
      score a + score b ≤ score a' + score b' ∧ nInner a' ≤ 1 ∧ nInner b' ≤ 1 := by
  obtain ⟨a', sa', oa, ta, sca, na⟩ := reduce_ge a ha
  obtain ⟨b', sb', ob, tb, scb, nb⟩ := reduce_ge b hb
  refine ⟨a', b', sa', sb', oa, ob, ?_, ?_, ?_, na, nb⟩
  · omega
  · rw [ta, tb]
  · omega

end Classify
