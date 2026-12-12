//! msemu as a loadable core library: exports both libretro (`retro_*`) and emuforge C
//! (`emuforge_*`) interfaces over the core that msemu's app plays.

use std::path::Path;

use forge_c::forge_app::files;
use forge_c::{Assets, Identity};

const ASSETS: Assets = Assets {
    system_id: "sms",
    system_name: "Sega Master System / Game Gear",
    controller_svg: Some(include_str!("../../../assets/controller/msemu-controller.svg")),
    controller_layout: Some(include_str!("../../../assets/controller/msemu-layout.toml")),
    icon_png: Some(include_bytes!("../../../packaging/linux/msemu.png")),
    license: "MPL-2.0",
    repository: "emuforge/msemu",
    identify: Some(identify),
};

fn identify(path: &Path) -> Result<Identity, String> {
    let (data, _) = msemu::read(path)?;
    Ok(Identity { id: files::game_id(&data), ..Identity::default() })
}

forge_libretro::export!(msemu::CORE);
forge_c::export!(msemu::CORE, ASSETS);
