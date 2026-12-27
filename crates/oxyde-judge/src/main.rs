//! Corrige une demande JSON lue sur l'entrée standard.
//!
//! Usage : `oxyde-judge <dossier des images> < demande.json`
//!
//! Codes de sortie : 0 si un verdict est rendu, 1 en cas de panne d'Oxyde,
//! 2 si la demande est refusée.

use std::{
    env,
    error::Error,
    io::{self, Read},
    path::Path,
    process::ExitCode,
};

use oxyde_firecracker::{Assets, FirecrackerSandbox};
use oxyde_judge::{judge::Judge, policy::Policy, report::Report, request::Request};

const MAX_REQUEST_BYTES: u64 = 16 * 1_024 * 1_024;

fn main() -> ExitCode {
    let request = match read_request() {
        Ok(request) => request,
        Err(error) => return fail(2, &*error),
    };
    let report = match grade(&request) {
        Ok(report) => report,
        Err((code, error)) => return fail(code, &*error),
    };
    match serde_json::to_string_pretty(&report) {
        Ok(json) => println!("{json}"),
        Err(error) => return fail(1, &error),
    }
    match report.incident {
        Some(incident) => fail(1, &incident),
        None => ExitCode::SUCCESS,
    }
}

fn read_request() -> Result<Request, Box<dyn Error>> {
    let mut json = Vec::new();
    io::stdin()
        .take(MAX_REQUEST_BYTES + 1)
        .read_to_end(&mut json)?;
    if json.len() as u64 > MAX_REQUEST_BYTES {
        return Err("demande trop volumineuse".into());
    }
    Ok(serde_json::from_slice(&json)?)
}

fn grade(request: &Request) -> Result<Report, (u8, Box<dyn Error>)> {
    let directory = env::args_os()
        .nth(1)
        .ok_or((2, "usage : oxyde-judge <dossier des images>".into()))?;
    let assets = Assets::in_directory(Path::new(&directory));
    let sandbox = FirecrackerSandbox::new(assets).map_err(|error| (1, error.into()))?;
    Judge::new(sandbox, Policy::default())
        .judge(request)
        .map_err(|error| (2, error.into()))
}

fn fail(code: u8, error: &dyn Error) -> ExitCode {
    eprintln!("oxyde-judge : {error}");
    ExitCode::from(code)
}
