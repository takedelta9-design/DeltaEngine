// The money of the land.
use super::*;

impl Sim<'_> {
    pub(super) fn tells_wealth(&mut self) {
        let y = self.year;
        if ![4, 14, 34, 64, 94, 124, 144, 164, 184, 204, 224, 254, 274, 299].contains(&y) {
            return;
        }
        let end = self.now() + YEAR;
        let grown: Vec<u32> = self.living.iter().copied().filter(|p| self.age(*p, end) >= 21.0).collect();
        let worth = |p: u32| { let q = &self.all[p as usize]; q.purse + q.owns.iter().filter(|h| **h != q.home).map(|h| self.worth(*h)).sum::<f32>() };
        let q = |l: &mut Vec<f32>| { l.sort_by(f32::total_cmp); [0.1, 0.25, 0.5, 0.75, 0.9, 0.99, 1.0].map(|p| l.get(((l.len().max(1) - 1) as f32 * p) as usize).copied().unwrap_or(0.0)).iter().map(|v| format!(" {v:.2}")).collect::<String>() };
        let mut purse: Vec<f32> = grown.iter().map(|p| self.all[*p as usize].purse).collect();
        let mut all: Vec<f32> = grown.iter().map(|p| worth(*p)).collect();
        let part = |f: &dyn Fn(&Person, u32) -> bool| -> Vec<f32> { grown.iter().filter(|p| f(&self.all[**p as usize], **p)).map(|p| worth(*p)).collect() };
        let boss = |x: &Person, p: u32| x.job != NONE && self.firms[x.job as usize].owner == p && !trades::TRADES[self.firms[x.job as usize].kind as usize].public;
        let (mut b, mut e, mut n) = (part(&boss), part(&|x, p| x.job != NONE && !boss(x, p)), part(&|x, _| x.job == NONE));
        let over = |v: f32| all.iter().filter(|x| **x > v).count() as f32 / all.len().max(1) as f32 * 100.0;
        let o = [3.0, 10.0, 50.0, 300.0].map(over);
        let sum: f32 = all.iter().sum();
        let mut tills: Vec<f32> = self.firms.iter().filter(|f| f.to == ALIVE).map(|f| f.money / f.staff.len().max(1) as f32).collect();
        let open = tills.len();
        let since = |d: i32| (self.now() - 9 * YEAR..end).contains(&d);
        let (new, broke) = (self.firms.iter().filter(|f| since(f.from)).count(), self.firms.iter().filter(|f| f.to != ALIVE && since(f.to) && f.end == Ended::Broke).count());
        let work = grown.iter().filter(|p| self.all[**p as usize].job != NONE).count();
        let mut t = format!("WEALTH {} people {} grown {} work {work} | purse{} | with houses{} | over 3 10 50 300: {:.1} {:.1} {:.2} {:.2} %", y + FIRST - 1, self.living.len(), grown.len(), q(&mut purse), q(&mut all), o[0], o[1], o[2], o[3]);
        all.sort_by(|a, b| b.total_cmp(a));
        t += &format!(" | top tenth has {:.0} %, top hundredth {:.0} %", all[..all.len() / 10].iter().sum::<f32>() / sum * 100.0, all[..all.len() / 100].iter().sum::<f32>() / sum * 100.0);
        t += &format!(" | bosses{} | staff{} | none{}", q(&mut b), q(&mut e), q(&mut n));
        t += &format!(" | purses {:.0} tills {:.0} chests {:.0} | firms {open}, in 10 years {new} new {broke} broke, tills per head{}", purse.iter().sum::<f32>(), self.firms.iter().filter(|f| f.to == ALIVE).map(|f| f.money).sum::<f32>(), self.places.iter().map(|p| p.chest).sum::<f32>(), q(&mut tills));
        println!("\n{t}");
    }
}
