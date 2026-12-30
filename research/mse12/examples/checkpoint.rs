//! Time saves and restores separately from ordinary execution. Also inspect
//! each live relation after every step in an independent untimed evaluation.
use ontog_finite::Program;
use std::{env, fs, io, time::Instant};

fn main() -> io::Result<()> {
    let p = Program::load(".")?;
    let base = env::current_dir()?
        .join("target")
        .join(format!("inspection-{}", std::process::id()));
    fs::create_dir(&base)?;
    println!("query\tinput\tsteps\tmax_tasks\tmax_bindings\tmax_registers\tmax_returns\tmax_results\tpause_step\tbytes\tsaves\tmedian_save_us\tmedian_load_us");
    for (q, k, v, cut) in [
        ("divisors", "n", "360", 413),
        ("divisor-count", "n", "360", 413),
        ("largest-prime", "limit", "100", 14471),
        ("nearest-prime", "limit", "100", 277),
        ("has-divisor", "n", "360", 4),
        ("has-divisor", "n", "1000000", 4),
        ("divisor-count", "n", "3600", 413),
    ] {
        let mut s = p.start("numbers", q, &[(k, v)])?;
        let mut peaks = [0; 5];
        let mut steps = 0;
        loop {
            for (peak, name) in
                peaks
                    .iter_mut()
                    .zip(["tasks", "bindings", "registers", "returns", "results"])
            {
                *peak = (*peak).max(s.relation(name)?.rows.len());
            }
            steps += 1;
            if s.advance(1)? {
                break;
            }
        }
        let expected = s.finish()?;
        let mut s = p.start("numbers", q, &[(k, v)])?;
        assert!(!s.advance(cut)?);
        let mut write = vec![];
        let mut load = vec![];
        let mut bytes = 0;
        const N: usize = 21;
        for i in 0..=N {
            let dest = base.join(i.to_string());
            let t = Instant::now();
            s.save(&dest)?;
            let save = t.elapsed().as_nanos();
            let t = Instant::now();
            let restored = p.restore(&dest)?;
            let read = t.elapsed().as_nanos();
            if i == 0 {
                for entry in fs::read_dir(&dest)? {
                    bytes += entry?.metadata()?.len();
                }
            } else {
                write.push(save);
                load.push(read);
            }
            fs::remove_dir_all(&dest)?;
            if i == 0 || i == N {
                let got = restored.finish()?;
                assert_eq!(got.table, expected.table);
                assert_eq!(got.stats.work, expected.stats.work);
                assert_eq!(got.stats.laws, expected.stats.laws);
                assert_eq!(got.stats.stops, expected.stats.stops);
                assert_eq!(got.stats.visits, expected.stats.visits);
            }
        }
        write.sort_unstable();
        load.sort_unstable();
        let [tasks, bindings, registers, returns, results] = peaks;
        println!("{q}\t{v}\t{steps}\t{tasks}\t{bindings}\t{registers}\t{returns}\t{results}\t{cut}\t{bytes}\t{N}\t{:.3}\t{:.3}",write[N/2] as f64/1000.,load[N/2] as f64/1000.);
    }
    fs::remove_dir(base)
}
