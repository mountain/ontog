//! Compare to unmodified W1, already checked against native proposals in sampling.rs.
use ontog::PyRandom;
use ontog_w1::Lab;
use std::io::Result;

#[test]
fn scoped_proposals_do_not_change_the_random_stream() -> Result<()> {
    let lab = Lab::load("target/scene")?;
    let mut draws = 0;
    for seed in 0..1000 {
        let mut a = PyRandom::new(seed);
        let mut b = a.clone();
        let (expected, n, mut flat) = lab.generate("ward", &mut a, 100)?;
        let (pair, count, mut board) = lab.generate_board("day-2", &mut b, 100)?;
        assert_eq!(expected, pair);
        assert_eq!(n, count);
        assert_eq!(board.opened(), 1);
        assert_eq!(a.state(), b.state());
        draws += n;
        let conclusion = board.get("day-2", "conclusion")?;
        assert_eq!(conclusion, flat.get("conclusion")?);
        let why = board.explain("day-2")?;
        let mut opposite = lab.board("en", &pair[1])?;
        assert_eq!(why, opposite.explain("day-2")?);
        let name = board.get("day-2", "question")?.one(&[], "b")?.to_owned();
        board.put("cover", "day-2", "cover", &name)?;
        assert_eq!(board.get("day-2", "conclusion")?.rows.len(), 1);
        board.delete("cover")?;
        assert_eq!(board.explain("day-2")?, why);
        assert_eq!(lab.draw(&mut a)?, lab.draw(&mut b)?);
        assert_eq!(a.state(), b.state());
    }
    println!("Scoped generation matched 1000 first hits, states and continuations from {draws} full draws.");
    // No roster means no unique answer on this night. Exhaust exactly the
    // requested budget without a random tiebreak or an extra draw.
    let mut a = PyRandom::new(24);
    let mut b = a.clone();
    for _ in 0..32 {
        lab.draw(&mut a)?;
    }
    let err = lab.generate_board("night-2", &mut b, 32).err().unwrap();
    assert!(err.to_string().contains("budget exhausted"));
    assert_eq!(a.state(), b.state());
    assert!(lab.generate_board("unknown", &mut b, 32).is_err());
    assert_eq!(a.state(), b.state());
    Ok(())
}
