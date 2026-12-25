use std::{fmt::Write, ops::RangeInclusive};

const EVDEV_CODES_ABOVE_PHYSICAL_KEYS: RangeInclusive<u32> = 195..=246;
const XKB_KEYCODE_OFFSET: u32 = 8;
const NUM_LOCK_KEYCODE_LINE: &str = "    <K255> = 255;\n";
const NUM_LOCK_SYMBOL_LINES: &str =
    "    key <K255> { [ Num_Lock ] };\n    modifier_map Mod2 { <K255> };\n";

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(super) struct TypedKeyBatch {
    assigned_characters: Vec<char>,
    pressed_slots: Vec<usize>,
}

fn evdev_code_at(slot: usize) -> u32 {
    let slot = u32::try_from(slot).expect("a batch holds fewer slots than its key code range");
    EVDEV_CODES_ABOVE_PHYSICAL_KEYS.start() + slot
}

impl TypedKeyBatch {
    fn has_room_for(&self, character: char) -> bool {
        self.assigned_characters.len() < EVDEV_CODES_ABOVE_PHYSICAL_KEYS.count()
            || self.assigned_characters.contains(&character)
    }

    fn press(&mut self, character: char) {
        let assigned_slot = self
            .assigned_characters
            .iter()
            .position(|assigned| *assigned == character);
        let slot = assigned_slot.unwrap_or_else(|| {
            self.assigned_characters.push(character);
            self.assigned_characters.len() - 1
        });
        self.pressed_slots.push(slot);
    }

    pub(super) fn pressed_evdev_codes(&self) -> impl Iterator<Item = u32> + '_ {
        self.pressed_slots.iter().copied().map(evdev_code_at)
    }

    pub(super) fn xkb_keymap_text(&self) -> String {
        let xkb_keycodes = || {
            (0..self.assigned_characters.len()).map(|slot| evdev_code_at(slot) + XKB_KEYCODE_OFFSET)
        };
        let keycode_lines = xkb_keycodes().fold(String::new(), |mut lines, xkb_keycode| {
            writeln!(lines, "    <K{xkb_keycode}> = {xkb_keycode};")
                .expect("writing to a string cannot fail");
            lines
        });
        let symbol_lines = xkb_keycodes().zip(&self.assigned_characters).fold(
            String::new(),
            |mut lines, (xkb_keycode, character)| {
                writeln!(
                    lines,
                    "    key <K{xkb_keycode}> {{ [ U{:04X} ] }};",
                    u32::from(*character)
                )
                .expect("writing to a string cannot fail");
                lines
            },
        );
        format!(
            "xkb_keymap {{\nxkb_keycodes \"sottomano\" {{\n    minimum = 8;\n    maximum = \
             255;\n{keycode_lines}{NUM_LOCK_KEYCODE_LINE}}};\nxkb_types \"sottomano\" {{ include \
             \"complete\" }};\nxkb_compatibility \"sottomano\" {{ include \"complete\" \
             }};\nxkb_symbols \"sottomano\" {{\n{symbol_lines}{NUM_LOCK_SYMBOL_LINES}}};\n}};\n"
        )
    }
}

pub(super) fn typed_key_batches(text: &str) -> Vec<TypedKeyBatch> {
    text.chars().fold(Vec::new(), |mut batches, character| {
        match batches.last_mut() {
            Some(batch) if batch.has_room_for(character) => batch.press(character),
            Some(_) | None => {
                let mut batch = TypedKeyBatch::default();
                batch.press(character);
                batches.push(batch);
            }
        }
        batches
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_repeated_character_reuses_its_key() {
        let batches = typed_key_batches("abba");
        let [batch] = batches.as_slice() else {
            panic!("four characters fit one batch");
        };
        assert_eq!(batch.assigned_characters, ['a', 'b']);
        assert_eq!(
            batch.pressed_evdev_codes().collect::<Vec<_>>(),
            [195, 196, 196, 195]
        );
    }

    #[test]
    fn more_distinct_characters_than_keys_start_a_second_batch() {
        let distinct_text: String = ('\u{4e00}'..).take(60).collect();
        let batches = typed_key_batches(&distinct_text);
        assert_eq!(
            batches
                .iter()
                .map(|batch| batch.assigned_characters.len())
                .collect::<Vec<_>>(),
            [52, 8]
        );
    }

    #[test]
    fn the_keymap_names_each_character_by_its_unicode_keysym() {
        let keymap_text = typed_key_batches("é😀")
            .first()
            .map(TypedKeyBatch::xkb_keymap_text)
            .unwrap();
        assert!(keymap_text.contains("    <K203> = 203;\n    <K204> = 204;\n"));
        assert!(keymap_text.contains("    key <K203> { [ U00E9 ] };\n"));
        assert!(keymap_text.contains("    key <K204> { [ U1F600 ] };\n"));
    }
}
