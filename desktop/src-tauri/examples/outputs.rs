//! Lists the sound outputs the app would offer. Plays nothing.

fn main() -> Result<(), String> {
    for o in dithappens::audio::outputs()? {
        println!("{:?} default={} radio={}", o.name, o.default, o.maybe_radio);
    }
    Ok(())
}
