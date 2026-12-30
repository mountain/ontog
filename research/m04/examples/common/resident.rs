//! Retain exactly one warmed deployment or leave the math process alone.
use std::io::{Error, Result};

pub enum Resident {
    Math,
    M03(ontog_m03::Machine),
    M04(ontog_m04::Machine),
}

impl Resident {
    pub fn load(arm: &str) -> Result<Self> {
        let state = match arm {
            "math" => Self::Math,
            "m03" => Self::M03(ontog_m03::Machine::load(
                concat!(env!("CARGO_MANIFEST_DIR"), "/../m03/target/deployment"),
                "examples",
            )?),
            "m04" => Self::M04(ontog_m04::Machine::load(
                concat!(env!("CARGO_MANIFEST_DIR"), "/target/deployment"),
                "examples",
            )?),
            _ => return Err(Error::other("unknown benchmark arm")),
        };
        let report = match &state {
            Self::Math => return Ok(state),
            Self::M03(m) => {
                let r = m.verify("test")?;
                (r.valid, r.reason)
            }
            Self::M04(m) => {
                let r = m.verify("test")?;
                (r.valid, r.proof.reason)
            }
        };
        if !report.0 {
            return Err(Error::other(format!("{arm} warm-up failed: {}", report.1)));
        }
        Ok(state)
    }

    pub fn arm(&self) -> &'static str {
        match self {
            Self::Math => "math",
            Self::M03(_) => "m03",
            Self::M04(_) => "m04",
        }
    }
}
