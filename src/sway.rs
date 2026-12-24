// creator hair: how hair moves, in numbers and without drawing anything. They stand, walk, run, stop, turn round and stop again; how far the
// ends swing, how long they go on after a stop, how much they jerk, and how many points of the strands are inside the body or the clothes
use super::*;

const COURSE: &str = "1 stop 0;2 walk 0;2.5 run 0;2.5 stop 0;1.5 walk 180;1.5 stop 180";
const PARTS: [(&str, f32, f32); 5] = [("stands", 0.6, 1.0), ("walks", 1.6, 3.0), ("runs", 3.7, 5.5), ("stops", 5.6, 8.0), ("turns", 8.0, 11.0)];

// is a point under the surface these points and normals make? (the nearest one says)
fn deep(p: Vec3, near: &[(Vec3, Vec3)]) -> f32 {
    let (at, n) = near.iter().min_by(|a, b| a.0.distance_squared(p).total_cmp(&b.0.distance_squared(p))).unwrap();
    if at.distance(p) < 0.05 { (*at - p).dot(*n) } else { 0.0 }
}

pub fn check(st: &Studio, s: &mut Scene, styles: &str) {
    for name in styles.split(',') {
        let Some(i) = groom::STYLES.iter().position(|x| x.name == name) else { println!("no style {name}"); continue };
        (s.c.hair, s.c.style) = (i + 1, groom::STYLES[i]);
        s.reshape();
        s.looks(st);
        let (mut mean, mut tips, mut inside, mut ms) = (vec![], vec![], [(0usize, 0usize, 0.0f32); PARTS.len()], 0.0);
        let mut pick: Vec<usize> = vec![];
        let from = PARTS[PARTS.len() - 1].2;
        for i in 0..(from * 60.0) as usize {
            let t = i as f32 / 60.0;
            s.steer = Some(script(COURSE, t));
            s.floor = 1.0;
            s.step(1.0 / 60.0);
            let clock = Instant::now();
            st.only_hair(s, t);
            let l = s.hairs.iter().map(|h| st.guides(h)).find(|g| !g.is_empty()).unwrap_or_default();
            ms += clock.elapsed().as_secs_f32() * 1000.0 / (from * 60.0);
            if pick.is_empty() {
                let long = |g: &Vec<Vec3>| g.windows(2).map(|w| w[0].distance(w[1])).sum::<f32>();
                pick = (0..l.len()).collect();
                pick.sort_by(|a, b| long(&l[*b]).total_cmp(&long(&l[*a])));
                pick.truncate((l.len() / 2).max(1));
                pick = pick.iter().step_by((pick.len() / 120).max(1)).copied().collect();
            }
            let way = s.pose.r[s.d.bone("head")].inverse();
            let end: Vec<Vec3> = pick.iter().map(|k| l[*k][groom::GPER - 1] - l[*k][0]).collect();
            mean.push(way * (end.iter().sum::<Vec3>() / end.len() as f32));
            tips.push(end);
            // (every tenth picture: this looks at every point of the body)
            let part = PARTS.iter().position(|p| (p.1..p.2).contains(&t));
            if let (Some(part), 0) = (part, i % 10) {
                let head = s.pose.t[s.d.bone("head")];
                let mut near: [Vec<(Vec3, Vec3)>; 2] = [s.cloth.outside(), s.body.iter().copied().zip(s.d.normals(&s.body)).collect()];
                near.iter_mut().for_each(|l| l.retain(|q| (q.0 - head).length_squared() < 0.36 && q.0.y < head.y - 0.04));
                for k in &pick {
                    for p in l[*k][6..].iter().map(|p| *p + head).filter(|p| p.y < head.y - 0.06) {
                        let o = near.iter().filter(|l| !l.is_empty()).map(|l| deep(p, l)).fold(0.0, f32::max);
                        let e = &mut inside[part];
                        *e = (e.0 + (o > 0.002) as usize, e.1 + 1, e.2.max(o));
                    }
                }
            }
        }
        let at = |a: f32, b: f32| (a * 60.0) as usize..(b * 60.0) as usize;
        let rest = mean[at(0.6, 1.0)].iter().sum::<Vec3>() / 24.0;
        println!("{name}: {} strands, {:.0} cm from root to end, {ms:.1} ms a picture here", s.hairs.iter().map(|h| st.guides(h).len()).max().unwrap_or(0), rest.length() * 100.0);
        for ((what, a, b), (n, of, worst)) in PARTS.iter().zip(inside) {
            let l = &mean[at(*a, *b)];
            let mid = l.iter().sum::<Vec3>() / l.len() as f32;
            let far = l.iter().map(|p| p.distance(mid)).fold(0.0, f32::max);
            let mut jerk: Vec<f32> = tips[at(*a, *b)].windows(3).flat_map(|w| (0..w[0].len()).map(|k| (w[0][k] - w[1][k] * 2.0 + w[2][k]).length() * 1000.0).collect::<Vec<_>>()).collect();
            jerk.sort_by(f32::total_cmp);
            print!("  {what}: hangs {:.0} degrees off, ends swing {:.0} mm, jerk {:.1} (worst {:.0}), inside {:.1} % (deepest {:.0} mm)", mid.angle_between(rest).to_degrees(), far * 1000.0,
                jerk[jerk.len() / 2], jerk[jerk.len() - 1], 100.0 * n as f32 / of.max(1) as f32, worst * 1000.0);
            if *what == "stops" {
                // along the way it swings most: every turning point, and when it rests
                let end = l[l.len() - 15..].iter().sum::<Vec3>() / 15.0;
                let most = l.iter().map(|p| *p - end).max_by(|a, b| a.length().total_cmp(&b.length())).unwrap().normalize_or(Vec3::X);
                let p: Vec<f32> = l.iter().map(|q| (*q - end).dot(most) * 1000.0).collect();
                let turns: Vec<i32> = p.windows(3).filter(|w| (w[1] - w[0]) * (w[2] - w[1]) < 0.0 && w[1].abs() > 3.0).map(|w| w[1] as i32).collect();
                let calm = (0..p.len()).find(|i| p[*i..].iter().all(|x| x.abs() < 6.0)).unwrap_or(p.len());
                print!(", swings {turns:?} mm, rests after {:.1} s", calm as f32 / 60.0);
            }
            println!();
        }
    }
}
