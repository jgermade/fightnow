//! The training, in a game of each kind. Ignored when the user's sets are not there.

use fightnow_core::{
    alpha,
    any::{AnyGame, AnyMatch, AnySet},
    fight::input::{DOWN, HIGH_KICK, HIGH_PUNCH, LEFT, LOW_KICK, RIGHT, UP},
    game::{EVERYONE, Match, SCREEN, SECOND_PLAYER, View},
    rom::Variant,
    smooth::{Look, Smoother},
    training::{Guarding, Options, Order, Room, Stance},
};

const FULL: i16 = 144;

/// A game with Ryu against Ken.
fn street(options: Option<Options>) -> AnyGame {
    ryu_and_ken(env!("FIGHTNOW_ROM_PATH"), Variant::WorldWarrior, options)
}

fn champion(options: Option<Options>) -> AnyGame {
    ryu_and_ken(env!("FIGHTNOW_CHAMPION_ROM_PATH"), Variant::ChampionEdition, options)
}

fn super_street(options: Option<Options>) -> AnyGame {
    ryu_and_ken(env!("FIGHTNOW_SUPER_ROM_PATH"), Variant::Super, options)
}

fn ryu_and_ken(path: &str, variant: Variant, options: Option<Options>) -> AnyGame {
    let playing = Match::choose(variant, [0, 4], 2, None).unwrap();
    let data = std::fs::read(path).unwrap();
    start(&data, &[], AnyMatch::Street(playing), options)
}

fn alpha(options: Option<Options>) -> AnyGame {
    let data = std::fs::read(env!("FIGHTNOW_ALPHA_ROM_PATH")).unwrap();
    let key = std::fs::read(env!("FIGHTNOW_ALPHA_KEY_PATH")).unwrap();
    start(&data, &[key], AnyMatch::Alpha(alpha::game::Match::default()), options)
}

fn start(data: &[u8], keys: &[Vec<u8>], playing: AnyMatch, options: Option<Options>) -> AnyGame {
    let set = AnySet::from_zip(data, keys).unwrap_or_else(|e| panic!("{e}"));
    let mut game = AnyGame::new(set, playing, 0).unwrap();
    game.set_training(options);
    // Until they can move.
    let wait = if matches!(game, AnyGame::Alpha(_)) { 450 } else { 200 };
    hold(&mut game, wait, 0);
    game
}

/// Goes on for some pictures. Returns the least health that the partner has had.
fn hold(game: &mut AnyGame, pictures: usize, first: u16) -> i16 {
    let step = |_| {
        game.step(first.into()).unwrap();
        health(game)[1]
    };
    (0..pictures).map(step).min().unwrap()
}

fn health(game: &AnyGame) -> [i16; 2] {
    match game {
        AnyGame::Street(game) => game.fight().fighters.each_ref().map(|one| one.health),
        AnyGame::Alpha(game) => [0, 1].map(|side| game.fight().players[side].health),
    }
}

fn columns(game: &AnyGame) -> [i16; 2] {
    match game {
        AnyGame::Street(game) => game.fight().fighters.each_ref().map(|one| one.pixel_x()),
        AnyGame::Alpha(game) => [0, 1].map(|side| game.fight().players[side].column()),
    }
}

/// The time, and whether the round goes on.
fn round(game: &AnyGame) -> (u8, bool) {
    match game {
        AnyGame::Street(game) => (game.fight().time_left(), game.fight().outcome().is_none()),
        AnyGame::Alpha(game) => (game.fight().round.time, game.fight().round.winner.is_none()),
    }
}

fn options(stance: Stance, guarding: Guarding) -> Options {
    Options { stance, guarding, ..Options::default() }
}

/// Comes near and does a blow, and then waits. Returns the least health of the partner.
fn strike(game: &mut AnyGame, blow: &[(usize, u16)]) -> i16 {
    game.train(Order::Reset);
    while columns(game)[1] - columns(game)[0] > 70 {
        hold(game, 1, RIGHT);
    }
    let least = blow.iter().map(|(pictures, held)| hold(game, *pictures, *held)).min().unwrap();
    least.min(hold(game, 120, 0))
}

// With other times *The World Warrior* does a special move by luck, which is also felt by who guards.
const SWEEP: [(usize, u16); 2] = [(6, DOWN), (10, DOWN | HIGH_KICK)];

fn the_partner_takes_blows_or_guards_them(mut game: AnyGame) {
    // The one of *Street Fighter Alpha 3* falls sooner.
    let wait = if matches!(game, AnyGame::Alpha(_)) { 26 } else { 32 };
    let jump = [(4, UP), (wait, 0), (20, HIGH_PUNCH)];
    game.set_training(Some(options(Stance::Stand, Guarding::Never)));
    assert!(strike(&mut game, &SWEEP) < FULL);
    assert_eq!(health(&game), [FULL; 2]);
    assert!(strike(&mut game, &jump) < FULL);
    assert_eq!(health(&game), [FULL; 2]);
    // It crouches or stands up when it has to.
    for stance in [Stance::Stand, Stance::Crouch] {
        game.set_training(Some(options(stance, Guarding::Always)));
        assert_eq!(strike(&mut game, &SWEEP), FULL, "{stance:?}");
        assert_eq!(strike(&mut game, &jump), FULL, "{stance:?}");
    }
    assert_eq!(round(&game), (99, true));
}

