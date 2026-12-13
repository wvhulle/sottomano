use sottomano_surfaces::glyph_icons::phosphor::{Phosphor, Weight};
use sottomano_system_readings::home_assistant_entities::{
    EntityIcon, HomeEntity,
    entity_controls::{EntityControl, LevelKind, TriggerKind, entity_domain},
};

const MATERIAL_ICON_PREFIX: &str = "mdi:";
const MATERIAL_VARIANT_SUFFIXES: [&str; 6] =
    ["-outline", "-variant", "-on", "-off", "-group", "-multiple"];

fn same_meaning_glyph(material_name: &str) -> Option<Phosphor> {
    let glyph = match material_name {
        "desk-lamp" | "floor-lamp" | "floor-lamp-dual" | "lamps" => Phosphor::Lamp,
        "ceiling-light" | "chandelier" | "ceiling-fan-light" | "outdoor-lamp" => {
            Phosphor::LampPendant
        }
        "floor-lamp-torchiere"
        | "wall-sconce"
        | "wall-sconce-flat"
        | "wall-sconce-round"
        | "light-flood-up" => Phosphor::SunHorizon,
        "light-recessed" | "vanity-light" | "dome-light" | "globe-light" => Phosphor::SunDim,
        "spotlight" | "track-light" | "light-flood-down" | "lightbulb-spot" => Phosphor::Headlights,
        "spotlight-beam" => Phosphor::Flashlight,
        "lightbulb-cfl"
        | "lightbulb-cfl-spiral"
        | "lightbulb-fluorescent-tube"
        | "lightbulb-variant" => Phosphor::LightbulbFilament,
        "led-strip" => Phosphor::LineSegments,
        "string-lights" | "party-popper" => Phosphor::Confetti,
        "lava-lamp" | "candle" => Phosphor::Flame,
        "post-lamp" | "coach-lamp" => Phosphor::Lighthouse,
        "bookshelf" => Phosphor::Books,
        "sofa" => Phosphor::Couch,
        "sofa-single" => Phosphor::Armchair,
        "bed-double" | "bed-king" | "bed-queen" | "bed-single" => Phosphor::Bed,
        "wardrobe" => Phosphor::Dresser,
        "chair-rolling" => Phosphor::OfficeChair,
        "table-furniture" => Phosphor::PicnicTable,
        "stove" => Phosphor::Oven,
        "pot-steam" => Phosphor::CookingPot,
        "silverware-fork-knife" => Phosphor::ForkKnife,
        "glass-wine" => Phosphor::Wine,
        "glass-cocktail" => Phosphor::Martini,
        "shower-head" => Phosphor::Shower,
        "television-classic" | "television-ambient-light" => Phosphor::TelevisionSimple,
        "speaker" => Phosphor::SpeakerHifi,
        "gamepad-variant" => Phosphor::GameController,
        "music" => Phosphor::MusicNotes,
        "piano" => Phosphor::PianoKeys,
        "guitar-acoustic" => Phosphor::Guitar,
        "cellphone" => Phosphor::DeviceMobile,
        "tablet" => Phosphor::DeviceTablet,
        "power-plug" | "power-socket-eu" => Phosphor::Plug,
        "flash" | "lightning-bolt" => Phosphor::Lightning,
        "ceiling-fan" => Phosphor::Fan,
        "fireplace" | "radiator" => Phosphor::Fire,
        "water" => Phosphor::Drop,
        "weather-windy" => Phosphor::Wind,
        "pine-tree" => Phosphor::TreeEvergreen,
        "palm-tree" => Phosphor::TreePalm,
        "sprout" => Phosphor::Plant,
        "pool" => Phosphor::SwimmingPool,
        "weather-sunny" => Phosphor::Sun,
        "weather-night" => Phosphor::MoonStars,
        "home" => Phosphor::House,
        "robot-vacuum" => Phosphor::Robot,
        "cctv" => Phosphor::SecurityCamera,
        "motion-sensor" => Phosphor::PersonSimpleWalk,
        "baby-face" => Phosphor::Baby,
        "paw" => Phosphor::PawPrint,
        _ => return None,
    };
    Some(glyph(Weight::Regular))
}

fn material_icon_glyph(icon_name: &str) -> Option<Phosphor> {
    let mut material_name = icon_name.strip_prefix(MATERIAL_ICON_PREFIX)?;
    loop {
        if material_name == "seal" {
            return None;
        }
        if let Some(glyph) = same_meaning_glyph(material_name) {
            return Some(glyph);
        }
        if let Some(glyph) = Phosphor::named(material_name, Weight::Regular) {
            return Some(glyph);
        }
        material_name = MATERIAL_VARIANT_SUFFIXES
            .iter()
            .find_map(|suffix| material_name.strip_suffix(suffix))?;
    }
}

