// Everything the years go on from, in a file: living.bin. With it a world does not end with its last year of history: the game reads it and lets
// the same people live on by the same rules. What follows from the job cards is not in it (`Lives::new` works it out), and what hangs on one is found by
// its name (`Lives::renamed`): the cards may change while somebody plays. Kinds of business, wares and sicknesses may not: `form` says which ones it was.
use super::*;
use std::io::{Read, Write};

pub trait Keep: Sized {
    fn put(&self, o: &mut Vec<u8>);
    fn get(i: &mut &[u8]) -> Option<Self>;
}
macro_rules! plain {
    ($($t:ty),*) => { $(impl Keep for $t {
        fn put(&self, o: &mut Vec<u8>) {
            o.extend(self.to_le_bytes());
        }
        fn get(i: &mut &[u8]) -> Option<Self> {
            let (a, b) = i.split_first_chunk()?;
            *i = b;
            Some(<$t>::from_le_bytes(*a))
        }
    })* };
}
plain!(u8, u16, u32, u64, i32, f32, f64);
impl Keep for bool {
    fn put(&self, o: &mut Vec<u8>) {
        o.push(*self as u8);
    }
    fn get(i: &mut &[u8]) -> Option<Self> {
        Some(u8::get(i)? != 0)
    }
}
impl Keep for usize {
    fn put(&self, o: &mut Vec<u8>) {
        (*self as u64).put(o);
    }
    fn get(i: &mut &[u8]) -> Option<Self> {
        Some(u64::get(i)? as usize)
    }
}
impl<T: Keep> Keep for Vec<T> {
    fn put(&self, o: &mut Vec<u8>) {
        self.len().put(o);
        self.iter().for_each(|x| x.put(o));
    }
    fn get(i: &mut &[u8]) -> Option<Self> {
        let n = usize::get(i)?;
        // (a broken file does not ask for more than there can be)
        let mut l = Vec::with_capacity(n.min(i.len()));
        for _ in 0..n {
            l.push(T::get(i)?);
        }
        Some(l)
    }
}
impl Keep for String {
    fn put(&self, o: &mut Vec<u8>) {
        self.len().put(o);
        o.extend(self.as_bytes());
    }
    fn get(i: &mut &[u8]) -> Option<Self> {
        let n = usize::get(i)?;
        let (a, b) = i.split_at_checked(n)?;
        *i = b;
        String::from_utf8(a.to_vec()).ok()
    }
}
impl<T: Keep + Copy + Default, const N: usize> Keep for [T; N] {
    fn put(&self, o: &mut Vec<u8>) {
        self.iter().for_each(|x| x.put(o));
    }
    fn get(i: &mut &[u8]) -> Option<Self> {
        let mut a = [T::default(); N];
        for x in &mut a {
            *x = T::get(i)?;
        }
        Some(a)
    }
}
macro_rules! together {
    ($($n:tt $t:ident),*) => { impl<$($t: Keep),*> Keep for ($($t,)*) {
        fn put(&self, o: &mut Vec<u8>) {
            $(self.$n.put(o);)*
        }
        fn get(i: &mut &[u8]) -> Option<Self> {
            Some(($($t::get(i)?,)*))
        }
    } };
}
together!(0 A, 1 B);
together!(0 A, 1 B, 2 C);
together!(0 A, 1 B, 2 C, 3 D);
// in order, so that the same world makes the same file
impl<A: Keep + Ord + std::hash::Hash, B: Keep> Keep for HashMap<A, B> {
    fn put(&self, o: &mut Vec<u8>) {
        let mut l: Vec<(&A, &B)> = self.iter().collect();
        l.sort_by(|a, b| a.0.cmp(b.0));
        l.len().put(o);
        l.into_iter().for_each(|(a, b)| { a.put(o); b.put(o); });
    }
    fn get(i: &mut &[u8]) -> Option<Self> {
        Some(Vec::<(A, B)>::get(i)?.into_iter().collect())
    }
}
impl<A: Keep + Ord + std::hash::Hash> Keep for HashSet<A> {
    fn put(&self, o: &mut Vec<u8>) {
        let mut l: Vec<&A> = self.iter().collect();
        l.sort();
        l.len().put(o);
        l.into_iter().for_each(|a| a.put(o));
    }
    fn get(i: &mut &[u8]) -> Option<Self> {
        Some(Vec::<A>::get(i)?.into_iter().collect())
    }
}
impl Keep for BinaryHeap<std::cmp::Reverse<u32>> {
    fn put(&self, o: &mut Vec<u8>) {
        let mut l: Vec<u32> = self.iter().map(|x| x.0).collect();
        l.sort();
        l.put(o);
    }
    fn get(i: &mut &[u8]) -> Option<Self> {
        Some(Vec::<u32>::get(i)?.into_iter().map(std::cmp::Reverse).collect())
    }
}
// every field by its name: one that is forgotten does not build
macro_rules! keep {
    ($t:ty { $($f:ident),* $(,)? }) => { impl $crate::people::keep::Keep for $t {
        fn put(&self, o: &mut Vec<u8>) {
            $(self.$f.put(o);)*
        }
        fn get(i: &mut &[u8]) -> Option<Self> {
            $(let $f = $crate::people::keep::Keep::get(i)?;)*
            Some(Self { $($f),* })
        }
    } };
}
macro_rules! keep_one_of {
    ($t:ident: $($v:ident),*) => { impl $crate::people::keep::Keep for $t {
        fn put(&self, o: &mut Vec<u8>) {
            // (one that is not in the list does not build)
            match self { $($t::$v => {})* }
            o.push(*self as u8);
        }
        fn get(i: &mut &[u8]) -> Option<Self> {
            let x = u8::get(i)?;
            [$($t::$v),*].into_iter().find(|v| *v as u8 == x)
        }
    } };
}
pub(crate) use {keep, keep_one_of};

