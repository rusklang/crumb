//! Immediate dominators in reverse postorder. Unreachable blocks have no idom.
use crate::ir::{BlockId, Id};

pub struct Dominators(Vec<Option<usize>>);
impl Dominators {
    pub fn new(succ: &[Vec<usize>]) -> Self {
        let n = succ.len();
        let mut preds = vec![vec![]; n];
        let mut ranks = vec![usize::MAX; n];
        let mut order = vec![];
        let mut stack = vec![(0, false)];
        while let Some((b, post)) = stack.pop() {
            if post {
                order.push(b);
                continue;
            }
            if ranks[b] != usize::MAX {
                continue;
            }
            ranks[b] = 0;
            stack.push((b, true));
            for &to in &succ[b] {
                preds[to].push(b);
                stack.push((to, false))
            }
        }
        order.reverse();
        for (i, &b) in order.iter().enumerate() {
            ranks[b] = i
        }
        let mut dom = vec![None; n];
        dom[0] = Some(0);
        loop {
            let mut changed = false;
            for &b in &order[1..] {
                let next = preds[b]
                    .iter()
                    .copied()
                    .filter(|&p| dom[p].is_some())
                    .reduce(|mut p, mut q| {
                        while p != q {
                            if ranks[p] > ranks[q] {
                                p = dom[p].unwrap()
                            } else {
                                q = dom[q].unwrap()
                            }
                        }
                        p
                    });
                if next != dom[b] {
                    dom[b] = next;
                    changed = true
                }
            }
            if !changed {
                break;
            }
        }
        Self(dom)
    }
    pub fn reachable(&self, b: BlockId) -> bool {
        self.0[b.index()].is_some()
    }
    pub fn dominates(&self, def: BlockId, user: BlockId) -> bool {
        let mut b = user.index();
        while b != def.index() {
            if b == 0 {
                return false;
            }
            let Some(idom) = self.0[b] else { return false };
            b = idom;
        }
        true
    }
}
