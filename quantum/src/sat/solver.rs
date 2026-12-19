use crate::sat::bool_expr::{BoolKind, BoolRepr};
use crate::sat::Bool;
use rustsat::solvers::{Solve, SolveIncremental, SolverResult};
use rustsat::types::{Clause, Lit, TernaryVal, Var};
use rustsat_cadical::CaDiCaL;
use std::collections::HashMap;

/// Incremental CaDiCaL SAT solver backing `Bool` and `Sym<T>`.
pub struct Solver {
    cadical: CaDiCaL<'static, 'static>,
    next_var: u32,
    true_lit: Lit,
    memo: HashMap<u64, Lit>,
    and_gates: HashMap<(Lit, Lit), Lit>,
}

impl Solver {
    /// Creates a new incremental CaDiCaL solver instance.
    pub fn new() -> Self {
        let mut cadical = CaDiCaL::default();
        let true_lit = Var::new(0).pos_lit();
        cadical
            .add_clause(Clause::from_iter([true_lit]))
            .expect("add true_lit");
        Self {
            cadical,
            next_var: 1,
            true_lit,
            memo: HashMap::new(),
            and_gates: HashMap::new(),
        }
    }

    fn alloc_var(&mut self) -> Var {
        let v = Var::new(self.next_var);
        self.next_var += 1;
        v
    }

    /// Allocates a fresh unconstrained symbolic boolean variable.
    pub fn fresh_var(&mut self) -> Bool {
        let v = self.alloc_var();
        Bool::var(v)
    }

    fn add_clause(&mut self, lits: impl IntoIterator<Item = Lit>) {
        self.cadical
            .add_clause(Clause::from_iter(lits))
            .expect("add_clause failed");
    }

    /// Compiles a `Bool` expression into a single SAT literal via memoized Tseitin encoding.
    pub fn lower(&mut self, b: &Bool) -> Lit {
        match &b.0 {
            BoolRepr::Const(true) => self.true_lit,
            BoolRepr::Const(false) => !self.true_lit,
            BoolRepr::Node(n) => {
                if let Some(&lit) = self.memo.get(&n.id) {
                    return lit;
                }
                let lit = match &n.kind {
                    BoolKind::Var(v) => v.pos_lit(),
                    BoolKind::Not(x) => !self.lower(x),
                    BoolKind::And(a, b) => {
                        let (la, lb) = (self.lower(a), self.lower(b));
                        self.lower_and(la, lb)
                    }
                    BoolKind::Or(a, b) => {
                        let (la, lb) = (self.lower(a), self.lower(b));
                        !self.lower_and(!la, !lb)
                    }
                };
                self.memo.insert(n.id, lit);
                lit
            }
        }
    }

    fn lower_and(&mut self, la: Lit, lb: Lit) -> Lit {
        if la == lb {
            return la;
        }
        if la == !lb || la == !self.true_lit || lb == !self.true_lit {
            return !self.true_lit;
        }
        if la == self.true_lit {
            return lb;
        }
        if lb == self.true_lit {
            return la;
        }
        let key = if la < lb { (la, lb) } else { (lb, la) };
        if let Some(&z) = self.and_gates.get(&key) {
            return z;
        }
        let z = self.alloc_var().pos_lit();
        self.add_clause([!z, la]);
        self.add_clause([!z, lb]);
        self.add_clause([z, !la, !lb]);
        self.and_gates.insert(key, z);
        z
    }

    /// Permanently constrains `b` to be true in all satisfying models.
    pub fn assert_true(&mut self, b: &Bool) {
        if b.is_const_true() {
            return;
        }
        if let BoolRepr::Node(n) = &b.0 {
            if let BoolKind::And(a, rhs) = &n.kind {
                self.assert_true(a);
                self.assert_true(rhs);
                return;
            }
        }
        let mut clause = Vec::new();
        self.collect_disjuncts(b, &mut clause);
        self.add_clause(clause);
    }

