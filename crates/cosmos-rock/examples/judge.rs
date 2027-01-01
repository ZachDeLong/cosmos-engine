//! Holds the tables against their sources, point by point:
//! `cargo run --release -p cosmos-rock --example judge -- FOLDER [name]`.

use cosmos_rock::bake::{Cut, Fine};
use cosmos_rock::source::{Phase, Source};
use cosmos_rock::water::boiling;
use cosmos_rock::{ALLOY, IRON, Kind, ROCK, WATER};
use std::path::Path;

struct Tally {
    name: &'static str,
    /// Error, density, heat, temperature, theirs, ours.
    all: Vec<[f64; 6]>,
}

impl Tally {
    fn new(name: &'static str) -> Self {
        Self { name, all: vec![] }
    }

    /// Where the points beyond a hundredth lie: how many of them in each box of density and
    /// temperature.
    fn bins(&self) {
        let rho = [
            0.0, 1.0, 100.0, 900.0, 1000.0, 1100.0, 1500.0, 2500.0, 4000.0, 6000.0, 1e9,
        ];
        let t = [0.0, 250.0, 280.0, 400.0, 650.0, 1000.0, 3000.0, 1e4, 1e9];
        for r in rho.windows(2) {
            print!("      <{:8.0}", r[1]);
            for k in t.windows(2) {
                let own =
                    |a: &&[f64; 6]| a[1] >= r[0] && a[1] < r[1] && a[3] >= k[0] && a[3] < k[1];
                let n = self.all.iter().filter(own).count();
                let far = self.all.iter().filter(own).filter(|a| a[0] > 0.02).count();
                print!(" <{:6.0} K {far:5}/{n:5}", k[1]);
            }
            println!();
        }
    }

    fn say(&mut self) {
        self.all.sort_by(|a, b| a[0].total_cmp(&b[0]));
        let n = self.all.len();
        if n == 0 {
            return;
        }
        let at = |f: f64| 100.0 * self.all[((n - 1) as f64 * f) as usize][0];
        let w = self.all[n - 1];
        println!(
            "  {:26} {n:7} points: half {:.3}%, 99 of 100 {:.2}%, 999 of 1000 {:.2}%, worst {:.1}% at {:.4e} kg/m3, {:.4e} J/kg, {:.0} K: {:.4e}, ours {:.4e}",
            self.name,
            at(0.5),
            at(0.99),
            at(0.999),
            100.0 * w[0],
            w[1],
            w[2],
            w[3],
            w[4],
            w[5]
        );
    }
}

fn main() -> std::io::Result<()> {
    let mut args = std::env::args().skip(1);
    let from = args.next().expect("the folder with the sources");
    let only = args.next();
    for (kind, folder, ours) in [
        (Kind::Rock, "pyrolite", &ROCK),
        (Kind::Alloy, "Fe85Si15", &ALLOY),
        (Kind::Iron, "iron", &IRON),
    ] {
        if only.as_ref().is_some_and(|o| o != kind.name()) {
            continue;
        }
        println!("{}", kind.name());
        let dir = Path::new(&from).join(folder);
        let (s, fine) = (
            Source::aneos(&dir)?,
            Fine::new(Source::aneos(&dir)?, Cut::aneos().top()),
        );
        let mut p = Tally::new("pressure, of p + 1 GPa");
        let mut thin = Tally::new("pressure, below 100 kg/m3");
        let mut t = Tally::new("temperature");
        let mut thick = Tally::new("the same, above 100 Pa");
        let mut warm = Tally::new("temperature, above 500 K");
        let mut c = Tally::new("sound");
        let mut v = Tally::new("share of vapour");
        let mut m = Tally::new("share of melt");
        let mut e = Tally::new("entropy");
        for (i, &rho) in s.rho.iter().enumerate() {
            if !(1e-3..=2e4).contains(&rho) {
                continue;
            }
            let column = fine.column(rho);
            for (j, &kelvin) in s.t.iter().enumerate() {
                let k = s.index(j, i);
                // Tension, and the source's heat of stretched solid, are not for us.
                if s.p[k] < 0.0 || s.u[k] > 5e8 || (s.p[k] == 0.0 && kelvin < 600.0) {
                    continue;
                }
                let l = ours.look(rho, s.u[k]);
                let put = |to: &mut Tally, off: f64, theirs: f64, own: f64| {
                    to.all.push([off, rho, s.u[k], kelvin, theirs, own]);
                };
                put(
                    &mut p,
                    (l.pressure - s.p[k]).abs() / (s.p[k] + 1e9),
                    s.p[k],
                    l.pressure,
                );
                if rho < 100.0 && s.p[k] > 1e-3 {
                    put(
                        &mut thin,
                        (l.pressure / s.p[k] - 1.0).abs(),
                        s.p[k],
                        l.pressure,
                    );
                    if s.p[k] > 100.0 {
                        put(
                            &mut thick,
                            (l.pressure / s.p[k] - 1.0).abs(),
                            s.p[k],
                            l.pressure,
                        );
                    }
                }
                if kelvin >= 100.0 {
                    put(&mut t, (l.kelvin / kelvin - 1.0).abs(), kelvin, l.kelvin);
                }
                if kelvin >= 500.0 {
                    put(&mut warm, (l.kelvin / kelvin - 1.0).abs(), kelvin, l.kelvin);
                }
                if s.c[k] > 100.0 {
                    put(&mut c, (l.sound / s.c[k] - 1.0).abs(), s.c[k], l.sound);
                }
                let (state, melt) = column.at(s.u[k]);
                if s.phase[k] == Phase::Mist {
                    put(&mut v, (l.vapour - state.v).abs(), state.v, l.vapour);
                }
                if s.phase[k] == Phase::Mush {
                    put(&mut m, (l.melt - melt).abs(), melt, l.melt);
                }
                if kelvin >= 100.0 {
                    let own = ours.entropy(rho, s.u[k]);
                    put(&mut e, (own / s.s[k] - 1.0).abs(), s.s[k], own);
                }
            }
        }
        if std::env::var_os("BINS").is_some() {
            for r in [3000.0, 5000.0, 7000.0, 1e4, 1.4e4, 2.1e4] {
                for k in [200.0, 300.0, 500.0, 1000.0] {
                    let mut own: Vec<f64> = t
                        .all
                        .iter()
                        .filter(|a| a[1] > r / 1.45 && a[1] <= r && a[3] < k && a[3] > 0.6 * k)
                        .map(|a| a[0])
                        .collect();
                    own.sort_by(f64::total_cmp);
                    let at = |f: f64| {
                        own.get((own.len() as f64 * f) as usize)
                            .map_or(0.0, |x| 100.0 * x)
                    };
                    print!(
                        "  <{r:6.0} <{k:5.0} K {:5} half {:6.2}% 90: {:6.2}%",
                        own.len(),
                        at(0.5),
                        at(0.9)
                    );
                }
                println!();
            }
        }
        for t in [
            &mut p, &mut thin, &mut thick, &mut t, &mut warm, &mut c, &mut v, &mut m, &mut e,
        ] {
            t.say();
        }
    }
    if only.as_ref().is_none_or(|o| o == "water") {
        water(&Path::new(&from).join("aqua"))?;
    }
    Ok(())
}

