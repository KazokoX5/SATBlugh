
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



use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct FormulaId(u32);

impl FormulaId {
    pub const FALSE: FormulaId = FormulaId(0);
    pub const TRUE: FormulaId = FormulaId(1);
}

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Formula {
    Const(bool),
    Var(Lit),
    Not(FormulaId),
    And(Vec<FormulaId>),
    Or(Vec<FormulaId>),
    Implies(FormulaId, FormulaId),
    Iff(FormulaId, FormulaId),
    Xor(Vec<FormulaId>),
}


pub struct Arena {
    formulas: Vec<Formula>,
    index: HashMap<Formula, FormulaId>,
}

impl Arena {
    pub fn new() -> Self {
        let mut a = Arena{ formulas: Vec::new(), index: HashMap::new()};
        let f = a.intern(Formula::Const(false));
        let t = a.intern(Formula::Const(true));
        debug_assert_eq!((f,t), (FormulaId::FALSE, FormulaId::TRUE));
        a
    }

    fn intern(&mut self, f: Formula) -> FormulaId {
        if let Some(&id) = self.index.get(&f) {
            return id;
        }
        let id = FormulaId(u32::try_from(self.formulas.len()).expect("arena full"));
        self.formulas.push(f.clone());
        self.index.insert(f, id);
        id
    }

    pub fn get(&self, id: FormulaId) -> &Formula {
        &self.formulas[id.0 as usize]
    }

    pub fn constant(&mut self, b: bool) -> FormulaId { self.intern(Formula::Const(b)) }
    pub fn var(&mut self, l: Lit) -> FormulaId { self.intern(Formula::Var(l)) }

    pub fn not(&mut self, a: FormulaId) -> FormulaId {
        if a == FormulaId::TRUE {return FormulaId::FALSE }
        if a == FormulaId::FALSE {return FormulaId::TRUE }
        if let Formula::Var(l) = *self.get(a) { return self.var(!l); }
        if let Formula::Not(inner) = self.get(a) {
            return *inner;                      // !!a = a
        }
        self.intern(Formula::Not(a))
    }

    fn complement(&mut self, k:FormulaId) -> Option<FormulaId>{
        match self.get(k){
            Formula::Var(l) => { let l = *l; Some(self.var(!l))}
            Formula::Not(inner) => {Some(*inner)}
            _ => None,
        }
    }
    //TODO: Non-Shallow negations
    fn is_negation_of(&self, a: FormulaId, b: FormulaId) -> bool {
        match (self.get(a), self.get(b)) {
            (Formula::Var(x), Formula::Var(y)) => *x == !*y,
            (Formula::Not(x), _) if *x == b => true,
            (_, Formula::Not(y)) if *y == a => true,
            _ => false,
        }
    }

    fn normalize_and(&mut self, mut kids: Vec<FormulaId>) -> Result<Vec<FormulaId>, FormulaId>{
        kids.sort_unstable();
        kids.dedup();
        //a & ¬a = F
        let set: HashSet<FormulaId> = kids.iter().copied().collect();
        for &k in &kids {
            if let Some(c) = self.complement(k) {
                if set.contains(&c) { return Err(FormulaId::FALSE); }
            }
        }

        //MAYBE?: Absorption A & (A | B) = A

        Ok(kids)

    }

    fn normalize_or(&mut self, mut kids: Vec<FormulaId>) -> Result<Vec<FormulaId>, FormulaId>{
        kids.sort_unstable();
        kids.dedup();
        //a | ¬a = T
        let set: HashSet<FormulaId> = kids.iter().copied().collect();
        for &k in &kids {
            if let Some(c) = self.complement(k) {
                if set.contains(&c) { return Err(FormulaId::TRUE); }
            }
        }

        //MAYBE?: Absorption
        Ok(kids)
    }


