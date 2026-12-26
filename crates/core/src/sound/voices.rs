//! What *Super Street Fighter II* asks its board for. The rules of the fights ask for the sounds with the numbers of
//! [`orders`], those of the first game, and here they become those of this one. The names and the groups
//! are ours, from what each part of its code asks for.
use super::{
    orders::{self, Asking, Speaker},
    second::Order,
};

/// How each part asks for its sounds.
#[derive(Clone, Copy)]
enum Way {
    /// It comes from where the character is (`0x7876`).
    Placed,
    /// Somebody speaks (`0x778C`). They all have the last number, that depends on the sound.
    Aside(u16),
    /// The same, from the other side.
    Across(u16),
    /// The same, from where the character is.
    Beside(u16),
    /// A punch in the air (`0x7890`).
    Swing,
    /// A hit (`0x92460`).
    Hit(u16),
    /// The shout of a special move (`0x77EA`).
    Special(u16, u16),
    /// What goes around the head of who is dizzy (`0x57ADC`), and when it goes away.
    Around,
    Everywhere,
    /// It is the same for both, and comes from where the character is.
    Shared,
}

const CENTER: u8 = 0x10;
const RIGHT: u8 = 0x20;
/// The voice that announces the rounds, and the one that says who wins.
const ANNOUNCER: (u8, u8, u16) = (7, CENTER, 0xC10);
const JUDGE: (u8, u8, u16) = (7, CENTER, 0xA0);

/// The people of each stage, and where they are if they do not come from everywhere.
const PEOPLE: [Option<(u16, Option<u8>)>; 16] = [
    None,
    None,
    Some((0x1A2, None)),
    None,
    Some((0x1A2, Some(RIGHT))),
    Some((0x19B, Some(0x14))),
    Some((0x1A1, Some(0))),
    None,
    Some((0x1A2, None)),
    None,
    Some((0x1A1, None)),
    Some((0x1A2, None)),
    None,
    Some((0x1A1, None)),
    Some((0x19D, None)),
    Some((0x1A2, None)),
];

/// Voice of who loses, by character (`0xC83E`).
const DEFEATS: [u16; 16] = [
    0x64, 0x7A, 0x7D, 0x74, 0x69, 0x70, 0x86, 0x64, 0x99, 0x96, 0x88, 0x8F, 0xAA, 0x9D, 0xA3, 0x1C4,
];
/// Their names (`0x4AABA`).
const NAMES: [u16; 16] = [
    0x1D0, 0x1D4, 0x1D6, 0x1D3, 0x1D1, 0x1D2, 0x1D8, 0x1D7, 0x1D9, 0x1DB, 0x1DA, 0x1DC, 0x1E0,
    0x1DD, 0x1DF, 0x1E1,
];
/// Those that fall harder (`0x6BDFC`).
const HEAVY: [u8; 5] = [1, 6, 9, 10, 13];

/// What goes around the head of who is dizzy (`0x57AB4`).
const AROUND: [u16; 4] = [0x1AC, 0x1AA, 0x198, 0x1AE];

/// The same sound for the second player.
fn second(sound: u16) -> u16 {
    match sound {
        0x46..=0x48 => sound + 0xBC,
        0x49..=0x4E => 0x105 + 3 * (sound - 0x49),
        0x4F..=0x51 | 0x54 | 0x55 => sound + 0xC8,
        0x52 => 0x11B,
        0x58 => 0x124,
        0x59 => 0x127,
        0x5B => 0x12B,
        0x5C => 0x12E,
        0x5D => 0x131,
        0x6E | 0x6F | 0x7C | 0x84 | 0x85 | 0x8E | 0x98 | 0xA2 => sound,
        0x60..=0xAA => sound + 0xD6,
        0x195 => 0x1A3,
        0x198 => 0x199,
        0x1E9..=0x1F2 => sound + 0xA,
        0xBE => 0x1FC,
        0x197 | 0x19A | 0x1A6 | 0x1B5 | 0x1B7 | 0x1FD => sound,
        0x181..=0x1C5 => sound + 1,
        _ => sound,
    }
}

/// The last number of those that somebody speaks in a special move.
fn length(sound: u16) -> u16 {
    match sound {
        0x68 | 0x6A | 0x8A => 0x80,
        0x76 | 0x78 | 0x18D | 0x193 | 0x195 => 0xA0,
        0x181..=0x191 | 0x1C2 => 0xC0,
        _ => 0xB0,
    }
}

/// How far to the right it sounds, by the column of the screen. It skips part of a step (`0x3144`).
fn pan(x: i16) -> u8 {
    let x = x.clamp(6, 384);
    ((if x < 72 { x - 6 } else { x + 6 }) / 12).min(RIGHT.into()) as u8
}

