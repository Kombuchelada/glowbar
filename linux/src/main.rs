use std::process::ExitCode;

use glowbar::cli::{self, Command};
use glowbar::controller::{Controller, LightingError};
use glowbar::hidraw::{self, ControllerNode, HidrawDevice};
use glowbar::protocol::Effect;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match cli::parse(&args).and_then(|command| run(command).map_err(|error| error.to_string())) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

fn controllers() -> Result<Vec<ControllerNode>, LightingError> {
    let nodes = hidraw::find_controllers().map_err(|error| LightingError::Io("looking for controllers", error))?;
    if nodes.is_empty() { Err(LightingError::NoController) } else { Ok(nodes) }
}

fn open_first() -> Result<(ControllerNode, Controller<HidrawDevice>), LightingError> {
    let node = controllers()?.swap_remove(0);
    let device = HidrawDevice::open(&node)?;
    Ok((node, Controller::new(device)))
}

fn run(command: Command) -> Result<(), LightingError> {
    match command {
        Command::Effects => {
            for effect in Effect::ALL {
                println!("{}\t{}", effect.id(), effect.display_name());
            }
        }
        Command::List => {
            for node in controllers()? {
                println!("{}\t{}", node.path.display(), node.name);
            }
        }
        Command::Info => {
            let (node, mut controller) = open_first()?;
            let info = controller.read_info()?;
            let product = if info.product_string.is_empty() { &node.name } else { &info.product_string };
            println!("Product:     {product}");
            println!("Firmware:    {}", info.firmware_version());
            println!("FO series:   {}", if info.is_fo_series() { "yes" } else { "no" });
            println!("Chip ID:     0x{:x}", info.chip_id);
        }
        Command::Set(settings) => {
            let (_, mut controller) = open_first()?;
            controller.apply(&settings)?;
            println!("Applied {}", settings.effect.display_name());
        }
    }
    Ok(())
}