    fn collect_disjuncts(&mut self, b: &Bool, out: &mut Vec<Lit>) {
        if let BoolRepr::Node(n) = &b.0 {
            if let BoolKind::Or(a, rhs) = &n.kind {
                self.collect_disjuncts(a, out);
                self.collect_disjuncts(rhs, out);
                return;
            }
        }
        out.push(self.lower(b));
    }

    /// Permanently constrains `b` to be false in all satisfying models.
    pub fn assert_false(&mut self, b: &Bool) {
        self.assert_true(&!b);
    }

    /// Asserts that at most one boolean in `bits` is true (pairwise for <= 6, Sinz counter above).
    pub fn assert_at_most_one(&mut self, bits: &[Bool]) {
        let active: Vec<&Bool> = bits.iter().filter(|b| !b.is_const_false()).collect();
        if active.len() <= 1 {
            return;
        }
        let lits: Vec<Lit> = active.into_iter().map(|b| self.lower(b)).collect();
        let n = lits.len();
        if n <= 6 {
            for i in 0..n {
                for j in (i + 1)..n {
                    self.add_clause([!lits[i], !lits[j]]);
                }
            }
        } else {
            // Sinz sequential counter: O(n) clauses, strong unit propagation.
            let s: Vec<Lit> = (0..(n - 1)).map(|_| self.alloc_var().pos_lit()).collect();
            self.add_clause([!lits[0], s[0]]);
            self.add_clause([!lits[n - 1], !s[n - 2]]);
            for i in 1..(n - 1) {
                self.add_clause([!lits[i], s[i]]);
                self.add_clause([!s[i - 1], s[i]]);
                self.add_clause([!lits[i], !s[i - 1]]);
            }
        }
    }

    /// Asserts that exactly one boolean in `bits` is true.
    pub fn assert_exactly_one(&mut self, bits: &[Bool]) {
        self.assert_at_most_one(bits);
        let lits: Vec<Lit> = bits
            .iter()
            .filter(|b| !b.is_const_false())
            .map(|b| self.lower(b))
            .collect();
        self.add_clause(lits);
    }

    /// Solves the current formula, returning `true` iff a satisfying model exists.
    pub fn solve(&mut self) -> bool {
        self.solve_assuming(&[])
    }

    /// Solves the current formula under temporary `assumptions` without adding them permanently.
    pub fn solve_assuming(&mut self, assumptions: &[&Bool]) -> bool {
        let mut lits = Vec::with_capacity(assumptions.len());
        for &b in assumptions {
            if b.is_const_false() {
                return false;
            }
            if !b.is_const_true() {
                lits.push(self.lower(b));
            }
        }
        let res = if lits.is_empty() {
            self.cadical.solve()
        } else {
            self.cadical.solve_assumps(&lits)
        };
        matches!(res.expect("CaDiCaL solve error"), SolverResult::Sat)
    }

    /// Evaluates a `Bool` in the model from the most recent SAT call.
    pub fn eval(&self, b: &Bool) -> bool {
        let mut cache = HashMap::new();
        self.eval_cached(b, &mut cache)
    }

    fn eval_cached(&self, b: &Bool, cache: &mut HashMap<u64, bool>) -> bool {
        match &b.0 {
            BoolRepr::Const(val) => *val,
            BoolRepr::Node(n) => {
                if let Some(&val) = cache.get(&n.id) {
                    return val;
                }
                if let Some(&lit) = self.memo.get(&n.id) {
                    let val = matches!(self.cadical.lit_val(lit), Ok(TernaryVal::True));
                    cache.insert(n.id, val);
                    return val;
                }
                let val = match &n.kind {
                    BoolKind::Var(v) => {
                        matches!(self.cadical.lit_val(v.pos_lit()), Ok(TernaryVal::True))
                    }
                    BoolKind::Not(x) => !self.eval_cached(x, cache),
                    BoolKind::And(a, rhs) => {
                        self.eval_cached(a, cache) && self.eval_cached(rhs, cache)
                    }
                    BoolKind::Or(a, rhs) => {
                        self.eval_cached(a, cache) || self.eval_cached(rhs, cache)
                    }
                };
                cache.insert(n.id, val);
                val
            }
        }
    }
}

impl Default for Solver {
    fn default() -> Self {
        Self::new()
    }
}