fn of(speaker: Speaker, sound: u16, way: Way) -> Order {
    let mut sounds = [second(sound), sound];
    if speaker.is_second {
        sounds.reverse();
    }
    // The other one of a pair is not for these.
    let alone = [0, sounds[1]];
    // The first of two groups, and the second one for who looks to the other side.
    let facing = |sounds, right: (u8, u8), left: (u8, u8), kind, detail| {
        let (group, pan) = if speaker.faces_right { right } else { left };
        Order { sounds, group, pan, kind, detail, ..Order::default() }
    };
    match way {
        Way::Placed => Order { sounds, pan: pan(speaker.x), ..Order::default() },
        Way::Aside(detail) => facing(sounds, (4, RIGHT), (3, 0), 0x20, [0, detail]),
        Way::Across(detail) => {
            let speaker = Speaker { faces_right: !speaker.faces_right, ..speaker };
            of(speaker, sound, Way::Aside(detail))
        }
        Way::Beside(detail) => {
            Order { pan: pan(speaker.x), ..of(speaker, sound, Way::Aside(detail)) }
        }
        Way::Swing => facing(alone, (3, 0), (4, RIGHT), 0x10, [0, 0x120]),
        Way::Hit(detail) => facing(alone, (3, CENTER), (4, CENTER), 0x20, [0, detail]),
        Way::Special(a, b) => facing(alone, (5, 0), (6, RIGHT), 0x10, [a, b]),
        Way::Around => {
            let pan = if speaker.x < 0xC0 { 0 } else { RIGHT };
            Order {
                sounds: alone,
                group: 2,
                pan,
                kind: 0x10,
                detail: [0, 0x60],
                ..Order::default()
            }
        }
        Way::Shared => Order { sounds: [sound; 2], pan: pan(speaker.x), ..Order::default() },
        Way::Everywhere => Order { sounds: alone, ..Order::default() },
    }
}

/// What a character says or does, and what they throw with it.
fn said(speaker: Speaker, order: u16) -> Option<(u16, Way)> {
    use Way::{Across, Around, Aside, Beside, Everywhere, Hit, Placed, Shared, Special, Swing};
    let character = speaker.character;
    // Some have more in the high byte, that nobody looks at.
    let order = if order < orders::HUSH & 0xFF00 { order & 0xFF } else { order };
    // Ryu's, that Ken has too with his voice.
    let kens = if character == 4 { 5 } else { 0 };
    // These have the other side.
    let turned = |sound| matches!(sound, 0x195 | 0xA4);
    Some(match (order, character) {
        (orders::STARS..orders::STARS_END, _) => {
            (AROUND[usize::from(order - orders::STARS) % AROUND.len()], Around)
        }
        (orders::STARS_END, _) => (0x1B0, Everywhere),
        _ if order >= orders::OWN => {
            let sound = order & 0x3FF;
            let way = match order {
                _ if order & (orders::ASIDE | orders::SHARED) == orders::ASIDE | orders::SHARED => {
                    Beside(length(sound))
                }
                _ if order & orders::ASIDE != 0 && turned(sound) => Across(length(sound)),
                _ if order & orders::ASIDE != 0 => Aside(length(sound)),
                _ if order & orders::SHARED != 0 => Shared,
                _ => Placed,
            };
            (sound, way)
        }
        (orders::SWING..=0x27, _) => (0x46 + order - orders::SWING, Swing),
        (0x28..=0x2D, _) => (0x49 + order - 0x28, Hit(0x1E0)),
        (orders::BLOCKED, _) => (0x58, Hit(0x1E0)),
        (orders::BROKEN, _) => (0x52, Hit(0x150)),
        (orders::BREAK, _) => (0x54, Hit(0x150)),
        (0x36, _) => (0x5D, Hit(0x1E0)),
        (0x3E, _) => (0x5C, Hit(0x1E0)),
        (orders::FALL, _) => (if HEAVY.contains(&character) { 0x50 } else { 0x4F }, Placed),
        (orders::LAND, _) => (0x51, Placed),
        (orders::SPIN, _) => (0x48, Placed),
        (orders::DEFEAT | orders::HIGH_DEFEAT, _) => {
            (DEFEATS.get(usize::from(character)).copied()?, Aside(0x120))
        }
        (orders::DRAGON_PUNCH, 0 | 4) => (0x60 + kens, Special(0x180, 0x54)),
        (orders::FIREBALL, 0 | 4) => (0x61 + kens, Special(0x150, 0x78)),
        (orders::HURRICANE_KICK, 0 | 4) => (0x62 + kens, Special(0x180, 0x4C)),
        (orders::THROW, 0) => (0x63, Aside(0x80)),
        (orders::THROW, 4) => (0x68, Aside(0x80)),
        (0x6C, 1) => (0x76, Special(0x340, 0x98)),
        (0x6D, 1) => (0x78, Aside(0xA0)),
        (orders::THROW, 1) => (0x75, Placed),
        (0x6D, 2) => (0x7B, Special(0x340, 0x98)),
        (0x87, _) => (0x55, Placed),
        (orders::SONIC_BOOM, _) => (0x71, Special(0x140, 0xB0)),
        (orders::THROW, 3) => (0x72, Placed),
        (0x73 | orders::HURRICANE_KICK, 5) => (0x6B, Placed),
        (0x48, 5) => (0x6C, Placed),
        (orders::FIREBALL, 5) => (0x6D, Special(0x150, 0x78)),
        (orders::THROW, 5) => (0x6A, Aside(0x80)),
        (orders::THROW, 6) => (0x81, Placed),
        (0x46, 6) => (0x84, Placed),
        (0x4A, 6) => (0x85, Placed),
        (0x6E, 7) => (0x7E, Special(0x280, 0x200)),
        (0x6F, 7) => (0x7F, Special(0x140, 0x200)),
        (0x85 | orders::HURRICANE_KICK, 7) => (0x80, Placed),
        (orders::THROW, 7) => (0x63, Placed),
        (_, 8) => (0x97, Placed),
        (0x76, 9) => (0x90, Special(0x200, 0xC0)),
        (0x77 | 0x75, 9) => (0x92, Special(0x200, 0xC0)),
        (0x46, 9) => (0x93, Placed),
        (0x75, 10) => (0x8A, Aside(0x80)),
        (_, 10) => (0x89, Placed),
        (0x75, 11) => (0x8B, Special(0xB0, 0x210)),
        (_, 11) => (0x8C, Placed),
        (orders::THROW, 13) => (0x9C, Placed),
        (orders::THROW, 14) => (0xA1, Placed),
        (0xA0, 14) => (0xA0, Placed),
        _ => return None,
    })
}

