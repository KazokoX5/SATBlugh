
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Lit(i32);

impl Lit{

    pub fn new(n:i32) -> Lit{
        assert_ne!(n, 0);
        assert_ne!(n, i32::MIN);
        Lit(n)
    }

    pub fn lit(&self)-> i32 { self.0 }

    pub fn var(&self)-> u32{ self.0.unsigned_abs()}

    pub fn flip(&mut self){self.0 *= -1;}

    pub fn pos(&self) -> bool{ self.0 > 0 }
}


impl std::ops::Not for Lit {
    type Output = Lit;
    fn not(self) -> Lit {
        Lit(-self.0)
    }
}




use std::collections::HashMap;

// ---------- ids ----------

/// bit 0? = negated, bits 1.. = index into the arena.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct FormulaId(u32);

impl FormulaId {
    pub const FALSE: FormulaId = FormulaId(0);
    pub const TRUE: FormulaId = FormulaId(1);

    fn node(self) -> usize { (self.0 >> 1) as usize }
    fn is_neg(self) -> bool { self.0 & 1 == 1 }
    fn pos(self) -> FormulaId { FormulaId(self.0 & !1) }
}

impl std::ops::Not for FormulaId {
    type Output = FormulaId;
    fn not(self) -> FormulaId { FormulaId(self.0 ^ 1) }
}


#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Formula {
    False,
    Var(u32),                   //the pos var
    And(Vec<FormulaId>),        //sorted, deduped, len >= 2, no constants
    Iff(FormulaId, FormulaId),  //first < second
}

impl Formula {
    fn children(&self) -> Vec<FormulaId> {
        match self {
            Formula::False | Formula::Var(_) => vec![],
            Formula::And(v) => v.clone(),
            Formula::Iff(a, b) => vec![*a, *b],
        }
    }
}



pub struct Arena {
    formulas: Vec<Formula>,
    index: HashMap<Formula, FormulaId>,
}

impl Arena {
    pub fn new() -> Self {
        let mut a = Arena { formulas: Vec::new(), index: HashMap::new() };
        let id = a.intern(Formula::False);
        debug_assert_eq!(id, FormulaId::FALSE);
        a
    }


    fn intern(&mut self, f: Formula) -> FormulaId {
        if let Some(&id) = self.index.get(&f) {
            return id;
        }
        let idx = self.formulas.len();
        let raw = idx.checked_mul(2).and_then(|x| u32::try_from(x).ok()).expect("arena full(How???)");
        let id = FormulaId(raw);
        self.formulas.push(f.clone());
        self.index.insert(f, id);
        id
    }

    //the thing WITHOUT negation
    pub fn get(&self, id: FormulaId) -> &Formula {
        &self.formulas[id.node()]
    }

    pub fn var(&mut self, l: Lit) -> FormulaId {
        let id = self.intern(Formula::Var(l.var()));
        if l.pos() { id } else { !id }
    }

    pub fn and_all(&mut self, ids: impl IntoIterator<Item = FormulaId>) -> FormulaId {
        let mut kids = Vec::new();
        for id in ids {
            if id == FormulaId::TRUE { continue; }
            if id == FormulaId::FALSE { return FormulaId::FALSE; }
            match self.get(id) {
                Formula::And(v) if !id.is_neg() => kids.extend_from_slice(v),
                _ => kids.push(id),
            }
        }
        kids.sort_unstable();
        kids.dedup();

        //x and !x should be adjacent after sorting so
        if kids.windows(2).any(|w| w[0].pos() == w[1].pos()) {
            return FormulaId::FALSE;
        }

        match kids.as_slice() {
            [] => FormulaId::TRUE,
            [x] => *x,
            _ => self.intern(Formula::And(kids)),
        }
    }

    pub fn or_all(&mut self, ids: impl IntoIterator<Item = FormulaId>) -> FormulaId {
        let negs: Vec<FormulaId> = ids.into_iter().map(|i| !i).collect();
        !self.and_all(negs)
    }

