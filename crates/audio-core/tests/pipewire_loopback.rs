//! Run with scripts/test-pipewire.sh, never against the user's session.
#![cfg(target_os = "linux")]

use anyhow::Result;
use audio_core::{
    bus::sine,
    input::{AudioInput, PipeWireInput},
    output::{AudioOutput, PipeWireOutput},
    BusFormat,
};
use std::{thread::sleep, time::Duration};

#[test]
#[ignore = "requires a private PipeWire graph"]
fn private_loopback() -> Result<()> {
    assert_eq!(std::env::var("PIPEWIRE_REMOTE").as_deref(), Ok("wag-test"));
    let target = "wag-soak-sink";
    let fmt = BusFormat::default();
    let tone = sine(fmt, 400., 10, 0.1);
    for pass in 1..=3 {
        let mut output = PipeWireOutput::new(target, fmt.rate, fmt.channels);
        let mut monitor = PipeWireInput::new("wag-soak-source", fmt.rate, fmt.channels);
        output.start()?;
        monitor.start()?;
        let mut buf = [0.; 4096];
        let mut audible = 0;
        let mut crossings = 0;
        let mut prev = 0.;
        for _ in 0..120 {
            output.push(&tone)?;
            sleep(Duration::from_millis(10));
            let n = monitor.read(&mut buf)?;
            for &x in buf[..n].iter().step_by(2) {
                assert!(x.is_finite() && x.abs() <= 1.);
                audible += usize::from(x.abs() > 0.005);
                crossings += usize::from(prev <= 0. && x > 0.);
                prev = x;
            }
        }
        monitor.stop();
        output.stop();
        eprintln!("pass={pass} audible_frames={audible} positive_crossings={crossings}");
        assert!(audible > 32_000 && (350..540).contains(&crossings));
    }
    // Policy must not silently reroute a lost endpoint to the working sink.
    let mut missing = PipeWireOutput::new("wag-missing", fmt.rate, fmt.channels);
    assert!(missing.start().is_err());
    let mut missing_input = PipeWireInput::new("wag-missing", fmt.rate, fmt.channels);
    assert!(missing_input.start().is_err());
    Ok(())
}