/// What to ask the board for.
pub fn orders(asked: Asking) -> Option<Order> {
    let Asking { order, speaker } = asked;
    let to_all = |(group, pan, detail), sound| Order {
        sounds: [0, sound],
        group,
        pan,
        kind: if group == 0 { 0 } else { 0x20 },
        detail: [0, detail],
        ..Order::default()
    };
    let command =
        |value, number: u16| Order { sounds: [value, 0xFF00 | number], ..Order::default() };
    if let Some(speaker) = speaker {
        if order == orders::HUSH {
            // Each one has a voice.
            return Some(command(if speaker.is_second { 0xE } else { 0xC }, 2));
        }
        return said(speaker, order).map(|(sound, way)| of(speaker, sound, way));
    }
    let one = match order {
        0xF0 => command(0, 0),
        orders::NO_MUSIC => command(0, 0xB),
        orders::FADE => command(0xDA, 7),
        orders::ROUND => to_all(ANNOUNCER, 0xAB),
        orders::FINAL => to_all(ANNOUNCER, 0xAD),
        orders::FIGHT => to_all(ANNOUNCER, 0xAC),
        orders::PERFECT => to_all(ANNOUNCER, 0xB1),
        orders::FIRST_ROUND..orders::FINAL => {
            to_all(ANNOUNCER, 0x1C7 + order - orders::FIRST_ROUND)
        }
        orders::WINNER_NAME..=orders::LOSES => Order {
            kind: 0x10,
            ..to_all(JUDGE, [0xAE, 0xAF, 0xB0][usize::from(order - orders::WINNER_NAME)])
        },
        orders::POINTS => to_all((0, CENTER, 0), 0x44),
        orders::CAGE => Order { kind: 0x10, ..to_all((7, CENTER, 0x78), 0x196) },
        orders::CHEER..orders::CAGE => {
            let stage = usize::from(order - orders::CHEER);
            let (sound, place) = PEOPLE[stage % PEOPLE.len()]?;
            match place {
                Some(pan) => to_all((0, pan, 0), sound),
                None => to_all((7, CENTER, 0x50), sound),
            }
        }
        orders::NAME..=orders::NAMED_WINS => {
            let sound = NAMES.get(usize::from(order - orders::NAME)).copied().unwrap_or(0x1E4);
            Order { kind: 0x10, ..to_all(JUDGE, sound) }
        }
        0x7F40 => command(0, 1),
        0x7F41 => command(0, 3),
        0x25..=0x3A | 0x3C..=0x3E | orders::BLOCKED => {
            // Things that nobody does come from the middle.
            let speaker = Speaker { character: 0, is_second: false, faces_right: true, x: 192 };
            return said(speaker, order).map(|(sound, way)| of(speaker, sound, way));
        }
        // The names of the countries.
        0xB2..=0xBD => to_all(ANNOUNCER, order),
        0x7F70 => to_all((3, 0, 0x80), 0x5E),
        0x7F71 => to_all((4, RIGHT, 0x80), 0x5E),
        // Music. The last one is that of the bonus stages.
        1..orders::POINTS | 0x3B => to_all((0, 0, 0), order),
        orders::COUNT.. => Order { kind: 0x10, ..to_all(JUDGE, order & 0x3FF) },
        orders::ALOUD.. => Order { kind: 0, ..to_all((7, CENTER, 0), order & 0x3FF) },
        _ if order >= orders::OWN => {
            let place = match order & (orders::AT_CENTER | orders::AT_RIGHT) {
                0 => 0,
                orders::AT_CENTER => CENTER,
                _ => RIGHT,
            };
            to_all((0, place, 0), order & 0x3FF)
        }
        _ => return None,
    };
    Some(one)
}

