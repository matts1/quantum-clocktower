use rustsat::types::Var;
use std::fmt;
use std::ops::{BitAnd, BitOr, Not};
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_NODE_ID: AtomicU64 = AtomicU64::new(1);

/// A symbolic boolean expression that compiles lazily to SAT clauses.
///
/// Supports standard Rust `&`, `|`, `!` operators with immediate constant folding,
/// so game rules stay readable and never thread a `&mut Solver` through expressions.
#[derive(Clone)]
pub struct Bool(pub(super) BoolRepr);

#[derive(Clone)]
pub(super) enum BoolRepr {
    Const(bool),
    Node(Rc<BoolNode>),
}

pub(super) struct BoolNode {
    pub(super) id: u64,
    pub(super) kind: BoolKind,
}

pub(super) enum BoolKind {
    Var(Var),
    Not(Bool),
    And(Bool, Bool),
    Or(Bool, Bool),
}

impl fmt::Debug for Bool {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.0 {
            BoolRepr::Const(b) => write!(f, "{b}"),
            BoolRepr::Node(n) => match &n.kind {
                BoolKind::Var(v) => write!(f, "v{}", v.idx32()),
                BoolKind::Not(_) => write!(f, "!#{}", n.id),
                BoolKind::And(_, _) => write!(f, "and#{}", n.id),
                BoolKind::Or(_, _) => write!(f, "or#{}", n.id),
            },
        }
    }
}

impl From<bool> for Bool {
    fn from(b: bool) -> Self {
        Self(BoolRepr::Const(b))
    }
}

impl Default for Bool {
    fn default() -> Self {
        Self::FALSE
    }
}

impl Bool {
    pub const TRUE: Self = Self(BoolRepr::Const(true));
    pub const FALSE: Self = Self(BoolRepr::Const(false));

    pub(super) fn var(v: Var) -> Self {
        Self::node(BoolKind::Var(v))
    }

    fn node(kind: BoolKind) -> Self {
        let id = NEXT_NODE_ID.fetch_add(1, Ordering::Relaxed);
        Self(BoolRepr::Node(Rc::new(BoolNode { id, kind })))
    }

    fn id(&self) -> Option<u64> {
        match &self.0 {
            BoolRepr::Const(_) => None,
            BoolRepr::Node(n) => Some(n.id),
        }
    }

    fn is_negation_of(&self, other: &Bool) -> bool {
        let check = |a: &Bool, b: &Bool| match &a.0 {
            BoolRepr::Node(n) => match &n.kind {
                BoolKind::Not(inner) => inner.id().is_some() && inner.id() == b.id(),
                _ => false,
            },
            _ => false,
        };
        check(self, other) || check(other, self)
    }

    /// Returns `Some(b)` if this expression has folded to a constant, or `None` if symbolic.
    pub fn as_const(&self) -> Option<bool> {
        match self.0 {
            BoolRepr::Const(b) => Some(b),
            BoolRepr::Node(_) => None,
        }
    }

    /// Returns `true` iff this expression is statically constant `true`.
    pub fn is_const_true(&self) -> bool {
        self.as_const() == Some(true)
    }

    /// Returns `true` iff this expression is statically constant `false`.
    pub fn is_const_false(&self) -> bool {
        self.as_const() == Some(false)
    }

    /// Returns `true` if `self` and `other` are the exact same constant or DAG node.
    pub fn is_same(&self, other: &Self) -> bool {
        match (&self.0, &other.0) {
            (BoolRepr::Const(a), BoolRepr::Const(b)) => a == b,
            (BoolRepr::Node(a), BoolRepr::Node(b)) => a.id == b.id,
            _ => false,
        }
    }

    /// Disjunction (`|`) of every boolean in `iter`, short-circuiting on `Bool::TRUE`.
    pub fn any(iter: impl IntoIterator<Item = Bool>) -> Bool {
        let mut acc = Bool::FALSE;
        for b in iter {
            acc = acc | b;
            if acc.is_const_true() {
                return Bool::TRUE;
            }
        }
        acc
    }