fn level_glyph(kind: LevelKind) -> Phosphor {
    match kind {
        LevelKind::LightBrightness => Phosphor::Lightbulb(Weight::Regular),
        LevelKind::FanSpeed => Phosphor::Fan(Weight::Regular),
        LevelKind::CoverPosition => Phosphor::Door(Weight::Regular),
        LevelKind::TargetTemperature => Phosphor::Thermometer(Weight::Regular),
        LevelKind::MediaVolume => Phosphor::SpeakerHigh(Weight::Regular),
        LevelKind::NumberValue => Phosphor::Hash(Weight::Regular),
    }
}

fn kind_glyph(entity: &HomeEntity) -> Phosphor {
    match &entity.control {
        EntityControl::Level { setting, .. } => level_glyph(setting.kind),
        EntityControl::Trigger(TriggerKind::Scene) => Phosphor::MagicWand(Weight::Regular),
        EntityControl::Trigger(TriggerKind::Script) => Phosphor::Play(Weight::Regular),
        EntityControl::Trigger(TriggerKind::Button) => Phosphor::HandTap(Weight::Regular),
        EntityControl::Unavailable => Phosphor::WarningCircle(Weight::Regular),
        EntityControl::Switch(_) | EntityControl::Reading(_) => {
            match entity_domain(&entity.entity_id) {
                "light" => Phosphor::Lightbulb(Weight::Regular),
                "fan" => Phosphor::Fan(Weight::Regular),
                "cover" => Phosphor::Door(Weight::Regular),
                "media_player" => Phosphor::SpeakerHigh(Weight::Regular),
                "climate" => Phosphor::Thermometer(Weight::Regular),
                "automation" => Phosphor::Robot(Weight::Regular),
                "switch" | "input_boolean" | "siren" => Phosphor::Plug(Weight::Regular),
                _ => Phosphor::Gauge(Weight::Regular),
            }
        }
    }
}

pub fn entity_glyph(entity: &HomeEntity) -> Phosphor {
    if entity.control == EntityControl::Unavailable {
        return kind_glyph(entity);
    }
    match &entity.icon {
        EntityIcon::Named(icon_name) => {
            material_icon_glyph(icon_name).unwrap_or_else(|| kind_glyph(entity))
        }
        EntityIcon::DomainDefault => kind_glyph(entity),
    }
}

#[cfg(test)]
mod entity_glyph_tests {
    use sottomano_surfaces::glyph_icons::phosphor::{Phosphor, Weight};
    use sottomano_system_readings::home_assistant_entities::{
        EntityIcon, HomeEntity,
        entity_controls::{EntityControl, EntityPower},
    };

    use super::{entity_glyph, material_icon_glyph};

    fn porch_light(icon: EntityIcon, control: EntityControl) -> HomeEntity {
        HomeEntity {
            entity_id: "light.porch".to_owned(),
            friendly_name: "Porch".to_owned(),
            state_text: "on".to_owned(),
            icon,
            control,
        }
    }

    #[test]
    fn material_names_resolve_by_synonym_shared_name_and_stripped_suffix() {
        for (icon_name, expected_glyph) in [
            (
                "mdi:floor-lamp-outline",
                Some(Phosphor::Lamp(Weight::Regular)),
            ),
            ("mdi:bathtub", Some(Phosphor::Bathtub(Weight::Regular))),
            (
                "mdi:lock-open-variant-outline",
                Some(Phosphor::LockOpen(Weight::Regular)),
            ),
            ("mdi:seal", None),
            ("mdi:seal-variant", None),
            ("hue:bulb-sultan", None),
        ] {
            assert_eq!(
                material_icon_glyph(icon_name),
                expected_glyph,
                "{icon_name}"
            );
        }
    }

    #[test]
    fn lights_without_a_resolved_icon_keep_the_bulb() {
        for icon in [
            EntityIcon::DomainDefault,
            EntityIcon::Named("mdi:zodiac-leo".to_owned()),
        ] {
            assert_eq!(
                entity_glyph(&porch_light(icon, EntityControl::Switch(EntityPower::On))),
                Phosphor::Lightbulb(Weight::Regular)
            );
        }
    }

    #[test]
    fn unavailable_entity_keeps_the_warning_over_its_icon() {
        assert_eq!(
            entity_glyph(&porch_light(
                EntityIcon::Named("mdi:desk-lamp".to_owned()),
                EntityControl::Unavailable
            )),
            Phosphor::WarningCircle(Weight::Regular)
        );
    }
}