#[cfg(test)]
mod tests {
    use super::*;

    const RYU: Speaker = Speaker { character: 0, is_second: false, faces_right: true, x: 100 };

    fn said_by(speaker: Speaker, order: u16) -> Order {
        orders(Asking { order, speaker: Some(speaker) }).expect("somebody says it")
    }

    #[test]
    fn each_player_has_their_own_copy_of_a_sound() {
        let first = said_by(RYU, orders::THROW);
        let second = said_by(Speaker { is_second: true, ..RYU }, orders::THROW);
        assert_eq!(first.sounds, [0x139, 0x63]);
        assert_eq!(second.sounds, [0x63, 0x139]);
    }

    #[test]
    fn who_speaks_is_heard_from_their_side() {
        let right = said_by(RYU, orders::FIREBALL);
        let left = said_by(Speaker { faces_right: false, ..RYU }, orders::FIREBALL);
        assert_eq!((right.sounds, right.pan), ([0, 0x61], 0));
        assert_eq!((left.sounds, left.pan), ([0, 0x61], RIGHT));
        assert_ne!(left.group, right.group);
    }

    #[test]
    fn what_falls_is_heard_where_it_is() {
        let pans =
            [-50, 0, 72, 192, 384, 500].map(|x| said_by(Speaker { x, ..RYU }, orders::FALL).pan);
        assert!(pans.is_sorted(), "{pans:?}");
        assert_eq!((pans[0], pans[3], pans[5]), (0, CENTER, RIGHT));
    }

    #[test]
    fn the_heavy_ones_fall_harder() {
        let sound = |character| said_by(Speaker { character, ..RYU }, orders::FALL).sounds[1];
        assert_eq!(sound(0), 0x4F);
        assert_eq!(sound(6), 0x50);
    }

    #[test]
    fn a_voice_stops_with_the_number_of_its_player() {
        assert_eq!(said_by(RYU, orders::HUSH).sounds, [0xC, 0xFF02]);
        let second = Speaker { is_second: true, ..RYU };
        assert_eq!(said_by(second, orders::HUSH).sounds, [0xE, 0xFF02]);
    }

    #[test]
    fn the_numbers_of_the_music_do_not_change() {
        let alone = |order| orders(Asking { order, speaker: None }).unwrap();
        assert_eq!(alone(3), Order { sounds: [0, 3], ..Order::default() });
        assert_eq!(alone(orders::OWN | 0x34), Order { sounds: [0, 0x34], ..Order::default() });
    }

    #[test]
    fn what_nobody_does_comes_from_the_middle() {
        let order = orders(Asking { order: orders::POINTS, speaker: None }).unwrap();
        assert_eq!((order.sounds, order.pan), ([0, 0x44], CENTER));
        let moved = orders::OWN | orders::AT_RIGHT | 0x42;
        assert_eq!(orders(Asking { order: moved, speaker: None }).unwrap().pan, RIGHT);
    }

    #[test]
    fn the_stages_without_people_are_quiet() {
        let cheer = |stage| orders(Asking { order: orders::CHEER + stage, speaker: None });
        assert_eq!(cheer(0), None);
        assert_eq!(cheer(10).unwrap().sounds, [0, 0x1A1]);
    }

    #[test]
    fn the_screens_have_their_own_voices() {
        let alone = |order| orders(Asking { order, speaker: None }).unwrap();
        let of_plane = orders::PLANES.map(|order| (alone(order).sounds[1], alone(order).pan));
        assert_eq!(of_plane, [(0x5E, 0), (0x5E, RIGHT)]);
        let country = alone(0xB2);
        assert_eq!((country.sounds, country.group, country.pan), ([0, 0xB2], 7, CENTER));
        // The one that counts, and who goes on.
        assert_eq!(alone(orders::COUNT | 0x1F1).sounds, [0, 0x1F1]);
        assert_eq!(alone(orders::ALOUD | 0x1B6).sounds, [0, 0x1B6]);
        assert_eq!(alone(0x3B), Order { sounds: [0, 0x3B], ..Order::default() });
    }
}
