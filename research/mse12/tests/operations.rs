use ontog_finite::{Collection, Program};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::io;

fn row(fields: &[&str]) -> Vec<String> {
    fields.iter().map(|s| s.to_string()).collect()
}

fn check_width(c: &mut Collection) {
    let before = c.rows.clone();
    for width in [c.keys.len() - 1, c.keys.len() + 1] {
        assert!(c.write(vec!["x".into(); width]).is_err());
        assert_eq!(c.rows, before);
    }
}

#[test]
fn list_and_stack_preserve_every_occurrence_at_opposite_ends() -> io::Result<()> {
    let p = Program::load(".")?;
    for (name, stack) in [("items.list", false), ("items.stack", true)] {
        let mut c = p.collection("numbers", name)?;
        let other = p.collection("numbers", name)?;
        let mut model = VecDeque::from(["12", "7", "12", "9"].map(|v| row(&["1", v])));
        check_width(&mut c);
        for v in ["3", "12", "12"] {
            let entry = row(&["1", v]);
            assert!(c.write(entry.clone())?);
            model.push_back(entry);
        }
        while !model.is_empty() {
            let next = if stack {
                model.pop_back()
            } else {
                model.pop_front()
            };
            assert_eq!(c.find(&[]), next.as_deref());
            assert_eq!(c.remove(&[]), next);
        }
        assert!(c.find(&[]).is_none() && c.remove(&[]).is_none());
        assert_eq!(other.rows.len(), 4);
        assert_eq!(*other, *p.collection("numbers", name)?);
    }
    Ok(())
}

#[test]
fn set_identity_uses_the_complete_row() -> io::Result<()> {
    let p = Program::load(".")?;
    let mut c = p.collection("numbers", "items.set")?;
    let mut model = BTreeSet::from(["12", "7", "9"].map(|v| row(&["1", v])));
    assert_eq!(c.rows.len(), model.len());
    check_width(&mut c);
    for (add, key) in [
        (true, ["1", "12"]),
        (true, ["2", "12"]),
        (false, ["1", "12"]),
        (false, ["1", "12"]),
        (true, ["1", "12"]),
    ] {
        if add {
            assert_eq!(c.write(row(&key))?, model.insert(row(&key)));
        } else {
            assert_eq!(c.remove(&key), model.take(&row(&key)));
        }
        assert_eq!(c.find(&key), model.get(&row(&key)).map(Vec::as_slice));
        assert_eq!(c.rows.iter().cloned().collect::<BTreeSet<_>>(), model);
        assert_eq!(c.rows.len(), model.len());
    }
    Ok(())
}

#[test]
fn updating_a_city_is_local_to_its_key_and_instance() -> io::Result<()> {
    let p = Program::load(".")?;
    let mut c = p.collection("numbers", "cities.map")?;
    let other = p.collection("numbers", "cities.map")?;
    check_width(&mut c);
    let key = ["jiangsu", "Suzhou"];
    let changed = row(&["jiangsu", "Suzhou", "苏州市"]);
    assert!(c.insert(changed.clone()).is_err());
    assert_eq!(*c, *other);
    assert!(c.write(changed.clone())?);
    assert!(c.write(changed.clone())?); // A replacement even with the same value.
    assert_eq!(c.rows.len(), 3);
    assert_eq!(c.find(&key), Some(changed.as_slice()));
    assert_eq!(c.find(&["anhui", "Suzhou"]).unwrap()[2], "宿州");
    assert_eq!(c.find(&["jiangsu", "Nanjing"]).unwrap()[2], "南京");
    assert_eq!(c.remove(&key), Some(changed));
    assert!(c.find(&key).is_none() && c.remove(&key).is_none());
    assert_eq!(other.find(&key).unwrap()[2], "苏州");
    let args = [("province", "jiangsu"), ("english", "Suzhou")];
    assert_eq!(
        p.run("numbers", "city", &args)?.table.column("zh")?,
        ["苏州"]
    );
    Ok(())
}

#[test]
fn empty_runtime_prototypes_follow_their_declared_operations() -> io::Result<()> {
    let p = Program::load(".")?;
    let mut tasks = p.collection("primitives", "tasks")?;
    assert!(tasks.find(&[]).is_none() && tasks.remove(&[]).is_none());
    for id in ["0", "1"] {
        assert!(tasks.write(row(&[id, id, "query", "start", "0", "call"]))?);
    }
    for id in ["1", "0"] {
        assert_eq!(tasks.find(&[]).unwrap()[0], id);
        assert_eq!(tasks.remove(&[]).unwrap()[0], id);
    }
    for (name, width) in [("bindings", 2), ("registers", 2), ("returns", 1)] {
        let mut c = p.collection("primitives", name)?;
        let mut model = BTreeMap::new();
        assert!(c.rows.is_empty());
        check_width(&mut c);
        for (id, role, value) in [
            ("1", "a", "7"),
            ("1", "b", "8"),
            ("2", "a", "7"),
            ("1", "a", "9"),
        ] {
            let fields = if width == 1 {
                row(&[id, value, "each", "end"])
            } else {
                row(&[id, role, value])
            };
            let key = [id, role][..width].to_vec();
            assert!(c.write(fields.clone())?);
            model.insert(key.clone(), fields);
            assert_eq!(c.find(&key), model.get(&key).map(Vec::as_slice));
            assert_eq!(c.rows.len(), model.len());
        }
        for (key, value) in model {
            assert_eq!(c.remove(&key), Some(value));
            assert!(c.find(&key).is_none() && c.remove(&key).is_none());
        }
        assert!(c.rows.is_empty());
    }
    Ok(())
}
