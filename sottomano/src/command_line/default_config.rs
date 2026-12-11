use sottomano_toml_config::default_config_toml;
use toml::ser;

pub fn print() -> Result<(), ser::Error> {
    std::print!("{}", default_config_toml()?);
    Ok(())
}