/// Against the points of AQUA's own table of pressures and temperatures, but for those beside
/// a line between two phases, where AQUA mixes them; and against the IAPWS's saturation.
fn water(dir: &Path) -> std::io::Result<()> {
    println!("water");
    for t in [273.16, 373.1243, 647.096] {
        let x = boiling(t);
        println!(
            "  IAPWS at {t} K: {:.6e} Pa, {:?} kg/m3, {:?} J/kg, {:?} J/kg/K",
            x.p, x.rho, x.u, x.s
        );
    }
    let text = std::fs::read_to_string(dir.join("pt.dat"))?;
    let all: Vec<Vec<f64>> = text
        .lines()
        .skip(19)
        .map(|l| {
            l.split_whitespace()
                .map_while(|w| w.parse().ok())
                .collect::<Vec<f64>>()
        })
        .filter(|l| l.len() == 11)
        .collect();
    let many = all.iter().take_while(|l| l[0] == all[0][0]).count();
    let mut p = Tally::new("pressure, of p + 1 GPa");
    let mut thin = Tally::new("pressure, below 100 kg/m3");
    let mut t = Tally::new("temperature");
    let mut c = Tally::new("sound");
    let mut e = Tally::new("entropy");
    let mut m = Tally::new("melted where it is not, or not");
    for (n, l) in all.iter().enumerate() {
        let [press, kelvin, rho, _, s, u, sound] = l[..7] else {
            continue;
        };
        let id = l[10] as i32;
        let same = |k: Option<usize>| {
            k.and_then(|k| all.get(k))
                .is_some_and(|o| o[10] as i32 == id)
        };
        let clean = same(n.checked_sub(many)) && same(Some(n + many));
        if !(1e-3..=1e4).contains(&rho) || u > 2e8 || !clean {
            continue;
        }
        let o = WATER.look(rho, u);
        let put = |to: &mut Tally, off: f64, theirs: f64, own: f64| {
            to.all.push([off, rho, u, kelvin, theirs, own]);
        };
        put(
            &mut p,
            (o.pressure - press).abs() / (press + 1e9),
            press,
            o.pressure,
        );
        if rho < 100.0 {
            put(
                &mut thin,
                (o.pressure / press - 1.0).abs(),
                press,
                o.pressure,
            );
        }
        put(&mut t, (o.kelvin / kelvin - 1.0).abs(), kelvin, o.kelvin);
        put(&mut c, (o.sound / sound - 1.0).abs(), sound, o.sound);
        let own = WATER.entropy(rho, u);
        put(&mut e, (own / s - 1.0).abs(), s, own);
        let melt = f64::from(u8::from(id > 0));
        put(&mut m, (o.melt - melt).abs(), melt, o.melt);
    }
    for t in [&mut p, &mut thin, &mut t, &mut c, &mut m, &mut e] {
        t.say();
        if std::env::var_os("BINS").is_some() {
            t.bins();
        }
    }
    let mut v = Tally::new("share of vapour, IAPWS");
    let mut q = Tally::new("pressure of vapour, IAPWS");
    let zero = WATER.heat_at(1.0, 273.3) - {
        let x = boiling(273.3);
        let y = (1.0 - 1.0 / x.rho[0]) / (1.0 / x.rho[1] - 1.0 / x.rho[0]);
        x.u[0] + (x.u[1] - x.u[0]) * y
    };
    for k in 1..100 {
        let x = boiling(273.3 + (647.0 - 273.3) * f64::from(k) / 100.0);
        for j in 1..60 {
            let rho = 1e-2 * (0.98 * x.rho[0] / 1e-2f64).powf(f64::from(j) / 60.0);
            let y = (1.0 / rho - 1.0 / x.rho[0]) / (1.0 / x.rho[1] - 1.0 / x.rho[0]);
            if y >= 1.0 {
                continue;
            }
            let u = zero + x.u[0] + (x.u[1] - x.u[0]) * y;
            let o = WATER.look(rho, u);
            v.all.push([(o.vapour - y).abs(), rho, u, x.t, y, o.vapour]);
            q.all
                .push([(o.pressure / x.p - 1.0).abs(), rho, u, x.t, x.p, o.pressure]);
        }
    }
    v.say();
    q.say();
    Ok(())
}
