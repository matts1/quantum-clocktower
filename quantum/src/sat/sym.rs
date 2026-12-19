use crate::sat::{Bool, Solver};

/// A typed symbolic value over a finite set of possible values `T`.
///
/// Internally represented as `(value, condition)` pairs (one-hot in SAT),
/// completely hiding bit indices from the rest of the codebase.
#[derive(Clone, Debug)]
pub struct Sym<T: Copy + Eq> {
    choices: Vec<(T, Bool)>,
}

impl<T: Copy + Eq> Sym<T> {
    /// Returns a `Sym` with no active values in any world.
    pub fn empty() -> Self {
        Self {
            choices: Vec::new(),
        }
    }

    /// Returns a `Sym` that always holds the constant value `val`.
    pub fn constant(val: T) -> Self {
        Self {
            choices: vec![(val, Bool::TRUE)],
        }
    }

    /// Returns `true` if this `Sym` has no remaining possible values.
    pub fn is_empty(&self) -> bool {
        self.choices.is_empty()
    }

    /// True in worlds where this `Sym` holds some value.
    pub fn is_some(&self) -> Bool {
        self.matches(|_| true)
    }

    /// Builds a `Sym` from `(value, condition)` pairs, dropping `Bool::FALSE` entries
    /// and combining duplicate values with `|`.
    pub fn from_choices(raw: Vec<(T, Bool)>) -> Self {
        let mut choices: Vec<(T, Bool)> = Vec::with_capacity(raw.len());
        for (val, cond) in raw {
            if cond.is_const_false() {
                continue;
            }
            if let Some((_, existing)) = choices.iter_mut().find(|(v, _)| *v == val) {
                *existing = existing.clone() | cond;
            } else {
                choices.push((val, cond));
            }
        }
        Self { choices }
    }

    /// Allocates a fresh symbolic choice that must take exactly one value from `domain`.
    pub fn fresh(solver: &mut Solver, domain: &[T]) -> Self {
        let vars: Vec<Bool> = (0..domain.len()).map(|_| solver.fresh_var()).collect();
        solver.assert_exactly_one(&vars);
        let choices = domain.iter().copied().zip(vars).collect();
        Self { choices }
    }

    /// Allocates a symbolic choice that takes a value from `domain` iff `active` is true,
    /// and takes no value otherwise.
    pub fn fresh_optional(solver: &mut Solver, domain: &[T], active: &Bool) -> Self {
        if active.is_const_false() {
            return Self::empty();
        }
        let vars: Vec<Bool> = (0..domain.len()).map(|_| solver.fresh_var()).collect();
        solver.assert_at_most_one(&vars);
        let any_chosen = Bool::any(vars.iter().cloned());
        solver.assert_true(&active.iff(&any_chosen));
        let choices = domain.iter().copied().zip(vars).collect();
        Self { choices }
    }

    /// True when this symbolic value equals `val`.
    pub fn is(&self, val: T) -> Bool {
        self.choices
            .iter()
            .find(|(v, _)| *v == val)
            .map(|(_, b)| b.clone())
            .unwrap_or(Bool::FALSE)
    }

    /// True when the concrete value satisfies a plain Rust predicate `pred`.
    pub fn matches(&self, pred: impl Fn(T) -> bool) -> Bool {
        Bool::any(
            self.choices
                .iter()
                .filter(|(v, _)| pred(*v))
                .map(|(_, b)| b.clone()),
        )
    }

    /// True when the concrete value satisfies a symbolic predicate `pred`.
    pub fn satisfies(&self, pred: impl Fn(T) -> Bool) -> Bool {
        Bool::any(self.choices.iter().map(|(v, b)| b & pred(*v)))
    }

    /// Symbolic equality between two `Sym<T>` values.
    pub fn eq_sym(&self, other: &Self) -> Bool {
        self.satisfies(|v| other.is(v))
    }

    /// Transforms every possible value in this `Sym` with `f`, preserving conditions.
    pub fn map<U: Copy + Eq>(&self, f: impl Fn(T) -> U) -> Sym<U> {
        Sym::from_choices(
            self.choices
                .iter()
                .map(|(v, b)| (f(*v), b.clone()))
                .collect(),
        )
    }

    /// Maps each possible value in this `Sym` to a `Sym<U>` and merges the resulting choices.
    pub fn flat_map<U: Copy + Eq>(&self, f: impl Fn(T) -> Sym<U>) -> Sym<U> {
        let mut choices = Vec::new();
        for (v, b) in &self.choices {
            let inner = f(*v);
            for (u, c) in inner.choices {
                choices.push((u, b & c));
            }
        }
        Sym::from_choices(choices)
    }

    /// Restricts every choice so it is only active in worlds where `cond` holds.
    pub fn only_when(&self, cond: &Bool) -> Self {
        Self::from_choices(
            self.choices
                .iter()
                .map(|(v, b)| (*v, b & cond))
                .collect(),
        )
    }

    /// Symbolic `if cond { then_val } else { else_val }`.
    pub fn ite(cond: &Bool, then_val: &Self, else_val: &Self) -> Self {
        if let Some(c) = cond.as_const() {
            return if c { then_val.clone() } else { else_val.clone() };
        }
        let mut keys: Vec<T> = then_val.choices.iter().map(|(v, _)| *v).collect();
        for &(v, _) in &else_val.choices {
            if !keys.contains(&v) {
                keys.push(v);
            }
        }
        let choices = keys
            .into_iter()
            .map(|v| (v, Bool::ite(cond, &then_val.is(v), &else_val.is(v))))
            .collect();
        Self::from_choices(choices)
    }

    /// Evaluates this `Sym` in the model from the most recent SAT call, returning `None` if unset.
    pub fn eval(&self, solver: &Solver) -> Option<T> {
        self.choices
            .iter()
            .find(|(_, b)| solver.eval(b))
            .map(|(v, _)| *v)
    }

    /// Iterates over every value currently represented in this `Sym`.
    pub fn values(&self) -> impl Iterator<Item = T> + '_ {
        self.choices.iter().map(|(v, _)| *v)
    }

    /// Prunes values proven impossible while preserving each remaining choice's condition.
    pub fn retain(&mut self, mut keep: impl FnMut(T) -> bool) {
        self.choices.retain(|(v, _)| keep(*v));
    }
}

impl<T: Copy + Eq> Default for Sym<T> {
    fn default() -> Self {
        Self::empty()
    }
}

impl Sym<usize> {
    /// Counts how many booleans in `bits` are true, returning a symbolic `usize`.
    pub fn count(bits: &[Bool]) -> Self {
        let mut dp = vec![Bool::TRUE];
        for b in bits {
            if b.is_const_false() {
                continue;
            }
            if b.is_const_true() {
                dp.insert(0, Bool::FALSE);
                continue;
            }
            let mut next = vec![Bool::FALSE; dp.len() + 1];
            for (k, prev) in dp.iter().enumerate() {
                next[k] = &next[k] | (prev & !b);
                next[k + 1] = &next[k + 1] | (prev & b);
            }
            dp = next;
        }
        Self::from_choices(dp.into_iter().enumerate().collect())
    }
}
