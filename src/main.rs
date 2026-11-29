fn main() -> runnerctl::Result<()> {
    let _config = runnerctl::Config::load()?;
    println!("Hello, world!");
    Ok(())
}
