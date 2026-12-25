//! `hul-snap`: saves the head unit screen as a PNG, optionally after tapping it.

use std::error::Error;
use std::fs::File;
use std::path::PathBuf;
use std::process::exit;
use std::thread;
use std::time::Duration;

use hul_display_client::{Endpoint, Screen};
use hul_display_proto::{InputEvent, Phase};
use lexopt::prelude::*;

const USAGE: &str = "\
hul-snap [--socket PATH] [--tap X,Y]... [--timeout SECONDS] OUT.png

Waits for the first frame. Each --tap touches the screen and waits for it to change.";

fn point(s: &str) -> Option<(i32, i32)> {
    let (x, y) = s.split_once(',')?;
    Some((x.parse().ok()?, y.parse().ok()?))
}

fn main() -> Result<(), Box<dyn Error>> {
    let (mut socket, mut out) = (PathBuf::from("/run/hul/display.sock"), None::<PathBuf>);
    let (mut taps, mut timeout) = (Vec::new(), 20);
    let mut args = lexopt::Parser::from_env();
    while let Some(arg) = args.next()? {
        match arg {
            Long("socket") => socket = args.value()?.into(),
            Long("tap") => taps.push(point(&args.value()?.string()?).ok_or("--tap wants X,Y")?),
            Long("timeout") => timeout = args.value()?.parse()?,
            Short('h') | Long("help") => {
                println!("{USAGE}");
                return Ok(());
            }
            Value(v) if out.is_none() => out = Some(v.into()),
            _ => return Err(arg.unexpected().into()),
        }
    }
    let out = out.ok_or(USAGE)?;
    thread::spawn(move || {
        thread::sleep(Duration::from_secs(timeout));
        eprintln!("hul-snap: the screen did not change within {timeout} s");
        exit(1);
    });

    let (mut frames, mut inputs) = Endpoint::Socket(socket).connect()?;
    let mut screen = Screen::default();
    let mut next = || -> Result<(), Box<dyn Error>> {
        screen.apply(&frames.next_band()?.ok_or("the display hub closed the connection")?);
        Ok(())
    };
    next()?;
    for (x, y) in taps {
        for phase in [Phase::Down, Phase::Up] {
            inputs.send(InputEvent::Touch { x, y, phase })?;
        }
        next()?;
    }
    screen.save_png(File::create(out)?)?;
    Ok(())
}
