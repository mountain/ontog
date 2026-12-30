mod export;
mod world;
use std::{env, path::Path};
use world::{Result, World};
fn main() -> Result<()> {
    let args: Vec<String> = env::args().skip(1).collect();
    let a: Vec<_> = args.iter().map(|s| s.as_str()).collect();
    let mut w = World::load(".")?;
    let output = match a.as_slice() {
        ["ask", lang, text] => w.ask(text, lang)?,
        ["opposite", x] => serde_json::json!(export::opposite(&w.bundle, x)?),
        ["build", n, dest] => export::export(&mut w, n.parse()?, Path::new(dest))?,
        _ => {
            return Err(
                "usage: number-world ask zh|en QUESTION | opposite N | build N NEW_DIR".into(),
            )
        }
    };
    println!("{}", serde_json::to_string_pretty(&output)?);
    Ok(())
}
