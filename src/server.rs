use crate::{
    command, new_rng,
    wire::{Wire, MAX_FIELDS, MAX_FRAME},
    Result,
};
use ontog::{Engine, PyRandom};
use std::{
    io::{self, Read, Write},
    net::{TcpListener, TcpStream},
    sync::Arc,
    thread,
    time::Duration,
};

const CLIENT_LIMIT: usize = 64;
const INPUT_LIMIT: usize = 1024 * 1024;
const FLUSH_AT: usize = 64 * 1024;

fn reply(engine: &Engine, request: &[&[u8]], rng: &mut PyRandom) -> Result<Vec<String>> {
    if request.len() > 6 {
        return Err("too many arguments".into());
    }
    let request = request
        .iter()
        .map(|b| std::str::from_utf8(b))
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let out = command(engine, &request, rng)?;
    // Keep checkpoints resubmittable on all three protocols, including
    // command, optional budget and framing overhead.
    if matches!(request.first(), Some(&"run" | &"trace"))
        && out.get(1).map(String::as_str) == Some("未完成")
        && out[2].len() + out[3].len() + 256 > INPUT_LIMIT
    {
        return Err("checkpoint exceeds network input limit; use the local engine".into());
    }
    // The wire encoders assume a bounded frame. 16 bytes comfortably covers
    // every supported length prefix and suffix, including the outer header.
    if out.len() > MAX_FIELDS
        || out
            .iter()
            .fold(16usize, |n, s| n.saturating_add(16 + s.len()))
            > MAX_FRAME
    {
        return Err("reply too large".into());
    }
    Ok(out)
}

fn session(mut stream: TcpStream, engine: &Engine, wire: Wire) -> Result<()> {
    stream.set_nodelay(true)?;
    let deadline = Some(Duration::from_secs(120));
    stream.set_read_timeout(deadline)?;
    stream.set_write_timeout(deadline)?;
    let mut rng = new_rng();
    let mut rx = vec![0u8; 16384];
    let mut tx = Vec::with_capacity(16384);
    let mut used = 0;
    loop {
        if used == rx.len() {
            if used >= INPUT_LIMIT {
                return Err("request too large".into());
            }
            rx.resize((used * 2).min(INPUT_LIMIT), 0);
        }
        let n = match stream.read(&mut rx[used..]) {
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            r => r?,
        };
        if n == 0 {
            return if used == 0 {
                Ok(())
            } else {
                Err("incomplete request".into())
            };
        }
        used += n;
        let mut off = 0;
        let mut fields = Vec::with_capacity(6);
        while off < used {
            let size = match wire.decode(&rx[off..used], &mut fields) {
                Ok(Some(size)) => size,
                Ok(None) => break,
                Err(e) => {
                    stream.write_all(&tx)?;
                    return Err(e.into());
                }
            };
            let result = reply(engine, &fields, &mut rng)
                .unwrap_or_else(|e| vec!["err".to_string(), e.to_string()]);
            wire.encode(
                &result.iter().map(String::as_bytes).collect::<Vec<_>>(),
                &mut tx,
            );
            off += size;
            if tx.len() >= FLUSH_AT {
                stream.write_all(&tx)?;
                tx.clear();
            }
        }
        if !tx.is_empty() {
            stream.write_all(&tx)?;
            tx.clear();
        }
        rx.copy_within(off..used, 0);
        used -= off;
    }
}

pub(super) fn serve(engine: Engine, address: &str, wire: Wire) -> Result<()> {
    let engine = Arc::new(engine);
    let listener = TcpListener::bind(address)?;
    println!("{}", listener.local_addr()?);
    io::stdout().flush()?;
    for stream in listener.incoming() {
        let stream = match stream {
            Ok(s) => s,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e.into()),
        };
        // The accept loop owns one reference. Each connection owns exactly one more.
        if Arc::strong_count(&engine) > CLIENT_LIMIT {
            continue;
        }
        let shared = Arc::clone(&engine);
        if let Err(err) = thread::Builder::new().spawn(move || {
            if let Err(e) = session(stream, &shared, wire) {
                eprintln!("client closed ({e})")
            }
        }) {
            eprintln!("cannot start client thread ({err})")
        }
    }
    Ok(())
}

#[cfg(test)]
mod checkpoint_tests {
    use super::*;
    #[test]
    fn cannot_send_back_an_oversize_checkpoint() {
        let dir = std::env::temp_dir().join(format!("ontog-grow-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        for (table, data) in [
            (
                "dispatch",
                "{relation:r}｜{{r}-rule:t}\n{relation:r}｜{{r}-rule:t}\n",
            ),
            ("relation", "增长\nGrow\n"),
            ("grow-rule", "甲\n增长｜甲甲\n"),
        ] {
            std::fs::write(dir.join(format!("{table}.txt")), data).unwrap();
        }
        let g = Engine::from_dir(&dir).unwrap();
        std::fs::remove_dir_all(dir).unwrap();
        let mut rng = PyRandom::new(0);
        let err = reply(
            &g,
            &[b"run", "增长".as_bytes(), "甲".as_bytes(), b"400000"],
            &mut rng,
        )
        .unwrap_err();
        assert!(err.to_string().contains("checkpoint"));
        assert_eq!(reply(&g, &[b"ping"], &mut rng).unwrap(), ["ok", "pong"]);
    }
}