    pub fn and(&mut self, a: FormulaId, b: FormulaId) -> FormulaId {
        if a == FormulaId::FALSE || b == FormulaId::FALSE { return FormulaId::FALSE}
        if a == FormulaId::TRUE { return b}
        if b == FormulaId::TRUE { return a}
        if a == b {return a}

        let mut kids = self.flatten_and(a);
        kids.extend(self.flatten_and(b));
        match self.normalize_and(kids){
            Err(id) => id,
            Ok(ids) => match ids.as_slice(){
                []  => FormulaId::TRUE,
                [x] => *x,
                _   => self.intern(Formula::And(ids)),
            }
        }

    }

    pub fn or(&mut self, a: FormulaId, b: FormulaId) -> FormulaId {
        if a == FormulaId::TRUE || b == FormulaId::TRUE { return FormulaId::TRUE}
        if a == FormulaId::FALSE { return b}
        if b == FormulaId::FALSE { return a}
        if a == b {return a}

        let mut kids = self.flatten_or(a);
        kids.extend(self.flatten_or(b));
        match self.normalize_or(kids){
            Err(id) => id,
            Ok(ids) => match ids.as_slice(){
                [] => FormulaId::FALSE,
                [x] => *x,
                _ => self.intern(Formula::Or(ids))
            }
        }
    }

    pub fn xor(&mut self, a: FormulaId, b: FormulaId) -> FormulaId {
        if a == b { return FormulaId::FALSE; }
        if a == FormulaId::FALSE { return b; }
        if b == FormulaId::FALSE { return a; }
        if a == FormulaId::TRUE { return self.not(b); }
        if b == FormulaId::TRUE { return self.not(a); }
        if self.is_negation_of(a, b) { return FormulaId::TRUE; }
        let (x, y) = if a.0 <= b.0 { (a, b) } else { (b, a) };//Normalizing order, so smart
        self.intern(Formula::Xor(vec![x, y]))
    }



    pub fn implies(&mut self, a: FormulaId, b: FormulaId) -> FormulaId {
        if a == FormulaId::FALSE || b == FormulaId::TRUE { return FormulaId::TRUE; }
        if a == FormulaId::TRUE { return b; }
        if b == FormulaId::FALSE { return self.not(a); }
        if a == b { return FormulaId::TRUE; }
        self.intern(Formula::Implies(a, b))
    }
    pub fn iff(&mut self, a: FormulaId, b: FormulaId) -> FormulaId {
        if a == b { return FormulaId::TRUE; }
        if a == FormulaId::TRUE { return b; }
        if b == FormulaId::TRUE { return a; }
        if a == FormulaId::FALSE { return self.not(b); }
        if b == FormulaId::FALSE { return self.not(a); }
        if self.is_negation_of(a, b) { return FormulaId::FALSE; }
        let (x, y) = if a.0 <= b.0 { (a, b) } else { (b, a) };//Normalizing order
        self.intern(Formula::Iff(x, y))
    }

    //n-ary versions
    pub fn and_all(&mut self, ids: Vec<FormulaId>) -> FormulaId {
        if ids.is_empty(){return FormulaId::TRUE}
        self.intern(Formula::And(ids))
    }
    pub fn or_all(&mut self, ids: Vec<FormulaId>) -> FormulaId {
        if ids.is_empty(){return FormulaId::FALSE}
        self.intern(Formula::Or(ids))
    }

    fn flatten_and(&self, id: FormulaId) -> Vec<FormulaId> {
        match self.get(id) {
            Formula::And(v) => v.clone(),
            _ => vec![id],
        }
    }
    fn flatten_or(&self, id: FormulaId) -> Vec<FormulaId> {
        match self.get(id) {
            Formula::Or(v) => v.clone(),
            _ => vec![id],
        }
    }
}



struct Cnf { clauses: Vec<Vec<Lit>> }

impl Cnf {

    fn clauses(&self) -> &Vec<Vec<Lit>> { &self.clauses }
    fn clauses_cloned(&self) -> Vec<Vec<Lit>> { self.clauses.clone() }
    fn into_clauses(self) -> Vec<Vec<Lit>> { self.clauses }
}
