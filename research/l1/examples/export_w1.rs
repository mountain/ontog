//! Replay a WD1 edit log on a real W1 board and export selected relation columns.
//! This adapter has no scoring, filtering or preference logic.
use ontog_finite::encode;
use ontog_w1::Lab;
use ontog_wd1::Table;
use std::{
    collections::BTreeMap,
    fs,
    io::{Error, Result},
    path::Path,
};

const ZH: &str = "小张是比小李更好的外科医生，所以 _ 总是得到更容易处理的医疗案例。";
const EN: &str =
    "Xiao Zhang is a much better surgeon than Xiao Li, so _ always gets the easier cases.";

fn read(name: &str) -> Result<Table> {
    Table::parse(
        name,
        &fs::read_to_string(Path::new("data/ward").join(name))?,
    )
}

fn replay(lab: &Lab, language: &str, question: &str) -> Result<BTreeMap<String, Table>> {
    let mut board = lab.board(language, question)?;
    let edits = read("ward-snapshots.relation")?;
    let exports = read("ward-exports.relation")?;
    let mut saved = BTreeMap::new();
    for row in &exports.rows {
        let columns = format!("{{scene:scene}}｜{}", row[2]);
        let dst = Table::parse("snapshot.relation", &columns)?;
        if saved.insert(row[1].clone(), dst).is_some() {
            return Err(Error::other("duplicate export target"));
        }
    }
    for edit in &edits.rows {
        let [snapshot, shift, op, id, event, person] = &edit[..] else {
            return Err(Error::other("unexpected snapshot record"));
        };
        let applied = match op.as_str() {
            "put" => board.put(id, shift, event, person)?,
            "delete" => board.delete(id)?,
            "read" => true,
            _ => return Err(Error::other("unknown edit")),
        };
        if !applied {
            return Err(Error::other("edit had no effect"));
        }
        for export in &exports.rows {
            let t = board.get(shift, &export[0])?;
            let dst = saved.get_mut(&export[1]).unwrap();
            let columns = dst.keys[1..]
                .iter()
                .map(|k| {
                    t.keys
                        .iter()
                        .position(|col| col == k)
                        .ok_or_else(|| Error::other(format!("missing {:?} in {}", k, export[0])))
                })
                .collect::<Result<Vec<_>>>()?;
            for row in &t.rows {
                let mut out = vec![snapshot.clone()];
                out.extend(columns.iter().map(|&j| row[j].clone()));
                dst.rows.push(out);
            }
        }
    }
    Ok(saved)
}

fn main() -> Result<()> {
    let lab = Lab::load("../w1/target/scene")?;
    let tables = replay(&lab, "zh", ZH)?;
    assert_eq!(tables, replay(&lab, "en", EN)?);
    let out = Path::new("target/deployment/data/ward");
    fs::create_dir_all(out)?;
    for (name, table) in tables {
        if !name.starts_with("ward-") || !name.bytes().all(|b| b.is_ascii_lowercase() || b == b'-')
        {
            return Err(Error::other("invalid export name"));
        }
        fs::write(out.join(format!("{name}.relation")), encode(&table)?)?;
    }
    Ok(())
}
