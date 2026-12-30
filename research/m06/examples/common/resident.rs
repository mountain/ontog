//! Retain exactly one warmed deployment or leave the math process alone.
use std::io::{Error, Result};

pub enum Resident {
    Math,
    M05(ontog_m05::Machine),
    M06(ontog_m06::Machine),
}

impl Resident {
    pub fn load(arm: &str) -> Result<Self> {
        let state = match arm {
            "math" => Self::Math,
            "m05" => Self::M05(ontog_m05::Machine::load(
                concat!(env!("CARGO_MANIFEST_DIR"), "/../m05/target/deployment"),
                "examples",
            )?),
            "m06" => Self::M06(ontog_m06::Machine::load(
                concat!(env!("CARGO_MANIFEST_DIR"), "/target/deployment"),
                "examples",
            )?),
            _ => return Err(Error::other("unknown benchmark arm")),
        };
        // Drop the proof trace in both arms, keeping only a warmed machine.
        match &state {
            Self::Math => {}
            Self::M05(m) => {
                let r = m.verify("test")?;
                if !r.valid {
                    return Err(Error::other(format!("{arm} warm-up failed: {}", r.reason)));
                }
            }
            Self::M06(m) => {
                let r = m.verify("test")?;
                if !r.valid {
                    return Err(Error::other(format!("{arm} warm-up failed: {}", r.reason)));
                }
            }
        }
        Ok(state)
    }

    pub fn arm(&self) -> &'static str {
        match self {
            Self::Math => "math",
            Self::M05(_) => "m05",
            Self::M06(_) => "m06",
        }
    }
}
