use sottomano_toml_config::Config;
use sottomano_widget_scenes::showcase_program::ShowcaseProgram;

fn main() -> Result<(), iced_winit::Error> {
    let program = ShowcaseProgram::interactive(&Config::default());
    iced_winit::run(iced_tester::attach(program))
}