keep_one_of!(Cause: None, Infancy, Fever, Accident, Childbirth, Drowned, Heart, Age, Plague, Hunger, Fire, Flood, Killed);
keep_one_of!(Kind: Wed, Move, Found, Taken, Came, End);
keep_one_of!(Why: Still, Died, Old, Child, Moved, Closed, LetGo, Rose, Hurt, Afraid, Grew, Sacked, Quit);
keep_one_of!(Ended: Open, Broke, NoHeir, Empty);
keep_one_of!(Got: Raised, Built, Bought, Left, Given, Fell, Let, Rent, Out, Razed, Burnt);
keep!(Person { key, name, family, folk, woman, same, traits, born, died, cause, mother, father, partner, kids, home, from, busy, free, birth, moved, last, job, spell, trade, purse, ill, had, owns });
keep!(Home { key, place, from, to, who, plot, space, owner, since, free, rent, owed, leased, worth, built, notice });
keep!(Deal { day, home, to, price, how });
keep!(Place { name, at, region, from, to, mother, founder, pop, peak, food, room, suits, market, sick, hit, fever, empty, plots, dear, chest });
keep!(Market { want, have, made, sent, got, price, idle, open });
keep!(Region { at, folk, first, pop, wealth, harvest });
keep!(Event { day, kind, place, a, b });
keep!(Link { a, b, from, cells, load });
keep!(News { year, day, weight, place, who, text });
keep!(Firm { key, kind, name, family, place, from, to, owner, founder, staff, size, money, gains, peak, busy, plot, end });
keep!(Spell { who, firm, from, to, boss, why });
keep!(Strain { germ, from, till, first, place, cases, dead, now, peak, told, seen });
keep!(Case { who, by, day, shows, ends, strain, how, dies, place });

const LIVING: u32 = 0x374E_564C;
fn form() -> u32 {
    let words = trades::TRADES.iter().flat_map(|t| [t.name[0], t.name[1]]).chain(trades::WARES.iter().map(|w| w.name)).chain(GERMS.iter().map(|g| g.name));
    words.fold(0x811c_9dc5, |h, w| w.bytes().chain([0]).fold(h, |h, b| (h ^ b as u32).wrapping_mul(0x0100_0193)))
}
impl<'a> Sim<'a> {
    // Who lives here now, for the years to come. At the end of a year, when nothing of it is still open
    pub fn keep(&self) -> Vec<u8> {
        let mut o = vec![];
        (LIVING, form(), self.land.seed, self.year).put(&mut o);
        macro_rules! all { ($($f:ident)*) => { $(self.$f.put(&mut o);)* } }
        all!(all living homes places regions events links trod news used counts firms spells left firsts strains cases active pops hits went deals ways town ledger trade doings line);
        self.lives.keep(&mut o);
        let mut z = flate2::write::ZlibEncoder::new(vec![], flate2::Compression::fast());
        z.write_all(&o).and_then(|_| z.finish()).unwrap_or_default()
    }
    // the last year it knows of
    pub fn year_of(z: &[u8]) -> Option<i32> {
        let mut b = [0; 16];
        flate2::read::ZlibDecoder::new(z).read_exact(&mut b).ok()?;
        let (magic, _, _, year): (u32, u32, u32, i32) = Keep::get(&mut b.as_slice())?;
        (magic == LIVING).then_some(year)
    }
    // written by the same rules as those of this program
    pub fn is_ours(z: &[u8]) -> bool {
        let mut b = [0; 16];
        flate2::read::ZlibDecoder::new(z).read_exact(&mut b).is_ok() && matches!(<(u32, u32, u32, i32)>::get(&mut b.as_slice()), Some((magic, of, ..)) if (magic, of) == (LIVING, form()))
    }
    pub fn again(land: &'a Land, z: &[u8]) -> Option<Sim<'a>> {
        let mut b = vec![];
        flate2::read::ZlibDecoder::new(z).read_to_end(&mut b).ok()?;
        let i = &mut b.as_slice();
        let (magic, of, seed, year): (u32, u32, u32, i32) = Keep::get(i)?;
        let mut s = Sim::new(land);
        if (magic, of, seed) != (LIVING, form(), land.seed) {
            return None;
        }
        s.year = year;
        macro_rules! all { ($($f:ident)*) => { $(s.$f = Keep::get(i)?;)* } }
        all!(all living homes places regions events links trod news used counts firms spells left firsts strains cases active pops hits went deals ways town ledger trade doings line);
        s.lives.again(i)?;
        i.is_empty().then_some(s)
    }
}