    /// Logical implication (`self => rhs`, equivalent to `!self | rhs`).
    pub fn implies(&self, rhs: &Bool) -> Bool {
        !self | rhs
    }

    /// Logical biconditional (`self <=> rhs`).
    pub fn iff(&self, rhs: &Bool) -> Bool {
        match (self.as_const(), rhs.as_const()) {
            (Some(true), _) => rhs.clone(),
            (Some(false), _) => !rhs,
            (_, Some(true)) => self.clone(),
            (_, Some(false)) => !self,
            _ if self.id() == rhs.id() => Bool::TRUE,
            _ => (!self | rhs) & (self | !rhs),
        }
    }

    /// Symbolic `if cond { then_val } else { else_val }`.
    pub fn ite(cond: &Bool, then_val: &Bool, else_val: &Bool) -> Bool {
        if let Some(c) = cond.as_const() {
            return if c { then_val.clone() } else { else_val.clone() };
        }
        if then_val.id().is_some() && then_val.id() == else_val.id() {
            return then_val.clone();
        }
        match (then_val.as_const(), else_val.as_const()) {
            (Some(true), Some(true)) => Bool::TRUE,
            (Some(false), Some(false)) => Bool::FALSE,
            (Some(true), Some(false)) => cond.clone(),
            (Some(false), Some(true)) => !cond,
            (Some(true), None) => cond | else_val,
            (Some(false), None) => !cond & else_val,
            (None, Some(true)) => !cond | then_val,
            (None, Some(false)) => cond & then_val,
            (None, None) => (cond & then_val) | (!cond & else_val),
        }
    }
}

impl Not for &Bool {
    type Output = Bool;
    fn not(self) -> Bool {
        match &self.0 {
            BoolRepr::Const(b) => Bool::from(!b),
            BoolRepr::Node(n) => match &n.kind {
                BoolKind::Not(inner) => inner.clone(),
                _ => Bool::node(BoolKind::Not(self.clone())),
            },
        }
    }
}

impl Not for Bool {
    type Output = Bool;
    fn not(self) -> Bool {
        !&self
    }
}

impl BitAnd<&Bool> for &Bool {
    type Output = Bool;
    fn bitand(self, rhs: &Bool) -> Bool {
        match (self.as_const(), rhs.as_const()) {
            (Some(false), _) | (_, Some(false)) => Bool::FALSE,
            (Some(true), _) => rhs.clone(),
            (_, Some(true)) => self.clone(),
            _ if self.id() == rhs.id() => self.clone(),
            _ if self.is_negation_of(rhs) => Bool::FALSE,
            _ => Bool::node(BoolKind::And(self.clone(), rhs.clone())),
        }
    }
}

impl BitOr<&Bool> for &Bool {
    type Output = Bool;
    fn bitor(self, rhs: &Bool) -> Bool {
        match (self.as_const(), rhs.as_const()) {
            (Some(true), _) | (_, Some(true)) => Bool::TRUE,
            (Some(false), _) => rhs.clone(),
            (_, Some(false)) => self.clone(),
            _ if self.id() == rhs.id() => self.clone(),
            _ if self.is_negation_of(rhs) => Bool::TRUE,
            _ => Bool::node(BoolKind::Or(self.clone(), rhs.clone())),
        }
    }
}

macro_rules! forward_binop {
    ($trait:ident, $method:ident) => {
        impl $trait<Bool> for Bool {
            type Output = Bool;
            fn $method(self, rhs: Bool) -> Bool { (&self).$method(&rhs) }
        }
        impl $trait<&Bool> for Bool {
            type Output = Bool;
            fn $method(self, rhs: &Bool) -> Bool { (&self).$method(rhs) }
        }
        impl $trait<Bool> for &Bool {
            type Output = Bool;
            fn $method(self, rhs: Bool) -> Bool { self.$method(&rhs) }
        }
    };
}

forward_binop!(BitAnd, bitand);
forward_binop!(BitOr, bitor);
