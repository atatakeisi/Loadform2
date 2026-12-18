import Std

namespace Loadform

structure Footprint where
  x : Int
  y : Int
  w : Int
  d : Int

def inside (a : Footprint) (w d : Int) : Prop :=
  0 ≤ a.x ∧ 0 ≤ a.y ∧ a.x + a.w ≤ w ∧ a.y + a.d ≤ d

def overlaps (a b : Footprint) : Prop :=
  max a.x b.x < min (a.x+a.w) (b.x+b.w) ∧
  max a.y b.y < min (a.y+a.d) (b.y+b.d)

def separation (a b : Footprint) : Int :=
  max (max (max (a.x-(b.x+b.w)) (b.x-(a.x+a.w)))
    (a.y-(b.y+b.d))) (b.y-(a.y+a.d))

theorem overlap_symm (a b : Footprint) : overlaps a b ↔ overlaps b a := by
  unfold overlaps
  omega

theorem clearance_exact (a b : Footprint)
    (ha : 0 < a.w ∧ 0 < a.d) (hb : 0 < b.w ∧ 0 < b.d) :
    ¬overlaps a b ↔ 0 ≤ separation a b := by
  unfold overlaps separation
  omega

theorem clearance_safe (a b : Footprint) (gap : Int)
    (hg : 0 ≤ gap) (h : gap ≤ separation a b) : ¬overlaps a b := by
  unfold overlaps
  unfold separation at h
  omega

def quarter (a : Footprint) (d : Int) : Footprint :=
  ⟨d-a.y-a.d, a.x, a.d, a.w⟩

theorem rotation_inside (a : Footprint) (w d : Int) :
    inside (quarter a d) d w ↔ inside a w d := by
  simp only [inside, quarter]
  omega

theorem rotation_four (a : Footprint) (w d : Int) :
    quarter (quarter (quarter (quarter a d) w) d) w = a := by
  cases a
  simp [quarter]
  <;> omega

theorem capacity (extra limit : Int) (loads : List Int)
    (positive : ∀ g ∈ loads, 0 ≤ g)
    (ok : extra + loads.sum ≤ limit) (n : Nat) :
    extra + (loads.take n).sum ≤ limit := by
  induction loads generalizing n extra with
  | nil => simpa using ok
  | cons g gs ih =>
    simp only [List.sum_cons] at ok
    simp at positive
    cases n with
    | zero =>
      have rest : 0 ≤ gs.sum := by
        have aux : ∀ l : List Int, (∀ x ∈ l, 0 ≤ x) → 0 ≤ l.sum := by
          intro l
          induction l with
          | nil => simp
          | cons x xs h =>
            simp only [List.sum_cons, List.forall_mem_cons]
            intro hx
            have := h hx.2
            omega
        exact aux gs positive.2
      simp
      omega
    | succ n =>
      simp only [List.take_succ_cons, List.sum_cons]
      have := ih (extra+g) positive.2 (by omega) n
      omega

theorem left_depth (w x width : Int) :
    (0 ≤ x ∧ x + width ≤ w) ↔
    (0 ≤ w - x - width ∧ (w - x - width) + width ≤ w) := by
  omega

theorem grip_quarter (x y w d : Int)
    (hx : 0 ≤ x ∧ x ≤ w) (hy : 0 ≤ y ∧ y ≤ d) :
    0 ≤ d - y ∧ d - y ≤ d ∧ 0 ≤ x ∧ x ≤ w := by
  omega

-- Strict precedence along a nonempty chain precludes returning to its start.
inductive Chain {α : Type} (edge : α → α → Prop) : α → α → Prop
  | single {a b} : edge a b → Chain edge a b
  | extend {a b c} : Chain edge a b → edge b c → Chain edge a c

theorem ordered_acyclic {α : Type} (edge : α → α → Prop) (pos : α → Nat)
    (respects : ∀ a b, edge a b → pos a < pos b) (v : α) :
    ¬ Chain edge v v := by
  have ordered : ∀ {a b}, Chain edge a b → pos a < pos b := by
    intro a b path
    induction path with
    | single h => exact respects _ _ h
    | extend _ h ih => exact Nat.lt_trans ih (respects _ _ h)
  exact fun loop => Nat.lt_irrefl _ (ordered loop)

end Loadform

namespace Loadform

-- The whole straight rear-entry path is within the swept rectangle,
-- clipped to the truck bed. No claim is made outside the bed.
theorem rear_sweep (x y w d bed gap step px py : Int)
    (hg : 0 ≤ gap) (hs : 0 ≤ step)
    (hx : x ≤ px ∧ px < x+w) (hy : y+step ≤ py ∧ py < y+step+d)
    (inBed : py < bed) :
    (x-gap ≤ px ∧ px < x+w+gap) ∧ (y ≤ py ∧ py < bed) := by
  omega

-- Integer arithmetic envelope for sums used by the checker.
theorem mass_limit (loads : List Int) (extra : Int)
    (count : loads.length ≤ 300)
    (bounds : ∀ x ∈ loads, 0 ≤ x ∧ x ≤ 1000000000)
    (he : 0 ≤ extra ∧ extra ≤ 1000000000) :
    0 ≤ extra + loads.sum ∧ extra + loads.sum ≤ 301000000000 := by
  have bound : ∀ xs : List Int, (∀ x ∈ xs, 0 ≤ x ∧ x ≤ 1000000000) →
      0 ≤ xs.sum ∧ xs.sum ≤ (xs.length : Int) * 1000000000 := by
    intro xs
    induction xs with
    | nil => simp
    | cons x xs ih =>
      simp only [List.forall_mem_cons, List.length_cons, List.sum_cons]
      intro h
      have := ih h.2
      omega
  have := bound loads bounds
  omega

-- Test vectors near contact, clearance and container boundaries.
def cases : IO Unit := do
  let a : Footprint := ⟨0, 0, 100, 150⟩
  for x in ([-1, 0, 99, 100, 101, 109, 110, 111] : List Int) do
    for y in ([-1, 0, 149, 150, 151, 159, 160, 161] : List Int) do
      for gap in ([0, 1, 10] : List Int) do
        let b : Footprint := ⟨x, y, 100, 150⟩
        let hit := @decide (overlaps a b) (by unfold overlaps; infer_instance)
        let collision := if hit then "OVERLAP" else if separation a b < gap then "SPACING" else "CLEAR"
        let out := @decide (¬inside b 200 300) (by unfold inside; infer_instance)
        IO.println s!"{x},{y},{gap},{collision},{out}"

end Loadform

def main : IO Unit := Loadform.cases