    pub fn and(&mut self, a: FormulaId, b: FormulaId) -> FormulaId { self.and_all([a, b]) }
    pub fn or(&mut self, a: FormulaId, b: FormulaId) -> FormulaId { self.or_all([a, b]) }
    pub fn implies(&mut self, a: FormulaId, b: FormulaId) -> FormulaId { self.or(!a, b) }

    pub fn iff(&mut self, a: FormulaId, b: FormulaId) -> FormulaId {
        if a == FormulaId::TRUE { return b; }
        if b == FormulaId::TRUE { return a; }
        if a == FormulaId::FALSE { return !b; }
        if b == FormulaId::FALSE { return !a; }

        let flip = a.is_neg() != b.is_neg();      //(!a <-> b) = !(a <-> b)
        let (x, y) = (a.pos(), b.pos());
        if x == y {
            return if flip { FormulaId::FALSE } else { FormulaId::TRUE };
        }
        let (lo, hi) = if x < y { (x, y) } else { (y, x) };//ordering yay
        let node = self.intern(Formula::Iff(lo, hi));
        if flip { !node } else { node }
    }

    pub fn xor(&mut self, a: FormulaId, b: FormulaId) -> FormulaId {
        !self.iff(a, b)
    }

    ///THIS IS BRUTE FORCE JUST TO GET IT DONE, NO NEED TO HATE
    pub fn eval(&self, id: FormulaId, model: &dyn Fn(u32) -> bool) -> bool {
        let v = match self.get(id) {
            Formula::False => false,
            Formula::Var(n) => model(*n),
            Formula::And(k) => k.iter().all(|&c| self.eval(c, model)),
            Formula::Iff(a, b) => self.eval(*a, model) == self.eval(*b, model),
        };
        v ^ id.is_neg()
    }
}

// ---------- CNF ----------

pub struct Cnf {
    pub num_vars: usize,
    pub clauses: Vec<Vec<Lit>>,
}

impl Cnf {
    pub fn to_dimacs(&self) -> String {
        use std::fmt::Write;
        let mut s = String::new();
        writeln!(s, "p cnf {} {}", self.num_vars, self.clauses.len()).unwrap();
        for c in &self.clauses {
            for l in c { write!(s, "{} ", l.lit()).unwrap(); }
            s.push_str("0\n");
        }
        s
    }
}

pub struct CnfBuilder {
    next_var: i32,
    clauses: Vec<Vec<Lit>>,
    gate: HashMap<FormulaId, Lit>,   //node-> it's literals
}

impl CnfBuilder {
    pub fn new() -> Self {
        CnfBuilder { next_var: 0, clauses: Vec::new(), gate: HashMap::new() }
    }

    pub fn new_var(&mut self) -> Lit {
        self.next_var = self.next_var.checked_add(1).expect("too many variables(how??)");
        Lit::new(self.next_var)
    }

    pub fn add_clause(&mut self, lits: &[Lit]) {
        self.clauses.push(lits.to_vec());
    }

    pub fn finish(self) -> Cnf {
        Cnf { num_vars: self.next_var as usize, clauses: self.clauses }
    }


    // ========= REST IS SLOP JUST TO PUSH THIS SHIT

    /// Literal for an already-encoded id.
    fn known(&self, id: FormulaId) -> Lit {
        let l = self.gate[&id.pos()];
        if id.is_neg() { !l } else { l }
    }

    fn lit_of(&mut self, arena: &Arena, id: FormulaId) -> Lit {
        let mut stack = vec![id.pos()];
        while let Some(&top) = stack.last() {
            if self.gate.contains_key(&top) { stack.pop(); continue; }

            let pending: Vec<FormulaId> = arena.get(top).children().into_iter()
                .map(|k| k.pos())
                .filter(|k| !self.gate.contains_key(k))
                .collect();
            if !pending.is_empty() { stack.extend(pending); continue; }

            let l = self.define(arena, top);
            self.gate.insert(top, l);
            stack.pop();
        }
        self.known(id)
    }