fn the_round_never_ends(mut game: AnyGame) {
    let mut hits = 0;
    for _ in 0..60 {
        hits += u32::from(strike(&mut game, &[(5, HIGH_PUNCH)]) < FULL);
    }
    assert!(hits > 20, "{hits}");
    assert_eq!((round(&game), health(&game)), ((99, true), [FULL; 2]));
}

fn what_is_recorded_is_played(mut game: AnyGame) {
    let start = columns(&game);
    game.train(Order::Record);
    hold(&mut game, 20, LEFT);
    hold(&mut game, 20, LOW_KICK);
    let after = columns(&game);
    assert_eq!(after[0], start[0]);
    assert!(after[1] < start[1]);
    game.train(Order::Record);
    game.train(Order::Reset);
    assert_eq!(columns(&game), start);
    game.train(Order::Play);
    hold(&mut game, 40, 0);
    // In *Street Fighter Alpha 3* some of the pictures have two steps, and they are not always the same ones.
    let [own, partner] = columns(&game);
    assert!(own == after[0] && (partner - after[1]).abs() <= 6, "{partner} and not {}", after[1]);
}

fn a_room_only_changes_what_is_seen(start: fn(Option<Options>) -> AnyGame) {
    let training = |room| start(Some(Options { room, ..Options::default() }));
    let mut games = [None, Some(Room::Dojo), Some(Room::Gym), Some(Room::Square)].map(training);
    let pictures = games.each_mut().map(|game| {
        strike(game, &SWEEP);
        let mut picture = vec![0; SCREEN.0 * SCREEN.1 * 4];
        let smoother = &mut Smoother::default();
        game.draw_smooth(View::Original, Look::default(), smoother, &mut picture).unwrap();
        picture
    });
    let others = |at: usize| pictures[..at].iter().all(|one| *one != pictures[at]);
    assert!((1..pictures.len()).all(others));
    let first = columns(&games[0]);
    assert!(games.iter().all(|game| columns(game) == first));
}

fn it_is_not_for_every_match(mut game: AnyGame, everyone: AnyMatch) {
    game.set_match(everyone).unwrap();
    hold(&mut game, 900, 0);
    // The time goes on.
    assert!(round(&game).0 < 99);
}

macro_rules! in_each_game {
    ($($module:ident, $start:path, $needs:meta, $files:literal;)*) => {
        $(mod $module {
            use super::*;

            #[test]
            #[cfg_attr(not($needs), ignore = $files)]
            fn the_partner_takes_blows_or_guards_them() {
                super::the_partner_takes_blows_or_guards_them($start(Some(Options::default())));
            }

            #[test]
            #[cfg_attr(not($needs), ignore = $files)]
            fn the_round_never_ends() {
                super::the_round_never_ends($start(Some(Options::default())));
            }

            #[test]
            #[cfg_attr(not($needs), ignore = $files)]
            fn what_is_recorded_is_played() {
                super::what_is_recorded_is_played($start(Some(Options::default())));
            }

            #[test]
            #[cfg_attr(not($needs), ignore = $files)]
            fn a_room_only_changes_what_is_seen() {
                super::a_room_only_changes_what_is_seen($start);
            }
        })*
    };
}

in_each_game! {
    world_warrior, super::street, has_rom, "needs the user's ROM set in roms/sf2.zip";
    champion_edition, super::champion, has_champion, "needs the user's ROM set in roms/sf2ce.zip";
    super_street_fighter, super::super_street, has_super, "needs the user's ROM set in roms/ssf2.zip";
    alpha_3, super::alpha, all(has_alpha, has_alpha_key),
        "needs the user's ROM set in roms/sfa3.zip and its key in roms/sfa3.key";
}

#[test]
#[cfg_attr(not(has_rom), ignore = "needs the user's ROM set in roms/sf2.zip")]
fn the_ladder_of_street_is_not_a_training() {
    let everyone = Match::choose(Variant::WorldWarrior, [0, EVERYONE], 0, Some(3)).unwrap();
    it_is_not_for_every_match(street(Some(Options::default())), AnyMatch::Street(everyone));
}

#[test]
#[cfg_attr(not(has_rom), ignore = "needs the user's ROM set in roms/sf2.zip")]
fn the_second_player_can_move_the_partner() {
    let mut game = street(Some(options(Stance::Free, Guarding::Never)));
    let start = columns(&game);
    (0..20).for_each(|_| game.step(u32::from(LEFT) << SECOND_PLAYER).unwrap());
    assert!(columns(&game)[1] < start[1]);
    // Without a training the time goes on.
    game.set_training(None);
    hold(&mut game, 200, 0);
    assert!(round(&game).0 < 99);
}