    /// All children already have literals; emit this node's gate.
    fn define(&mut self, arena: &Arena, node: FormulaId) -> Lit {
        match arena.get(node) {
            Formula::False => {
                let t = self.new_var();
                self.add_clause(&[t]);            // t is forced true, so FALSE is !t
                !t
            }
            Formula::Var(n) => {
                assert!(*n as i32 <= self.next_var, "variable {n} was not allocated by this builder");
                Lit::new(*n as i32)
            }
            Formula::And(kids) => {
                let ls: Vec<Lit> = kids.iter().map(|&k| self.known(k)).collect();
                let g = self.new_var();
                for &l in &ls { self.add_clause(&[!g, l]); }          // g -> each kid
                let mut big = vec![g];
                big.extend(ls.iter().map(|&l| !l));
                self.add_clause(&big);                                // all kids -> g
                g
            }
            Formula::Iff(a, b) => {
                let (la, lb) = (self.known(*a), self.known(*b));
                let g = self.new_var();
                self.add_clause(&[!g, !la, lb]);
                self.add_clause(&[!g, la, !lb]);
                self.add_clause(&[g, la, lb]);
                self.add_clause(&[g, !la, !lb]);
                g
            }
        }
    }

    /// Require `root` to be true. Top-level structure is emitted as plain clauses, with no gate for the root.
    pub fn assert_formula(&mut self, arena: &Arena, root: FormulaId) {
        if root == FormulaId::TRUE { return; }
        if root == FormulaId::FALSE { self.add_clause(&[]); return; }

        match (arena.get(root), root.is_neg()) {
            // a ∧ b ∧ c : assert each part
            (Formula::And(kids), false) => {
                for &k in kids { self.assert_formula(arena, k); }
            }
            // ¬(a ∧ b ∧ c) = ¬a ∨ ¬b ∨ ¬c : one clause
            (Formula::And(kids), true) => {
                let clause: Vec<Lit> = kids.iter().map(|&k| !self.lit_of(arena, k)).collect();
                self.add_clause(&clause);
            }
            // a ↔ b : two clauses.  ¬(a ↔ b) = a ↔ ¬b
            (Formula::Iff(a, b), neg) => {
                let la = self.lit_of(arena, *a);
                let lb = self.lit_of(arena, *b);
                let lb = if neg { !lb } else { lb };
                self.add_clause(&[!la, lb]);
                self.add_clause(&[la, !lb]);
            }
            // a literal: unit clause
            _ => {
                let l = self.lit_of(arena, root);
                self.add_clause(&[l]);
            }
        }
    }
}

// ---------- tests ----------

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    /// For every assignment of the n original vars: does the CNF have a satisfying
    /// extension (over the aux vars) exactly when eval says the formula is true?
    fn check(arena: &Arena, root: FormulaId, n: u32) {
        let mut b = CnfBuilder::new();
        for _ in 0..n { b.new_var(); }
        b.assert_formula(arena, root);
        let cnf = b.finish();
        assert!(cnf.num_vars <= 20, "too many vars for brute force");

        let mut projections = HashSet::new();
        for m in 0u32..(1u32 << cnf.num_vars) {
            let holds = |l: &Lit| ((m >> (l.var() - 1)) & 1 == 1) == l.pos();
            if cnf.clauses.iter().all(|c| c.iter().any(|l| holds(l))) {
                projections.insert(m & ((1u32 << n) - 1));
            }
        }
        for a in 0u32..(1u32 << n) {
            let expected = arena.eval(root, &|v| (a >> (v - 1)) & 1 == 1);
            assert_eq!(projections.contains(&a), expected, "assignment {a:b}");
        }
    }

    #[test]
    fn small_formulas() {
        let mut arena = Arena::new();
        let a = arena.var(Lit::new(1));
        let b = arena.var(Lit::new(2));
        let c = arena.var(Lit::new(3));

        let l = arena.and(a, !b);
        let r = arena.or(c, b);
        let f = arena.implies(l, r);
        check(&arena, f, 3);

        let g = arena.xor(a, b);
        let h = arena.iff(g, c);
        check(&arena, h, 3);
        check(&arena, !h, 3);

        let big = arena.and(f, !h);
        check(&arena, big, 3);

        let tautology = arena.or(a, !a);
        assert_eq!(tautology, FormulaId::TRUE);
        assert_eq!(arena.iff(a, b), arena.iff(b, a));
        assert_eq!(arena.xor(a, b), arena.iff(!a, b));
    }
}
