//! What each card's ability does. To add a card, give it a line in find_ability, write its function,
//! and put its ability_id and numbers in data/all_cards.json.
use crate::cards::{Card, CardType, UnitType};
use crate::effects::{
    Kind, Status, Tile, ALL_STATUSES, all_tiles, bordering_tiles, confuse, damage_base, deal_damage, destroy, disable,
    find_targets, find_unit, forward, freeze, gain_mana, give_speed, give_status, give_strength, has_type, is_confused,
    is_empty, is_frozen, is_temple, lose_mana, lose_strength, main_type, move_unit, on_board, opponent, pick_random,
    poison, primary_types, push_away, push_destination, remove_status, spawn_unit, strength_at, strengthen_base,
    surrounding_tiles, tiles_around_any, tiles_behind, tiles_in_front, tiles_in_row, unique_types, vitalize,
};
use crate::frontline::{baseline, frontline, placement_tiles};
use crate::rules::{
    cast_spell, discard, force_attack, forced_targets, movement_order, resolve_deaths, run_turn_start_abilities,
    spell_targets, step_forward,
};
use crate::state::{GameState, PastMove};

/// When an ability is used
#[derive(Clone, Copy, PartialEq)]
pub enum Trigger {
    Play,
    Death,
    Spell,
    TurnStart,
    Survive,
    BeforeMove,
    BeforeAttack,
    AfterAttack,
}

/// Everything an ability needs to know about the card using it
pub struct Use<'a> {
    pub card: &'a Card,
    pub player: usize,
    /// Where the card is, or the target if it's a spell
    pub row: i32,
    pub col: i32,
    /// The card's amount, already picked if it's random
    pub amount: i32,
    pub second_amount: i32,
    pub third_amount: i32,
    /// How much damage the unit just survived. Only matters for Trigger::Survive.
    pub damage: i32,
    /// The tile being attacked. Only matters for Trigger::BeforeAttack, where None means the enemy base.
    pub attacked: Option<Tile>,
    /// Whether the unit was forced to attack its own side. Then None above means its own base.
    pub forced: bool,
}

/// What a unit is about to attack, for "before attacking" abilities
#[derive(Clone, Copy)]
pub struct Attack {
    /// None means a base
    pub target: Option<Tile>,
    pub forced: bool,
}

type Effect = fn(&mut GameState, &[Card], Use);
type TargetCheck = fn(&GameState, &[Card], usize, Tile) -> bool;

#[derive(Clone, Copy)]
pub struct Ability {
    pub trigger: Trigger,
    effect: Effect,
    target_check: Option<TargetCheck>,
}

pub fn find_ability(name: &str) -> Ability {
    let (trigger, effect): (Trigger, Effect) = match name {
        "acid_greenhorns" => (Trigger::Play, acid_greenhorns),
        "aged_duskbringers" => (Trigger::Survive, strengthen_another_unit),
        "amberhides" => (Trigger::Play, amberhides),
        "angelic_tikas" => (Trigger::BeforeMove, angelic_tikas),
        "archdruid_earyn" => (Trigger::Play, archdruid_earyn),
        "avian_stalkers" => (Trigger::Death, avian_stalkers),
        "azure_hatcher" => (Trigger::Death, spawn_around),
        "beards_of_crowglyph" => (Trigger::Survive, beards_of_crowglyph),
        "beasts_of_terror" => (Trigger::BeforeAttack, beasts_of_terror),
        "big_sisters_of_growth" => (Trigger::BeforeMove, big_sisters_of_growth),
        "bigthrust_tigers" => (Trigger::Play, bigthrust_tigers),
        "bladestorm" => (Trigger::Spell, bladestorm),
        "blessed_with_brawn" => (Trigger::Spell, gain_strength),
        "blizzard_bombs" => (Trigger::Death, blizzard_bombs),
        "booming_professors" => (Trigger::Survive, booming_professors),
        "boomstick_officers" => (Trigger::Play, boomstick_officers),
        "boosting_elixir" => (Trigger::Spell, boosting_elixir),
        "bounded_daemons" => (Trigger::BeforeMove, spawn_on_both_sides),
        "broken_earth_drakes" => (Trigger::Death, broken_earth_drakes),
        "broken_truce" => (Trigger::Spell, broken_truce),
        "brood_sages" => (Trigger::Play, brood_sages),
        "brothers_in_arms" => (Trigger::Play, spawn_behind),
        "bucks_of_wasteland" => (Trigger::Survive, bucks_of_wasteland),
        "call_for_aid" => (Trigger::Spell, call_for_aid),
        "catnips_charm" => (Trigger::Spell, catnips_charm),
        "celestial_summoners" => (Trigger::BeforeMove, spawn_around),
        "chaotic_pupil" => (Trigger::Death, chaotic_pupil),
        "chateau_de_cardboard" => (Trigger::TurnStart, chateau_de_cardboard),
        "chillbeards" => (Trigger::BeforeAttack, chillbeards),
        "chilled_stonedames" => (Trigger::Survive, chilled_stonedames),
        "confinement" => (Trigger::Spell, confinement),
        "conflicted_drakes" => (Trigger::Play, conflicted_drakes),
        "copperskin_ranger" => (Trigger::Play, poison_random_enemies),
        "crazy_bombers" => (Trigger::Play, crazy_bombers),
        "crimson_sentry" => (Trigger::Death, crimson_sentry),
        "cursed_cemetery" => (Trigger::TurnStart, spawn_on_both_sides),
        "dangerous_suitors" => (Trigger::Play, dangerous_suitors),
        "dark_harvest" => (Trigger::Spell, dark_harvest),
        "debug_loggers" => (Trigger::AfterAttack, debug_loggers),
        "demotivating_strike" => (Trigger::Spell, demotivating_strike),
        "destructobots" => (Trigger::Play, destructobots),
        "devastators" => (Trigger::BeforeAttack, devastators),
        "divine_reptiles" => (Trigger::Survive, divine_reptiles),
        "doctor_mia" => (Trigger::Play, doctor_mia),
        "doppelbocks" => (Trigger::Play, spawn_in_front),
        "draconic_roamers" => (Trigger::BeforeAttack, draconic_roamers),
        "dreadfauns" => (Trigger::Play, dreadfauns),
        "dreadful_keepers" => (Trigger::Death, dreadful_keepers),
        "dubious_hags" => (Trigger::Death, dubious_hags),
        "earthfathers" => (Trigger::Survive, gain_strength),
        "edrik_the_fierce" => (Trigger::Play, edrik_the_fierce),
        "eloth_the_ignited" => (Trigger::Play, eloth_the_ignited),
        "embers_of_chaos" => (Trigger::Death, embers_of_chaos),
        "emerald_towers" => (Trigger::TurnStart, emerald_towers),
        "enraged_cowards" => (Trigger::Play, enraged_cowards),
        "erratic_neglects" => (Trigger::BeforeMove, erratic_neglects),
        "excited_mousers" => (Trigger::Play, excited_mousers),
        "execution" => (Trigger::Spell, execution),
        "faun_companions" => (Trigger::Play, faun_companions),
        "felflares" => (Trigger::Play, felflares),
        "feral_shamans" => (Trigger::BeforeAttack, feral_shamans),
        "finite_loopers" => (Trigger::Death, spawn_beside),
        "first_mutineer" => (Trigger::Play, first_mutineer),
        "fleshmenders" => (Trigger::Play, fleshmenders),
        "flooding_the_gates" => (Trigger::Spell, flooding_the_gates),
        "fluffy_badboxers" => (Trigger::AfterAttack, fluffy_badboxers),
        "fortification_tonic" => (Trigger::Spell, fortification_tonic),
        "froglet_strays" => (Trigger::Play, froglet_strays),
        "frontline_engineers" => (Trigger::Play, frontline_engineers),
        "frosthexers" => (Trigger::Play, frosthexers),
        "function_wilds" => (Trigger::Play, function_wilds),
        "gathering_troupe" => (Trigger::BeforeMove, gathering_troupe),
        "glacier_palace" => (Trigger::TurnStart, glacier_palace),
        "gray_the_balancer" => (Trigger::BeforeMove, gray_the_balancer),
        "green_prototypes" => (Trigger::Death, green_prototypes),
        "greengale_serpents" => (Trigger::BeforeAttack, greengale_serpents),
        "greenwood_ancients" => (Trigger::Survive, greenwood_ancients),
        "hair_raising_cats" => (Trigger::Play, hair_raising_cats),
        "hairy_chestnuts" => (Trigger::Survive, hairy_chestnuts),
        "head_start" => (Trigger::Spell, head_start),
        "hearthguards" => (Trigger::Play, hearthguards),
        "heliotroopers" => (Trigger::Play, heliotroopers),
        "heralds_hymn" => (Trigger::Spell, heralds_hymn),
        "high_priestess_klaxi" => (Trigger::Play, high_priestess_klaxi),
        "hunters_vengeance" => (Trigger::Spell, hunters_vengeance),
        "iceflakes" => (Trigger::Play, iceflakes),
        "icicle_burst" => (Trigger::Spell, icicle_burst),
        "insightful_whisperers" => (Trigger::BeforeAttack, insightful_whisperers),
        "joust_champions" => (Trigger::BeforeAttack, damage_attacked),
        "kindreds_grace" => (Trigger::Spell, kindreds_grace),
        "leafpatters" => (Trigger::Play, leafpatters),
        "lich_summoners" => (Trigger::AfterAttack, spawn_behind),
        "linked_golems" => (Trigger::Play, linked_golems),
        "ludic_matriarchs" => (Trigger::Play, ludic_matriarchs),
        "marked_as_prey" => (Trigger::Spell, marked_as_prey),
        "martyr_spongers" => (Trigger::BeforeMove, martyr_spongers),
        "mech_workshop" => (Trigger::TurnStart, spawn_in_front),
        "mechanical_workers" => (Trigger::Play, spawn_behind),
        "melodious_sisters" => (Trigger::BeforeAttack, melodious_sisters),
        "midwinter_chaos" => (Trigger::Spell, midwinter_chaos),
        "minion_launchers" => (Trigger::Play, minion_launchers),
        "mischiefs" => (Trigger::Play, damage_enemy_base),
        "moments_peace" => (Trigger::Spell, moments_peace),
        "moonlit_aerie" => (Trigger::TurnStart, moonlit_aerie),
        "mystwives" => (Trigger::Play, mystwives),
        "needle_blast" => (Trigger::Spell, needle_blast),
        "noble_vigilantes" => (Trigger::BeforeAttack, noble_vigilantes),
        "obelisk_of_souls" => (Trigger::TurnStart, obelisk_of_souls),
        "obsidian_butchers" => (Trigger::Play, obsidian_butchers),
        "olf_the_hammer" => (Trigger::Play, olf_the_hammer),
        "orgone_leechers" => (Trigger::BeforeMove, orgone_leechers),
        "original_blueprints" => (Trigger::BeforeMove, strengthen_unit_nearby),
        "overchargers" => (Trigger::Play, damage_first_enemy_in_front),
        "ozone_purifiers" => (Trigger::Play, ozone_purifiers),
        "pan_heralds" => (Trigger::Play, pan_heralds),
        "personal_servers" => (Trigger::Play, strengthen_another_unit),
        "pillars_of_doom" => (Trigger::TurnStart, damage_enemy_base),
        "plague_monarchs" => (Trigger::BeforeMove, plague_monarchs),
        "potion_of_growth" => (Trigger::Spell, potion_of_growth),
        "powder_tower" => (Trigger::TurnStart, powder_tower),
        "pricey_freedom" => (Trigger::Spell, pricey_freedom),
        "prime_oracle_bragda" => (Trigger::Survive, prime_oracle_bragda),
        "project_ph03_nix" => (Trigger::Death, project_ph03_nix),
        "quakefall_of_the_skies" => (Trigger::Spell, quakefall_of_the_skies),
        "rain_of_frogs" => (Trigger::Spell, rain_of_frogs),
        "razor_sharp_lynxes" => (Trigger::Play, razor_sharp_lynxes),
        "reckless_rushers" => (Trigger::BeforeAttack, damage_own_base),
        "restless_goats" => (Trigger::Death, damage_own_base),
        "retired_commanders" => (Trigger::Survive, retired_commanders),
        "rockworkers" => (Trigger::Play, spawn_beside),
        "scrapped_planners" => (Trigger::Survive, scrapped_planners),
        "shady_ghoul" => (Trigger::Death, spawn_beside),
        "sharpfist_exiles" => (Trigger::Play, sharpfist_exiles),
        "siege_assembly" => (Trigger::TurnStart, damage_first_enemy_in_front),
        "siegebreakers" => (Trigger::Play, siegebreakers),
        "siren_of_the_seas" => (Trigger::BeforeAttack, siren_of_the_seas),
        "snowdrifts" => (Trigger::AfterAttack, snowdrifts),
        "snowmasons" => (Trigger::Death, snowmasons),
        "soap_cleanse" => (Trigger::Spell, soap_cleanse),
        "soulcrushers" => (Trigger::BeforeAttack, soulcrushers),
        "spare_dragonling" => (Trigger::Death, spare_dragonling),
        "sparkly_kitties" => (Trigger::Play, sparkly_kitties),
        "spellbinder_zhevana" => (Trigger::Play, spellbinder_zhevana),
        "stoic_protectors" => (Trigger::BeforeMove, stoic_protectors),
        "summon_militia" => (Trigger::Spell, summon_militia),
        "sunbeam_serpents" => (Trigger::Play, sunbeam_serpents),
        "swarmcallers" => (Trigger::Play, swarmcallers),
        "sweetcap_kittens" => (Trigger::Play, sweetcap_kittens),
        "tegor_the_vengeful" => (Trigger::Death, tegor_the_vengeful),
        "temple_guardians" => (Trigger::Play, temple_guardians),
        "temple_of_focus" => (Trigger::TurnStart, temple_of_focus),
        "temple_of_life" => (Trigger::TurnStart, temple_of_life),
        "temple_of_space" => (Trigger::Play, temple_of_space),
        "temple_of_the_heart" => (Trigger::TurnStart, temple_of_the_heart),
        "terrific_slayers" => (Trigger::BeforeAttack, terrific_slayers),
        "terrifying_behemoths" => (Trigger::Play, terrifying_behemoths),
        "the_hearth" => (Trigger::TurnStart, the_hearth),
        "timber_alchemists" => (Trigger::BeforeMove, timber_alchemists),
        "toxic_sacrifice" => (Trigger::Spell, toxic_sacrifice),
        "trekking_aldermen" => (Trigger::Survive, trekking_aldermen),
        "trueshot_post" => (Trigger::TurnStart, trueshot_post),
        "trusty_shepherds" => (Trigger::Play, trusty_shepherds),
        "twilight_prowlers" => (Trigger::Play, twilight_prowlers),
        "ubass_the_hunter" => (Trigger::Play, ubass_the_hunter),
        "underground_spring" => (Trigger::TurnStart, underground_spring),
        "unhealthy_hysteria" => (Trigger::Spell, unhealthy_hysteria),
        "unstable_build" => (Trigger::TurnStart, unstable_build),
        "upgrade_point" => (Trigger::TurnStart, upgrade_point),
        "venomfall_spire" => (Trigger::TurnStart, poison_random_enemies),
        "victors_of_the_melee" => (Trigger::BeforeAttack, victors_of_the_melee),
        "vindicators" => (Trigger::BeforeAttack, vindicators),
        "vindictive_wretches" => (Trigger::Death, vindictive_wretches),
        "voidsurgers" => (Trigger::Play, voidsurgers),
        "wandering_wyrms" => (Trigger::Play, wandering_wyrms),
        "wetland_deceivers" => (Trigger::Play, wetland_deceivers),
        "wild_saberpaws" => (Trigger::Play, wild_saberpaws),
        "windmakers" => (Trigger::BeforeAttack, windmakers),
        "wisp_cloud" => (Trigger::BeforeAttack, wisp_cloud),
        "witches_of_the_wild" => (Trigger::Play, witches_of_the_wild),
        "wolfcloaks" => (Trigger::Play, wolfcloaks),
        "xuri_lord_of_life" => (Trigger::Play, xuri_lord_of_life),
        "yowling_weavers" => (Trigger::BeforeAttack, yowling_weavers),
        _ => panic!("the Rust engine can't do the ability {name} yet"),
    };
    let target_check: Option<TargetCheck> = match name {
        "pricey_freedom" => Some(can_fly_for_a_price),
        "unhealthy_hysteria" => Some(can_be_forced),
        _ => None,
    };
    Ability { trigger, effect, target_check }
}

/// Some spells need more than the right kind of target
pub fn can_target(state: &GameState, cards: &[Card], card: &Card, player: usize, tile: Tile) -> bool {
    match card.ability.unwrap().target_check {
        Some(check) => check(state, cards, player, tile),
        None => true,
    }
}

/// Use a card's ability. damage and attack only matter for some triggers, and are explained in Use.
pub fn use_ability(
    state: &mut GameState,
    cards: &[Card],
    card: &Card,
    player: usize,
    row: i32,
    col: i32,
    damage: i32,
    attack: Option<Attack>,
) {
    let amount = card.amount.roll(&mut state.rng);
    let second_amount = card.second_amount.roll(&mut state.rng);
    let third_amount = card.third_amount.roll(&mut state.rng);
    let effect = card.ability.unwrap().effect;
    let attacked = attack.and_then(|attack| attack.target);
    let forced = attack.is_some_and(|attack| attack.forced);
    effect(state, cards, Use { card, player, row, col, amount, second_amount, third_amount, damage, attacked, forced });
}

// Shared by more than one card

/// The extra damage from cards like Joust Champions, which don't get it against a base
fn damage_attacked(state: &mut GameState, _cards: &[Card], this: Use) {
    if let Some((row, col)) = this.attacked {
        deal_damage(state, row, col, this.amount);
    }
}

fn damage_enemy_base(state: &mut GameState, _cards: &[Card], this: Use) {
    damage_base(state, opponent(this.player), this.amount, this.player);
}

/// The enemy base is behind everything else in the column, so it's hit when nothing is in the way
fn damage_first_enemy_in_front(state: &mut GameState, cards: &[Card], this: Use) {
    let in_front = tiles_in_front(this.player, this.row, this.col);
    match find_targets(state, cards, this.player, Kind::Enemy, &in_front).first() {
        Some(&(row, col)) => deal_damage(state, row, col, this.amount),
        None => damage_base(state, opponent(this.player), this.amount, this.player),
    }
}

fn damage_own_base(state: &mut GameState, _cards: &[Card], this: Use) {
    damage_base(state, this.player, this.amount, this.player);
}

fn gain_strength(state: &mut GameState, _cards: &[Card], this: Use) {
    gain(state, &this, this.amount);
}

fn poison_random_enemies(state: &mut GameState, cards: &[Card], this: Use) {
    let enemies = find_targets(state, cards, this.player, Kind::EnemyUnit, &all_tiles());
    let lucky = state.rng.sample(&enemies, this.amount as usize);
    poison_all(state, &lucky);
}

fn spawn_around(state: &mut GameState, _cards: &[Card], this: Use) {
    let around = surrounding_tiles(this.row, this.col);
    spawn_on_random(state, &this, &around, this.second_amount);
}

fn spawn_behind(state: &mut GameState, _cards: &[Card], this: Use) {
    spawn_if_empty(state, &this, this.row - forward(this.player), this.col);
}

fn spawn_beside(state: &mut GameState, _cards: &[Card], this: Use) {
    let mut empty = bordering_tiles(this.row, this.col);
    empty.retain(|&(row, col)| is_empty(state, row, col));
    if let Some((row, col)) = pick_random(&mut state.rng, &empty) {
        spawn_if_empty(state, &this, row, col);
    }
}

fn spawn_in_front(state: &mut GameState, _cards: &[Card], this: Use) {
    spawn_if_empty(state, &this, this.row + forward(this.player), this.col);
}

fn spawn_on_both_sides(state: &mut GameState, _cards: &[Card], this: Use) {
    spawn_if_empty(state, &this, this.row, this.col - 1);
    spawn_if_empty(state, &this, this.row, this.col + 1);
}

fn strengthen_another_unit(state: &mut GameState, cards: &[Card], this: Use) {
    let others = others(state, cards, &this, Kind::FriendlyUnit);
    strengthen_random(state, &others, this.amount);
}

fn strengthen_unit_nearby(state: &mut GameState, cards: &[Card], this: Use) {
    let around = surrounding_tiles(this.row, this.col);
    let units = find_targets(state, cards, this.player, Kind::FriendlyUnit, &around);
    strengthen_random(state, &units, this.amount);
}

// Building blocks

/// The tile being attacked if there's a unit on it, or None for a structure or the base. A confused unit might be
/// attacking its own side.
fn attacked_unit(state: &GameState, cards: &[Card], this: &Use) -> Option<Tile> {
    let tile = this.attacked?;
    find_targets(state, cards, this.player, Kind::Unit, &[tile]).first().copied()
}

/// Give strength to the card using the ability, or to a spell's target
fn gain(state: &mut GameState, this: &Use, amount: i32) {
    give_strength(state, this.row, this.col, amount);
}

fn strengthen_all(state: &mut GameState, tiles: &[Tile], amount: i32) {
    for &(row, col) in tiles {
        give_strength(state, row, col, amount);
    }
}

fn strengthen_random(state: &mut GameState, tiles: &[Tile], amount: i32) {
    if let Some((row, col)) = pick_random(&mut state.rng, tiles) {
        give_strength(state, row, col, amount);
    }
}

fn damage_all(state: &mut GameState, tiles: &[Tile], amount: i32) {
    for &(row, col) in tiles {
        deal_damage(state, row, col, amount);
    }
}

fn freeze_all(state: &mut GameState, tiles: &[Tile]) {
    for &(row, col) in tiles {
        freeze(state, row, col);
    }
}

fn confuse_all(state: &mut GameState, tiles: &[Tile]) {
    for &(row, col) in tiles {
        confuse(state, row, col);
    }
}

fn poison_all(state: &mut GameState, tiles: &[Tile]) {
    for &(row, col) in tiles {
        poison(state, row, col);
    }
}

/// Deal damage and, if that kills the target, spawn this card's unit in its place
fn damage_and_replace(state: &mut GameState, cards: &[Card], this: &Use, row: i32, col: i32) {
    deal_damage(state, row, col, this.amount);
    if strength_at(state, row, col) == 0 {
        // Clear the tile first, so the new unit has somewhere to go
        resolve_deaths(state, cards);
        spawn_if_empty(state, this, row, col);
    }
}

/// Deal damage one point at a time, never more than anything has left. None stands for the enemy base.
fn spread_damage(state: &mut GameState, this: &Use, targets: &[Option<Tile>], amount: i32) {
    let mut hits = vec![0; targets.len()];
    for _ in 0..amount {
        let mut open = Vec::new();
        for i in 0..targets.len() {
            let left = match targets[i] {
                Some((row, col)) => strength_at(state, row, col),
                None => state.players[opponent(this.player)].base_health,
            };
            if hits[i] < left {
                open.push(i);
            }
        }
        if open.is_empty() {
            break;
        }
        hits[open[state.rng.below(open.len())]] += 1;
    }
    for i in 0..targets.len() {
        if hits[i] > 0 {
            damage_enemy(state, this, targets[i], hits[i]);
        }
    }
}

fn spread_damage_on_tiles(state: &mut GameState, this: &Use, tiles: &[Tile], amount: i32) {
    let targets: Vec<Option<Tile>> = tiles.iter().copied().map(Some).collect();
    spread_damage(state, this, &targets, amount);
}

/// Every enemy, with None standing for their base
fn enemies_and_base(state: &GameState, cards: &[Card], this: &Use) -> Vec<Option<Tile>> {
    let mut enemies = vec![None];
    for tile in find_targets(state, cards, this.player, Kind::Enemy, &all_tiles()) {
        enemies.push(Some(tile));
    }
    enemies
}

fn damage_enemy(state: &mut GameState, this: &Use, enemy: Option<Tile>, amount: i32) {
    match enemy {
        Some((row, col)) => deal_damage(state, row, col, amount),
        None => damage_base(state, opponent(this.player), amount, this.player),
    }
}

fn damage_random_enemy(state: &mut GameState, cards: &[Card], this: &Use, amount: i32) {
    let enemies = enemies_and_base(state, cards, this);
    let enemy = enemies[state.rng.below(enemies.len())];
    damage_enemy(state, this, enemy, amount);
}

/// Damage every enemy that surrounds at least one of these tiles, and their base if it's next to one
fn damage_enemies_around(state: &mut GameState, cards: &[Card], this: &Use, centers: &[Tile]) {
    let enemies = find_targets(state, cards, this.player, Kind::Enemy, &tiles_around_any(centers));
    damage_all(state, &enemies, this.amount);
    let enemy = opponent(this.player);
    if centers.iter().any(|&(row, _)| row == baseline(enemy)) {
        damage_base(state, enemy, this.amount, this.player);
    }
}

/// Deal damage to a unit and gain what it lost
fn drain(state: &mut GameState, this: &Use, row: i32, col: i32, amount: i32) {
    let drained = amount.min(strength_at(state, row, col));
    deal_damage(state, row, col, drained);
    gain(state, this, drained);
}

/// Everything here that's tied for the most strength
fn strongest(state: &GameState, mut tiles: Vec<Tile>) -> Vec<Tile> {
    let most = tiles.iter().map(|&(row, col)| strength_at(state, row, col)).max();
    tiles.retain(|&(row, col)| Some(strength_at(state, row, col)) == most);
    tiles
}

fn weakest(state: &GameState, mut tiles: Vec<Tile>) -> Vec<Tile> {
    let least = tiles.iter().map(|&(row, col)| strength_at(state, row, col)).min();
    tiles.retain(|&(row, col)| Some(strength_at(state, row, col)) == least);
    tiles
}

/// A random one if there's a tie
fn strongest_enemy_unit(state: &mut GameState, cards: &[Card], this: &Use) -> Option<Tile> {
    let enemies = find_targets(state, cards, this.player, Kind::EnemyUnit, &all_tiles());
    let strongest = strongest(state, enemies);
    pick_random(&mut state.rng, &strongest)
}

/// Deal however much damage brings this down to a limit
fn cut_down_to(state: &mut GameState, row: i32, col: i32, limit: i32) {
    let extra = strength_at(state, row, col) - limit;
    if extra > 0 {
        deal_damage(state, row, col, extra);
    }
}

/// Whether two units have a type in common, not counting Hero, Elder and Ancient
fn share_primary_type(state: &GameState, cards: &[Card], first: Tile, second: Tile) -> bool {
    let types = primary_types(state, cards, &[first]);
    primary_types(state, cards, &[second]).iter().any(|unit_type| types.contains(unit_type))
}

/// Whether two units have any type in common
fn share_type(state: &GameState, cards: &[Card], first: Tile, second: Tile) -> bool {
    let types = unique_types(state, cards, &[first]);
    unique_types(state, cards, &[second]).iter().any(|unit_type| types.contains(unit_type))
}

/// The one closest to this player's base, or a random one if there's a tie
fn most_forward(state: &mut GameState, cards: &[Card], this: &Use, kind: Kind) -> Option<Tile> {
    let mut enemies = find_targets(state, cards, this.player, kind, &all_tiles());
    let closest = enemies.iter().map(|&(row, _)| row * forward(this.player)).min();
    enemies.retain(|&(row, _)| Some(row * forward(this.player)) == closest);
    pick_random(&mut state.rng, &enemies)
}

/// Destroy everything here with this much strength or less
fn destroy_weak(state: &mut GameState, tiles: &[Tile], limit: i32) {
    for &(row, col) in tiles {
        if strength_at(state, row, col) <= limit {
            destroy(state, row, col);
        }
    }
}

fn damage_non_dragons(state: &mut GameState, cards: &[Card], this: &Use, tiles: &[Tile]) {
    let mut units = find_targets(state, cards, this.player, Kind::Unit, tiles);
    units.retain(|&(row, col)| !has_type(state, cards, row, col, UnitType::Dragon));
    damage_all(state, &units, this.amount);
}

/// Spawn this card's unit, like the Satyr from Doppelbocks, unless something is in the way
fn spawn_if_empty(state: &mut GameState, this: &Use, row: i32, col: i32) {
    if on_board(row, col) && is_empty(state, row, col) {
        spawn_unit(state, this.player, this.card.spawn.unwrap(), row, col, this.amount);
    }
}

fn spawn_on_all(state: &mut GameState, this: &Use, tiles: &[Tile]) {
    for &(row, col) in tiles {
        spawn_if_empty(state, this, row, col);
    }
}

/// Spawn this card's unit on some of these tiles, skipping any that are taken
fn spawn_on_random(state: &mut GameState, this: &Use, tiles: &[Tile], count: i32) {
    let mut empty = tiles.to_vec();
    empty.retain(|&(row, col)| is_empty(state, row, col));
    for (row, col) in state.rng.sample(&empty, count as usize) {
        spawn_if_empty(state, this, row, col);
    }
}

/// Everything of this kind on the board, except the card using the ability
fn others(state: &GameState, cards: &[Card], this: &Use, kind: Kind) -> Vec<Tile> {
    let mut others = find_targets(state, cards, this.player, kind, &all_tiles());
    others.retain(|&tile| tile != (this.row, this.col));
    others
}

/// This player's Dragons, Satyrs and so on
fn friendly_type(state: &GameState, cards: &[Card], this: &Use, unit_type: UnitType, tiles: &[Tile]) -> Vec<Tile> {
    let mut units = find_targets(state, cards, this.player, Kind::FriendlyUnit, tiles);
    units.retain(|&(row, col)| has_type(state, cards, row, col, unit_type));
    units
}

/// This player's units that have at least one of these types, in the order they move
fn friendly_types(state: &GameState, cards: &[Card], this: &Use, types: &[UnitType]) -> Vec<Tile> {
    let mut units = find_targets(state, cards, this.player, Kind::FriendlyUnit, &movement_order(this.player));
    units.retain(|&(row, col)| types.iter().any(|&unit_type| has_type(state, cards, row, col, unit_type)));
    units
}

/// How many different types this player's units have, counting Hero, Elder and Ancient
fn friendly_type_count(state: &GameState, cards: &[Card], this: &Use) -> i32 {
    let units = find_targets(state, cards, this.player, Kind::FriendlyUnit, &all_tiles());
    unique_types(state, cards, &units).len() as i32
}

fn borders_own_base(this: &Use) -> bool {
    this.row == baseline(this.player)
}

fn borders_enemy_base(this: &Use) -> bool {
    this.row == baseline(opponent(this.player))
}

// One card each, in alphabetical order

fn acid_greenhorns(state: &mut GameState, cards: &[Card], this: Use) {
    let around = surrounding_tiles(this.row, this.col);
    let units = find_targets(state, cards, this.player, Kind::Unit, &around);
    let lucky = state.rng.sample(&units, this.amount as usize);
    poison(state, this.row, this.col);
    poison_all(state, &lucky);
}

fn amberhides(state: &mut GameState, cards: &[Card], this: Use) {
    let around = surrounding_tiles(this.row, this.col);
    let poisoned = find_targets(state, cards, this.player, Kind::PoisonedUnit, &around);
    let strongest = strongest(state, poisoned);
    if let Some((row, col)) = pick_random(&mut state.rng, &strongest) {
        drain(state, &this, row, col, this.amount);
    }
}

fn angelic_tikas(state: &mut GameState, cards: &[Card], this: Use) {
    let bordering = bordering_tiles(this.row, this.col);
    let enemies = find_targets(state, cards, this.player, Kind::EnemyUnit, &bordering);
    let Some((row, col)) = pick_random(&mut state.rng, &enemies) else {
        return;
    };
    confuse(state, row, col);
    let front = this.row + forward(this.player);
    if on_board(front, this.col) && is_empty(state, front, this.col) {
        move_unit(state, this.row, this.col, front, this.col);
    }
}

/// The amounts are how many spells, the most one can cost, and the most they can cost together
fn archdruid_earyn(state: &mut GameState, cards: &[Card], this: Use) {
    let mut mana_left = this.third_amount;
    for _ in 0..this.amount {
        let mut spells = state.players[this.player].hand.clone();
        spells.retain(|&spell| {
            let card = &cards[spell];
            let cheap_enough = card.cost <= this.second_amount && card.cost <= mana_left;
            card.card_type == CardType::Spell && cheap_enough && !spell_targets(state, cards, card).is_empty()
        });
        if spells.is_empty() || state.winner.is_some() {
            return;
        }
        let spell = spells[state.rng.below(spells.len())];
        let targets = spell_targets(state, cards, &cards[spell]);
        let target = targets[state.rng.below(targets.len())];
        mana_left -= cards[spell].cost;
        cast_spell(state, cards, spell, target);
    }
}

fn avian_stalkers(state: &mut GameState, cards: &[Card], this: Use) {
    let in_front = tiles_in_front(this.player, this.row, this.col);
    let enemies = find_targets(state, cards, this.player, Kind::Enemy, &in_front);
    destroy_weak(state, &enemies, this.amount);
    spawn_on_all(state, &this, &tiles_behind(this.player, this.row, this.col));
}

fn beards_of_crowglyph(state: &mut GameState, cards: &[Card], this: Use) {
    let strength = strength_at(state, this.row, this.col);
    spawn_beside(state, cards, Use { amount: strength, ..this });
}

fn beasts_of_terror(state: &mut GameState, cards: &[Card], this: Use) {
    let Some(attacked) = attacked_unit(state, cards, &this) else {
        return;
    };
    if has_type(state, cards, attacked.0, attacked.1, UnitType::Dragon) {
        return;
    }
    let mut enemies = find_targets(state, cards, this.player, Kind::EnemyUnit, &all_tiles());
    enemies.retain(|&tile| tile != attacked && share_type(state, cards, tile, attacked));
    damage_all(state, &enemies, this.amount);
}

fn big_sisters_of_growth(state: &mut GameState, cards: &[Card], this: Use) {
    vitalize(state, this.row, this.col);
    let own_strength = strength_at(state, this.row, this.col);
    let mut weaker = others(state, cards, &this, Kind::FriendlyUnit);
    weaker.retain(|&(row, col)| strength_at(state, row, col) < own_strength);
    strengthen_all(state, &weaker, this.amount);
}

fn bigthrust_tigers(state: &mut GameState, cards: &[Card], this: Use) {
    let in_front = tiles_in_front(this.player, this.row, this.col);
    let enemies = find_targets(state, cards, this.player, Kind::EnemyUnit, &in_front);
    give_speed(state, this.row, this.col, enemies.len() as i32);
}

fn bladestorm(state: &mut GameState, cards: &[Card], this: Use) {
    let enemies = find_targets(state, cards, this.player, Kind::Enemy, &all_tiles());
    damage_all(state, &enemies, this.amount);
}

fn blizzard_bombs(state: &mut GameState, cards: &[Card], this: Use) {
    let around = surrounding_tiles(this.row, this.col);
    let units = find_targets(state, cards, this.player, Kind::Unit, &around);
    freeze_all(state, &units);
}

fn booming_professors(state: &mut GameState, cards: &[Card], this: Use) {
    let damage = this.amount.min(strength_at(state, this.row, this.col));
    damage_first_enemy_in_front(state, cards, Use { amount: damage, ..this });
}

fn boomstick_officers(state: &mut GameState, cards: &[Card], this: Use) {
    let behind = tiles_behind(this.player, this.row, this.col);
    if let Some(&(row, col)) = find_targets(state, cards, this.player, Kind::Enemy, &behind).first() {
        deal_damage(state, row, col, this.amount);
    }
}

fn boosting_elixir(state: &mut GameState, cards: &[Card], this: Use) {
    gain(state, &this, this.amount);
    strengthen_unit_nearby(state, cards, this);
}

fn broken_earth_drakes(state: &mut GameState, cards: &[Card], this: Use) {
    damage_non_dragons(state, cards, &this, &all_tiles());
}

fn broken_truce(state: &mut GameState, cards: &[Card], this: Use) {
    let target_strength = strength_at(state, this.row, this.col);
    destroy(state, this.row, this.col);
    let around = find_targets(state, cards, this.player, Kind::Any, &surrounding_tiles(this.row, this.col));
    spread_damage_on_tiles(state, &this, &around, this.amount - target_strength);
    damage_base(state, this.player, this.second_amount, this.player);
}

/// The Toads go around each poisoned unit. Levels 1 and 2 spawn 2 of them on the 4 tiles bordering it, and higher
/// levels spawn more and can use all 8 tiles.
fn brood_sages(state: &mut GameState, cards: &[Card], this: Use) {
    let around = surrounding_tiles(this.row, this.col);
    for (row, col) in find_targets(state, cards, this.player, Kind::PoisonedUnit, &around) {
        let tiles = if this.second_amount == 2 { bordering_tiles(row, col) } else { surrounding_tiles(row, col) };
        spawn_on_random(state, &this, &tiles, this.second_amount);
    }
}

fn bucks_of_wasteland(state: &mut GameState, cards: &[Card], this: Use) {
    let others = others(state, cards, &this, Kind::FriendlyUnit);
    let lucky = state.rng.sample(&others, 2);
    strengthen_all(state, &lucky, this.damage);
}

fn call_for_aid(state: &mut GameState, _cards: &[Card], this: Use) {
    spawn_on_all(state, &this, &bordering_tiles(this.row, this.col));
}

fn catnips_charm(state: &mut GameState, cards: &[Card], this: Use) {
    confuse(state, this.row, this.col);
    let felines = friendly_type(state, cards, &this, UnitType::Feline, &all_tiles());
    let weakest = weakest(state, felines);
    strengthen_random(state, &weakest, this.amount);
}

fn chaotic_pupil(state: &mut GameState, cards: &[Card], this: Use) {
    let bordering = bordering_tiles(this.row, this.col);
    let enemies = find_targets(state, cards, this.player, Kind::Enemy, &bordering);
    let mut targets: Vec<Option<Tile>> = enemies.into_iter().map(Some).collect();
    if borders_enemy_base(&this) {
        targets.push(None);
    }
    spread_damage(state, &this, &targets, this.amount);
}

fn chateau_de_cardboard(state: &mut GameState, cards: &[Card], this: Use) {
    if let Some((row, col)) = most_forward(state, cards, &this, Kind::EnemyUnit) {
        confuse(state, row, col);
    }
}

fn chillbeards(state: &mut GameState, _cards: &[Card], this: Use) {
    if this.attacked.is_some() {
        gain(state, &this, this.amount);
    }
}

fn chilled_stonedames(state: &mut GameState, cards: &[Card], this: Use) {
    let in_front = tiles_in_front(this.player, this.row, this.col);
    for (row, col) in find_targets(state, cards, this.player, Kind::EnemyUnit, &in_front) {
        destroy(state, row, col);
    }
}

// TODO: double check in the real game that this counts as damage
fn confinement(state: &mut GameState, _cards: &[Card], this: Use) {
    cut_down_to(state, this.row, this.col, this.amount);
}

fn conflicted_drakes(state: &mut GameState, cards: &[Card], this: Use) {
    damage_non_dragons(state, cards, &this, &tiles_in_front(this.player, this.row, this.col));
}

fn crazy_bombers(state: &mut GameState, cards: &[Card], this: Use) {
    let around = surrounding_tiles(this.row, this.col);
    let enemies = find_targets(state, cards, this.player, Kind::Enemy, &around);
    spread_damage_on_tiles(state, &this, &enemies, this.amount);
}

fn crimson_sentry(state: &mut GameState, cards: &[Card], this: Use) {
    let bordering = bordering_tiles(this.row, this.col);
    let units = find_targets(state, cards, this.player, Kind::Unit, &bordering);
    damage_all(state, &units, this.amount);
    poison_all(state, &units);
}

fn dangerous_suitors(state: &mut GameState, cards: &[Card], this: Use) {
    let mut dragons = others(state, cards, &this, Kind::Unit);
    dragons.retain(|&(row, col)| has_type(state, cards, row, col, UnitType::Dragon));
    gain(state, &this, this.amount * dragons.len() as i32);
}

/// A unit on the enemy's back row surrounds their base too
fn dark_harvest(state: &mut GameState, cards: &[Card], this: Use) {
    let units = find_targets(state, cards, this.player, Kind::FriendlyUnit, &all_tiles());
    damage_enemies_around(state, cards, &this, &units);
}

fn debug_loggers(state: &mut GameState, cards: &[Card], this: Use) {
    gain(state, &this, this.amount);
    strengthen_unit_nearby(state, cards, this);
}

fn demotivating_strike(state: &mut GameState, _cards: &[Card], this: Use) {
    disable(state, this.row, this.col);
    deal_damage(state, this.row, this.col, this.amount);
}

fn destructobots(state: &mut GameState, cards: &[Card], this: Use) {
    let others = others(state, cards, &this, Kind::Friendly);
    if let Some((row, col)) = pick_random(&mut state.rng, &others) {
        deal_damage(state, row, col, this.amount);
    }
}

fn devastators(state: &mut GameState, cards: &[Card], this: Use) {
    if this.forced && this.attacked.is_none() {
        damage_own_base(state, cards, this);
    } else if attacked_unit(state, cards, &this).is_none() {
        damage_enemy(state, &this, this.attacked, this.amount);
    }
}

fn divine_reptiles(state: &mut GameState, cards: &[Card], this: Use) {
    let around = surrounding_tiles(this.row, this.col);
    let mut units = find_targets(state, cards, this.player, Kind::Unit, &around);
    units.retain(|&(row, col)| !has_type(state, cards, row, col, UnitType::Dragon));
    if let Some((row, col)) = pick_random(&mut state.rng, &units) {
        damage_and_replace(state, cards, &this, row, col);
    }
}

fn doctor_mia(state: &mut GameState, cards: &[Card], this: Use) {
    let reach = match this.card.level {
        Some(1) => bordering_tiles(this.row, this.col),
        Some(2 | 3) => surrounding_tiles(this.row, this.col),
        _ => all_tiles().to_vec(),
    };
    let mut tiles = movement_order(this.player).to_vec();
    tiles.retain(|tile| reach.contains(tile));
    let structures = find_targets(state, cards, this.player, Kind::FriendlyStructure, &tiles);
    run_turn_start_abilities(state, cards, this.player, &structures);
}

fn draconic_roamers(state: &mut GameState, cards: &[Card], this: Use) {
    if let Some((row, col)) = attacked_unit(state, cards, &this) {
        spawn_on_random(state, &this, &bordering_tiles(row, col), 1);
    }
}

fn dreadfauns(state: &mut GameState, _cards: &[Card], this: Use) {
    let bordering = bordering_tiles(this.row, this.col);
    spawn_on_random(state, &this, &bordering, this.second_amount);
}

fn dreadful_keepers(state: &mut GameState, cards: &[Card], this: Use) {
    let dragons = friendly_type(state, cards, &this, UnitType::Dragon, &all_tiles());
    let mut tiles = all_tiles().to_vec();
    tiles.retain(|tile| dragons.iter().any(|&(row, col)| bordering_tiles(row, col).contains(tile)));
    spawn_on_random(state, &this, &tiles, 1);
}

/// The Raven belongs to the opponent
fn dubious_hags(state: &mut GameState, cards: &[Card], this: Use) {
    spawn_beside(state, cards, Use { player: opponent(this.player), ..this });
}

/// In front of an enemy is one tile closer to this player's base
fn edrik_the_fierce(state: &mut GameState, cards: &[Card], this: Use) {
    let around = surrounding_tiles(this.row, this.col);
    for (row, col) in find_targets(state, cards, this.player, Kind::EnemyUnit, &around) {
        spawn_if_empty(state, &this, row + forward(opponent(this.player)), col);
    }
}

fn eloth_the_ignited(state: &mut GameState, cards: &[Card], this: Use) {
    let in_front = tiles_in_front(this.player, this.row, this.col);
    let Some(&enemy) = find_targets(state, cards, this.player, Kind::EnemyUnit, &in_front).first() else {
        return;
    };
    let eloth = state.board.get(this.row, this.col).unwrap().unit_id;
    let on_the_way = in_front.iter().take_while(|&&tile| tile != enemy);
    if let Some(&(row, col)) = on_the_way.filter(|&&(row, col)| is_empty(state, row, col)).last() {
        move_unit(state, this.row, this.col, row, col);
    }

    let (row, col) = push_away(state, (enemy.0 - forward(this.player), enemy.1), enemy);
    deal_damage(state, row, col, this.amount);
    if strength_at(state, row, col) == 0 {
        // Clear the tile first, so Eloth can move into it
        resolve_deaths(state, cards);
        if let Some((row, col)) = find_unit(state, eloth) {
            step_forward(state, cards, row, col);
        }
    }
}

/// The Dragon can land on the tile the Embers just died on
fn embers_of_chaos(state: &mut GameState, _cards: &[Card], this: Use) {
    if borders_enemy_base(&this) {
        spawn_on_random(state, &this, &tiles_in_row(this.row), 1);
    }
}

fn emerald_towers(state: &mut GameState, cards: &[Card], this: Use) {
    let in_front = tiles_in_front(this.player, this.row, this.col);
    let units = find_targets(state, cards, this.player, Kind::FriendlyUnit, &in_front);
    strengthen_all(state, &units, this.amount);
}

fn enraged_cowards(state: &mut GameState, cards: &[Card], this: Use) {
    let types = friendly_type_count(state, cards, &this);
    gain(state, &this, this.amount * types);
}

fn erratic_neglects(state: &mut GameState, _cards: &[Card], this: Use) {
    let status = ALL_STATUSES[state.rng.below(ALL_STATUSES.len())];
    give_status(state, this.row, this.col, status);
}

/// The number of friendly units includes the Mousers
fn excited_mousers(state: &mut GameState, cards: &[Card], this: Use) {
    let count = find_targets(state, cards, this.player, Kind::FriendlyUnit, &all_tiles()).len();
    let enemies = find_targets(state, cards, this.player, Kind::EnemyUnit, &all_tiles());
    let lucky = state.rng.sample(&enemies, count);
    confuse_all(state, &lucky);
}

fn execution(state: &mut GameState, _cards: &[Card], this: Use) {
    deal_damage(state, this.row, this.col, this.amount);
}

fn faun_companions(state: &mut GameState, cards: &[Card], this: Use) {
    let bordering = bordering_tiles(this.row, this.col);
    let satyrs = friendly_type(state, cards, &this, UnitType::Satyr, &bordering);
    strengthen_random(state, &satyrs, this.amount);
}

fn felflares(state: &mut GameState, cards: &[Card], this: Use) {
    let enemies = find_targets(state, cards, this.player, Kind::Enemy, &surrounding_tiles(this.row, this.col));
    if let Some((row, col)) = pick_random(&mut state.rng, &enemies) {
        deal_damage(state, row, col, this.amount);
    }
}

fn feral_shamans(state: &mut GameState, cards: &[Card], this: Use) {
    if let Some((row, col)) = attacked_unit(state, cards, &this) {
        if strength_at(state, row, col) > strength_at(state, this.row, this.col) {
            drain(state, &this, row, col, this.amount);
        }
    }
}

fn first_mutineer(state: &mut GameState, cards: &[Card], this: Use) {
    let mut choices = state.players[this.player].hand.clone();
    choices.retain(|&card| !cards[card].unit_types.contains(&UnitType::Pirate));
    if !choices.is_empty() {
        let card = choices[state.rng.below(choices.len())];
        discard(state, this.player, card);
    }
}

fn fleshmenders(state: &mut GameState, cards: &[Card], this: Use) {
    let bordering = bordering_tiles(this.row, this.col);
    let friends = find_targets(state, cards, this.player, Kind::Friendly, &bordering);
    strengthen_random(state, &friends, this.amount);
}

fn flooding_the_gates(state: &mut GameState, cards: &[Card], this: Use) {
    let mut enemies = find_targets(state, cards, this.player, Kind::EnemyUnit, &all_tiles());
    enemies.retain(|&(row, _)| row == baseline(this.player));
    damage_all(state, &enemies, this.amount);
}

fn fluffy_badboxers(state: &mut GameState, cards: &[Card], this: Use) {
    let mut weak = find_targets(state, cards, this.player, Kind::EnemyUnit, &all_tiles());
    weak.retain(|&(row, col)| strength_at(state, row, col) <= this.amount);
    confuse_all(state, &weak);
}

fn fortification_tonic(state: &mut GameState, cards: &[Card], this: Use) {
    let structures = find_targets(state, cards, this.player, Kind::FriendlyStructure, &all_tiles());
    let units = find_targets(state, cards, this.player, Kind::FriendlyUnit, &tiles_around_any(&structures));
    strengthen_all(state, &units, this.amount);
}

fn froglet_strays(state: &mut GameState, cards: &[Card], this: Use) {
    let enemies = find_targets(state, cards, this.player, Kind::EnemyUnit, &surrounding_tiles(this.row, this.col));
    gain(state, &this, this.amount * enemies.len() as i32);
}

fn frontline_engineers(state: &mut GameState, cards: &[Card], this: Use) {
    let structures = find_targets(state, cards, this.player, Kind::FriendlyStructure, &all_tiles());
    gain(state, &this, this.amount * structures.len() as i32);
}

fn frosthexers(state: &mut GameState, cards: &[Card], this: Use) {
    let bordering = bordering_tiles(this.row, this.col);
    let enemies = find_targets(state, cards, this.player, Kind::EnemyUnit, &bordering);
    freeze_all(state, &enemies);
}

fn function_wilds(state: &mut GameState, cards: &[Card], this: Use) {
    let around = surrounding_tiles(this.row, this.col);
    let units = find_targets(state, cards, this.player, Kind::FriendlyUnit, &around);
    vitalize(state, this.row, this.col);
    for (row, col) in state.rng.sample(&units, this.amount as usize) {
        vitalize(state, row, col);
    }
}

fn gathering_troupe(state: &mut GameState, _cards: &[Card], this: Use) {
    spawn_on_random(state, &this, &tiles_in_row(baseline(this.player)), 1);
}

fn glacier_palace(state: &mut GameState, cards: &[Card], this: Use) {
    if let Some((row, col)) = most_forward(state, cards, &this, Kind::EnemyUnit) {
        freeze(state, row, col);
    }
}

fn gray_the_balancer(state: &mut GameState, cards: &[Card], this: Use) {
    let friends = find_targets(state, cards, this.player, Kind::FriendlyUnit, &all_tiles());
    let enemies = find_targets(state, cards, this.player, Kind::EnemyUnit, &all_tiles());
    if friends.len() == enemies.len() {
        return;
    }
    let bigger_side = if friends.len() > enemies.len() { friends } else { enemies };
    let weakest = weakest(state, bigger_side);
    if let Some((row, col)) = pick_random(&mut state.rng, &weakest) {
        destroy(state, row, col);
    }
}

fn green_prototypes(state: &mut GameState, cards: &[Card], this: Use) {
    let enemies = find_targets(state, cards, this.player, Kind::EnemyUnit, &all_tiles());
    if let Some((row, col)) = pick_random(&mut state.rng, &enemies) {
        give_strength(state, row, col, this.amount);
        vitalize(state, row, col);
    }
}

fn greengale_serpents(state: &mut GameState, cards: &[Card], this: Use) {
    if attacked_unit(state, cards, &this).is_some() {
        let around = surrounding_tiles(this.row, this.col);
        let dragons = friendly_type(state, cards, &this, UnitType::Dragon, &around);
        gain(state, &this, this.amount);
        strengthen_random(state, &dragons, this.amount);
    }
}

fn greenwood_ancients(state: &mut GameState, cards: &[Card], this: Use) {
    let own_strength = strength_at(state, this.row, this.col);
    let mut enemies = find_targets(state, cards, this.player, Kind::EnemyUnit, &all_tiles());
    enemies.retain(|&(row, col)| strength_at(state, row, col) > own_strength);
    gain(state, &this, this.amount * enemies.len() as i32);
}

fn hair_raising_cats(state: &mut GameState, cards: &[Card], this: Use) {
    let around = surrounding_tiles(this.row, this.col);
    let mut enemies = find_targets(state, cards, this.player, Kind::EnemyUnit, &around);
    enemies.retain(|&(row, col)| {
        is_confused(state, row, col) && can_be_forced(state, cards, this.player, (row, col))
    });
    if let Some((row, col)) = pick_random(&mut state.rng, &enemies) {
        force_attack(state, cards, row, col);
    }
}

fn hairy_chestnuts(state: &mut GameState, _cards: &[Card], this: Use) {
    let enemy = opponent(this.player);
    let drained = this.amount.min(this.damage).min(state.players[enemy].base_health);
    damage_base(state, enemy, drained, this.player);
    gain(state, &this, drained);
}

fn head_start(state: &mut GameState, _cards: &[Card], this: Use) {
    let mut tiles = placement_tiles(state, this.player);
    tiles.retain(|&(row, _)| row == frontline(state, this.player));
    spawn_on_random(state, &this, &tiles, 1);
}

fn hearthguards(state: &mut GameState, cards: &[Card], this: Use) {
    let bordering = bordering_tiles(this.row, this.col);
    let structures = find_targets(state, cards, this.player, Kind::FriendlyStructure, &bordering);
    if !structures.is_empty() || borders_own_base(&this) {
        gain(state, &this, this.amount);
    }
}

fn heliotroopers(state: &mut GameState, _cards: &[Card], this: Use) {
    poison(state, this.row, this.col);
}

fn heralds_hymn(state: &mut GameState, cards: &[Card], this: Use) {
    gain(state, &this, this.amount);
    let mut row_tiles = movement_order(this.player).to_vec();
    row_tiles.retain(|&(row, _)| row == this.row);
    let mut units = Vec::new();
    for (row, col) in find_targets(state, cards, this.player, Kind::FriendlyUnit, &row_tiles) {
        units.push(state.board.get(row, col).unwrap().unit_id);
    }
    for unit_id in units {
        if state.winner.is_some() {
            return;
        }
        // An earlier unit's fight might have killed this one or moved it
        if let Some((row, col)) = find_unit(state, unit_id) {
            step_forward(state, cards, row, col);
        }
    }
}

fn high_priestess_klaxi(state: &mut GameState, cards: &[Card], this: Use) {
    let units = others(state, cards, &this, Kind::Unit);
    let weakest = weakest(state, units);
    for &(row, col) in &weakest {
        destroy(state, row, col);
    }
    // Clear the tiles first, so the Ravens have somewhere to go
    resolve_deaths(state, cards);
    spawn_on_all(state, &this, &weakest);
}

fn hunters_vengeance(state: &mut GameState, cards: &[Card], this: Use) {
    let units = find_targets(state, cards, this.player, Kind::Unit, &all_tiles());
    for unit_type in primary_types(state, cards, &units) {
        let mut same_type = units.clone();
        same_type.retain(|&(row, col)| has_type(state, cards, row, col, unit_type));
        if let Some((row, col)) = pick_random(&mut state.rng, &same_type) {
            deal_damage(state, row, col, this.amount);
        }
    }
}

fn iceflakes(state: &mut GameState, _cards: &[Card], this: Use) {
    freeze(state, this.row, this.col);
}

fn icicle_burst(state: &mut GameState, _cards: &[Card], this: Use) {
    if !is_frozen(state, this.row, this.col) {
        freeze(state, this.row, this.col);
        return;
    }
    deal_damage(state, this.row, this.col, this.amount);
    if strength_at(state, this.row, this.col) == 0 {
        gain_mana(state, this.player, this.second_amount);
    }
}

fn insightful_whisperers(state: &mut GameState, cards: &[Card], this: Use) {
    let Some(attacked) = attacked_unit(state, cards, &this) else {
        return;
    };
    let friends = find_targets(state, cards, this.player, Kind::FriendlyUnit, &all_tiles());
    if friends.iter().any(|&tile| share_primary_type(state, cards, tile, attacked)) {
        deal_damage(state, attacked.0, attacked.1, this.amount);
    }
}

fn kindreds_grace(state: &mut GameState, cards: &[Card], this: Use) {
    let target_type = main_type(state, cards, this.row, this.col);
    let mut units = others(state, cards, &this, Kind::FriendlyUnit);
    units.retain(|&(row, col)| target_type.is_some() && main_type(state, cards, row, col) == target_type);
    gain(state, &this, this.amount);
    strengthen_all(state, &units, this.second_amount);
}

fn leafpatters(state: &mut GameState, cards: &[Card], this: Use) {
    let around = surrounding_tiles(this.row, this.col);
    if find_targets(state, cards, this.player, Kind::FriendlyUnit, &around).is_empty() {
        gain(state, &this, this.amount);
    }
}

fn linked_golems(state: &mut GameState, cards: &[Card], this: Use) {
    let bordering = bordering_tiles(this.row, this.col);
    let constructs = friendly_type(state, cards, &this, UnitType::Construct, &bordering);
    if !constructs.is_empty() {
        gain(state, &this, this.amount);
        strengthen_random(state, &constructs, this.amount);
    }
}

fn ludic_matriarchs(state: &mut GameState, cards: &[Card], this: Use) {
    let bordering = bordering_tiles(this.row, this.col);
    let dragons = friendly_type(state, cards, &this, UnitType::Dragon, &bordering);
    if let Some((row, col)) = pick_random(&mut state.rng, &dragons) {
        spawn_on_all(state, &this, &bordering);
        spawn_on_all(state, &this, &bordering_tiles(row, col));
    }
}

fn marked_as_prey(state: &mut GameState, cards: &[Card], this: Use) {
    damage_and_replace(state, cards, &this, this.row, this.col);
}

/// The enemy base takes as much damage as the units did in total
fn martyr_spongers(state: &mut GameState, cards: &[Card], this: Use) {
    let mut units = friendly_types(state, cards, &this, &[UnitType::Ancient, UnitType::Undead]);
    units.retain(|&tile| tile != (this.row, this.col));
    let mut total = 0;
    for (row, col) in state.rng.sample(&units, this.second_amount as usize) {
        total += this.amount.min(strength_at(state, row, col));
        deal_damage(state, row, col, this.amount);
    }
    damage_base(state, opponent(this.player), total, this.player);
}

/// The damage goes around the confused unit and doesn't hit the unit itself
fn melodious_sisters(state: &mut GameState, cards: &[Card], this: Use) {
    if let Some((row, col)) = attacked_unit(state, cards, &this) {
        if is_confused(state, row, col) {
            damage_enemies_around(state, cards, &this, &[(row, col)]);
        }
    }
}

fn midwinter_chaos(state: &mut GameState, cards: &[Card], this: Use) {
    let mut frozen = find_targets(state, cards, this.player, Kind::EnemyUnit, &all_tiles());
    frozen.retain(|&(row, col)| is_frozen(state, row, col));
    damage_all(state, &frozen, this.amount);

    let mut weak = find_targets(state, cards, this.player, Kind::EnemyUnit, &all_tiles());
    weak.retain(|&(row, col)| strength_at(state, row, col) <= this.second_amount);
    freeze_all(state, &weak);
}

fn minion_launchers(state: &mut GameState, cards: &[Card], this: Use) {
    let mut sides = vec![(this.row, this.col - 1), (this.row, this.col + 1)];
    sides.retain(|&(row, col)| on_board(row, col));
    let mut units = find_targets(state, cards, this.player, Kind::FriendlyUnit, &sides);
    units.retain(|&(row, col)| !has_type(state, cards, row, col, UnitType::Hero));
    if let Some((row, col)) = pick_random(&mut state.rng, &units) {
        deal_damage(state, row, col, this.amount);
        damage_first_enemy_in_front(state, cards, this);
    }
}

fn moments_peace(state: &mut GameState, cards: &[Card], this: Use) {
    let around = surrounding_tiles(this.row, this.col);
    let enemies = find_targets(state, cards, this.player, Kind::EnemyUnit, &around);
    gain(state, &this, this.amount);
    freeze_all(state, &enemies);
}

fn moonlit_aerie(state: &mut GameState, cards: &[Card], this: Use) {
    let satyrs = friendly_type(state, cards, &this, UnitType::Satyr, &all_tiles());
    strengthen_all(state, &satyrs, this.amount);
}

fn mystwives(state: &mut GameState, cards: &[Card], this: Use) {
    let own_strength = strength_at(state, this.row, this.col);
    let bordering = bordering_tiles(this.row, this.col);
    let units = find_targets(state, cards, this.player, Kind::FriendlyUnit, &bordering);
    if units.iter().any(|&(row, col)| strength_at(state, row, col) > own_strength) {
        gain(state, &this, this.amount);
    }
}

fn needle_blast(state: &mut GameState, cards: &[Card], this: Use) {
    let enemies = enemies_and_base(state, cards, &this);
    for enemy in state.rng.sample(&enemies, this.second_amount as usize) {
        damage_enemy(state, &this, enemy, this.amount);
    }
}

fn noble_vigilantes(state: &mut GameState, cards: &[Card], this: Use) {
    let others = others(state, cards, &this, Kind::FriendlyUnit);
    if let Some(&(row, col)) = weakest(state, others).first() {
        let strength = strength_at(state, row, col);
        damage_attacked(state, cards, Use { amount: strength, ..this });
    }
}

fn obelisk_of_souls(state: &mut GameState, cards: &[Card], this: Use) {
    if let Some((row, col)) = strongest_enemy_unit(state, cards, &this) {
        drain(state, &this, row, col, this.amount);
    }
}

fn obsidian_butchers(state: &mut GameState, cards: &[Card], this: Use) {
    let mut units = others(state, cards, &this, Kind::Unit);
    units.retain(|&(row, col)| strength_at(state, row, col) == 1);
    for (row, col) in units {
        drain(state, &this, row, col, this.amount);
    }
}

fn olf_the_hammer(state: &mut GameState, _cards: &[Card], this: Use) {
    if borders_own_base(&this) {
        strengthen_base(state, this.player, this.amount);
    }
}

fn orgone_leechers(state: &mut GameState, cards: &[Card], this: Use) {
    // This count includes the Leechers
    let helpers = friendly_types(state, cards, &this, &[UnitType::Ancient, UnitType::Frostling]).len() as i32 - 1;
    lose_mana(state, this.player, (this.amount - this.second_amount * helpers).max(0));
    let mut in_front = tiles_in_front(this.player, this.row, this.col);
    in_front.truncate(1);
    let enemies = find_targets(state, cards, this.player, Kind::EnemyUnit, &in_front);
    freeze_all(state, &enemies);
}

fn ozone_purifiers(state: &mut GameState, cards: &[Card], this: Use) {
    let here = (this.row, this.col);
    let bordering = bordering_tiles(this.row, this.col);
    let mut enemies = find_targets(state, cards, this.player, Kind::EnemyUnit, &bordering);
    enemies.retain(|&enemy| push_destination(state, here, enemy) != enemy);
    if let Some(enemy) = pick_random(&mut state.rng, &enemies) {
        push_away(state, here, enemy);
    }
}

fn pan_heralds(state: &mut GameState, cards: &[Card], this: Use) {
    let around = surrounding_tiles(this.row, this.col);
    let units = find_targets(state, cards, this.player, Kind::FriendlyUnit, &around);
    strengthen_all(state, &units, this.amount);
}

fn plague_monarchs(state: &mut GameState, cards: &[Card], this: Use) {
    for (row, col) in friendly_types(state, cards, &this, &[UnitType::Ancient, UnitType::Toad]) {
        let mut poisoned = find_targets(state, cards, this.player, Kind::PoisonedUnit, &surrounding_tiles(row, col));
        poisoned.retain(|&(row, col)| state.board.get(row, col).unwrap().owner != this.player);
        if let Some((enemy_row, enemy_col)) = pick_random(&mut state.rng, &poisoned) {
            drain(state, &Use { row, col, ..this }, enemy_row, enemy_col, this.amount);
        }
    }
}

fn potion_of_growth(state: &mut GameState, _cards: &[Card], this: Use) {
    gain(state, &this, this.amount);
    vitalize(state, this.row, this.col);
}

fn powder_tower(state: &mut GameState, cards: &[Card], this: Use) {
    let enemies = find_targets(state, cards, this.player, Kind::Enemy, &all_tiles());
    damage_all(state, &enemies, this.amount);
    damage_base(state, opponent(this.player), this.amount, this.player);
    destroy(state, this.row, this.col);
}

fn pricey_freedom(state: &mut GameState, cards: &[Card], this: Use) {
    let (row, col) = landing_tile(state, this.player, this.row, this.col).unwrap();
    move_unit(state, this.row, this.col, row, col);
    let others = others(state, cards, &Use { row, col, ..this }, Kind::FriendlyUnit);
    if let Some((row, col)) = pick_random(&mut state.rng, &others) {
        destroy(state, row, col);
    }
}

/// The furthest empty tile up to 3 tiles ahead
fn landing_tile(state: &GameState, player: usize, row: i32, col: i32) -> Option<Tile> {
    let mut tiles = tiles_in_front(player, row, col);
    tiles.truncate(3);
    tiles.retain(|&(row, col)| is_empty(state, row, col));
    tiles.last().copied()
}

/// The unit needs somewhere to land, and there has to be another one to destroy
fn can_fly_for_a_price(state: &GameState, cards: &[Card], player: usize, tile: Tile) -> bool {
    let units = find_targets(state, cards, player, Kind::FriendlyUnit, &all_tiles());
    units.len() >= 2 && landing_tile(state, player, tile.0, tile.1).is_some()
}

fn prime_oracle_bragda(state: &mut GameState, cards: &[Card], this: Use) {
    let own_strength = strength_at(state, this.row, this.col);
    let mut weaker = others(state, cards, &this, Kind::FriendlyUnit);
    weaker.retain(|&(row, col)| strength_at(state, row, col) < own_strength);
    for (row, col) in state.rng.sample(&weaker, this.amount as usize) {
        let missing = own_strength - strength_at(state, row, col);
        give_strength(state, row, col, missing);
    }
}

fn project_ph03_nix(state: &mut GameState, _cards: &[Card], this: Use) {
    if !borders_own_base(&this) && !borders_enemy_base(&this) {
        spawn_on_random(state, &this, &tiles_in_row(baseline(this.player)), 1);
    }
}

fn quakefall_of_the_skies(state: &mut GameState, cards: &[Card], this: Use) {
    let mut structures = find_targets(state, cards, this.player, Kind::Structure, &all_tiles());
    structures.retain(|&(row, col)| !is_temple(state, cards, row, col));
    damage_all(state, &structures, this.amount);
    let enemies = find_targets(state, cards, this.player, Kind::Enemy, &tiles_around_any(&structures));
    damage_all(state, &enemies, this.amount);
}

fn rain_of_frogs(state: &mut GameState, _cards: &[Card], this: Use) {
    let tiles = placement_tiles(state, this.player);
    spawn_on_random(state, &this, &tiles, this.second_amount);
}

fn razor_sharp_lynxes(state: &mut GameState, cards: &[Card], this: Use) {
    if find_targets(state, cards, this.player, Kind::Enemy, &bordering_tiles(this.row, this.col)).is_empty() {
        give_speed(state, this.row, this.col, 1);
    } else {
        gain(state, &this, this.amount);
    }
}

/// Spawns one Knight next to each Knight it picks
fn retired_commanders(state: &mut GameState, cards: &[Card], this: Use) {
    let mut knights = others(state, cards, &this, Kind::FriendlyUnit);
    knights.retain(|&(row, col)| has_type(state, cards, row, col, UnitType::Knight));
    for (row, col) in state.rng.sample(&knights, this.second_amount as usize) {
        spawn_on_random(state, &this, &bordering_tiles(row, col), 1);
    }
}

fn scrapped_planners(state: &mut GameState, _cards: &[Card], this: Use) {
    let change = this.amount - strength_at(state, this.row, this.col);
    if change > 0 {
        gain(state, &this, change);
    } else {
        lose_strength(state, this.row, this.col, -change);
    }
}

fn sharpfist_exiles(state: &mut GameState, cards: &[Card], this: Use) {
    let enemies = find_targets(state, cards, this.player, Kind::EnemyUnit, &all_tiles());
    gain(state, &this, this.amount * enemies.len() as i32);
}

fn siegebreakers(state: &mut GameState, cards: &[Card], this: Use) {
    let around = surrounding_tiles(this.row, this.col);
    let structures = find_targets(state, cards, this.player, Kind::EnemyStructure, &around);
    damage_all(state, &structures, this.amount);
}

// TODO: double check in the real game that this counts as damage
fn siren_of_the_seas(state: &mut GameState, cards: &[Card], this: Use) {
    if let Some((row, col)) = attacked_unit(state, cards, &this) {
        cut_down_to(state, row, col, this.amount);
    }
}

fn snowdrifts(state: &mut GameState, cards: &[Card], this: Use) {
    let around = surrounding_tiles(this.row, this.col);
    let enemies = find_targets(state, cards, this.player, Kind::Enemy, &around);
    let strength = strength_at(state, this.row, this.col);
    let lucky = state.rng.sample(&enemies, this.amount as usize);
    damage_all(state, &lucky, strength);
}

fn snowmasons(state: &mut GameState, cards: &[Card], this: Use) {
    let around = surrounding_tiles(this.row, this.col);
    let units = find_targets(state, cards, this.player, Kind::FriendlyUnit, &around);
    for _ in 0..this.amount {
        strengthen_random(state, &units, 1);
    }
}

/// Every poisoned unit, the enemy's too
fn soap_cleanse(state: &mut GameState, cards: &[Card], this: Use) {
    for (row, col) in find_targets(state, cards, this.player, Kind::PoisonedUnit, &all_tiles()) {
        give_strength(state, row, col, this.amount);
        vitalize(state, row, col);
    }
}

fn soulcrushers(state: &mut GameState, cards: &[Card], this: Use) {
    if let Some((row, col)) = attacked_unit(state, cards, &this) {
        if strength_at(state, row, col) < strength_at(state, this.row, this.col) {
            destroy(state, row, col);
        }
    }
}

fn spare_dragonling(state: &mut GameState, cards: &[Card], this: Use) {
    let dragons = friendly_type(state, cards, &this, UnitType::Dragon, &all_tiles());
    strengthen_random(state, &dragons, this.amount);
}

/// The confusion makes the first of the two steps go sideways
fn sparkly_kitties(state: &mut GameState, cards: &[Card], this: Use) {
    let others = others(state, cards, &this, Kind::FriendlyUnit);
    let friend = pick_random(&mut state.rng, &others);
    confuse(state, this.row, this.col);
    if let Some((row, col)) = friend {
        confuse(state, row, col);
    }
    give_speed(state, this.row, this.col, this.amount);
}

fn spellbinder_zhevana(state: &mut GameState, cards: &[Card], this: Use) {
    let in_front = tiles_in_front(this.player, this.row, this.col);
    for (row, col) in find_targets(state, cards, this.player, Kind::FrozenUnit, &in_front) {
        deal_damage(state, row, col, this.amount);
        if strength_at(state, row, col) == 0 {
            gain_mana(state, this.player, this.second_amount);
        }
    }
}

fn stoic_protectors(state: &mut GameState, cards: &[Card], this: Use) {
    let around = surrounding_tiles(this.row, this.col);
    let enemies = find_targets(state, cards, this.player, Kind::EnemyUnit, &around);
    for (row, col) in state.rng.sample(&enemies, this.amount as usize) {
        disable(state, row, col);
    }
}

fn summon_militia(state: &mut GameState, _cards: &[Card], this: Use) {
    let tiles = placement_tiles(state, this.player);
    spawn_on_random(state, &this, &tiles, 1);
}

fn sunbeam_serpents(state: &mut GameState, cards: &[Card], this: Use) {
    let mut dragons = friendly_type(state, cards, &this, UnitType::Dragon, &all_tiles());
    dragons.retain(|&tile| tile != (this.row, this.col));
    if let Some(&(row, col)) = strongest(state, dragons).first() {
        let strength = strength_at(state, row, col);
        gain(state, &this, strength);
    }
}

fn swarmcallers(state: &mut GameState, cards: &[Card], this: Use) {
    let bordering = bordering_tiles(this.row, this.col);
    let satyrs = friendly_type(state, cards, &this, UnitType::Satyr, &bordering);
    gain(state, &this, this.amount * satyrs.len() as i32);
}

fn sweetcap_kittens(state: &mut GameState, cards: &[Card], this: Use) {
    let in_front = tiles_in_front(this.player, this.row, this.col);
    let enemies = find_targets(state, cards, this.player, Kind::EnemyUnit, &in_front);
    confuse_all(state, &enemies);
}

fn tegor_the_vengeful(state: &mut GameState, cards: &[Card], this: Use) {
    match state.rng.below(3) {
        0 => strengthen_another_unit(state, cards, this),
        1 => damage_random_enemy(state, cards, &this, this.second_amount),
        _ => {
            let tiles = placement_tiles(state, this.player);
            spawn_on_random(state, &Use { amount: this.third_amount, ..this }, &tiles, 1);
        }
    }
}

fn temple_guardians(state: &mut GameState, cards: &[Card], this: Use) {
    let bordering = bordering_tiles(this.row, this.col);
    for (row, col) in find_targets(state, cards, this.player, Kind::FriendlyStructure, &bordering) {
        if is_temple(state, cards, row, col) {
            spawn_on_all(state, &this, &bordering_tiles(row, col));
        }
    }
    if borders_own_base(&this) {
        spawn_on_all(state, &this, &tiles_in_row(this.row));
    }
}

fn temple_of_focus(state: &mut GameState, cards: &[Card], this: Use) {
    let in_front = tiles_in_front(this.player, this.row, this.col);
    for (row, col) in find_targets(state, cards, this.player, Kind::FriendlyUnit, &in_front) {
        remove_status(state, row, col, Status::Confusion);
        give_speed(state, row, col, this.amount);
    }
}

fn temple_of_life(state: &mut GameState, cards: &[Card], this: Use) {
    let units = find_targets(state, cards, this.player, Kind::FriendlyUnit, &all_tiles());
    for (row, col) in state.rng.sample(&units, this.amount as usize) {
        vitalize(state, row, col);
    }
    let mut tiles = vec![(this.row - 1, this.col), (this.row + 1, this.col)];
    tiles.retain(|&(row, col)| on_board(row, col));
    spawn_on_random(state, &Use { amount: this.second_amount, ..this }, &tiles, 1);
}

fn temple_of_space(state: &mut GameState, cards: &[Card], this: Use) {
    let temple = state.board.get(this.row, this.col).unwrap().card;
    let mut older = others(state, cards, &this, Kind::FriendlyStructure);
    older.retain(|&(row, col)| state.board.get(row, col).unwrap().card == temple);
    let Some(&(old_row, old_col)) = older.first() else {
        return_as_cheaper_copy(state, cards, this.player, temple);
        return;
    };

    let around = surrounding_tiles(old_row, old_col);
    let mut waiting = find_targets(state, cards, this.player, Kind::Unit, &around);
    for _ in 0..this.amount {
        // Units keep their position relative to the temple. A tile can open up when another unit leaves it.
        let new_tile = |(row, col): Tile| (row - old_row + this.row, col - old_col + this.col);
        let mut ready = waiting.clone();
        ready.retain(|&tile| {
            let (row, col) = new_tile(tile);
            on_board(row, col) && is_empty(state, row, col)
        });
        let Some(tile) = pick_random(&mut state.rng, &ready) else {
            break;
        };
        waiting.retain(|&other| other != tile);
        // The front line can't fall back during your own turn, even if the unit holding it leaves
        state.frontline_mark = Some(frontline(state, this.player));
        let (row, col) = new_tile(tile);
        move_unit(state, tile.0, tile.1, row, col);
    }
    destroy(state, old_row, old_col);
}

/// Take a card that was just played back out of the deck, and put its cheaper copy in the hand
fn return_as_cheaper_copy(state: &mut GameState, cards: &[Card], player: usize, card: usize) {
    let copy = cards[card].cheaper_copy.unwrap();
    let player = &mut state.players[player];
    let position = player.deck.iter().position(|entry| entry.card == card).unwrap();
    player.deck.remove(position);
    player.hand.push(copy);
    player.history.push(PastMove::Return(copy));
}

/// The weaker base is always at 1 or more, so stopping the stronger one at 1 means nobody loses from this
fn temple_of_the_heart(state: &mut GameState, _cards: &[Card], this: Use) {
    let health = [state.players[0].base_health, state.players[1].base_health];
    if health[0] != health[1] {
        let stronger = if health[0] > health[1] { 0 } else { 1 };
        let moved = this.amount.min(health[stronger] - 1);
        damage_base(state, stronger, moved, this.player);
        strengthen_base(state, opponent(stronger), moved);
    }
}

fn terrific_slayers(state: &mut GameState, cards: &[Card], this: Use) {
    if let Some((row, col)) = attacked_unit(state, cards, &this) {
        if has_type(state, cards, row, col, UnitType::Dragon) {
            deal_damage(state, row, col, this.amount);
        }
    }
}

fn terrifying_behemoths(state: &mut GameState, cards: &[Card], this: Use) {
    let types = friendly_type_count(state, cards, &this);
    let around = surrounding_tiles(this.row, this.col);
    for (row, col) in find_targets(state, cards, this.player, Kind::EnemyUnit, &around) {
        lose_strength(state, row, col, this.amount * types);
    }
}

fn the_hearth(state: &mut GameState, cards: &[Card], this: Use) {
    let others = others(state, cards, &this, Kind::Friendly);
    strengthen_random(state, &others, this.amount);
}

/// Goes through the units in the order they move. Poison and vitality replace each other, so the last one stolen stays.
fn timber_alchemists(state: &mut GameState, cards: &[Card], this: Use) {
    let mut stolen = Vec::new();
    for (row, col) in find_targets(state, cards, this.player, Kind::FriendlyUnit, &movement_order(this.player)) {
        if (row, col) == (this.row, this.col) {
            continue;
        }
        for status in ALL_STATUSES {
            if remove_status(state, row, col, status) {
                give_status(state, this.row, this.col, status);
                if !stolen.contains(&status) {
                    stolen.push(status);
                }
            }
        }
    }
    gain(state, &this, this.amount * stolen.len() as i32);
}

/// The target's "on death" ability goes first, and anything it spawns isn't hit
fn toxic_sacrifice(state: &mut GameState, cards: &[Card], this: Use) {
    let mut unit_ids = Vec::new();
    for (row, col) in find_targets(state, cards, this.player, Kind::Unit, &surrounding_tiles(this.row, this.col)) {
        unit_ids.push(state.board.get(row, col).unwrap().unit_id);
    }
    destroy(state, this.row, this.col);
    resolve_deaths(state, cards);
    for unit_id in unit_ids {
        if let Some((row, col)) = find_unit(state, unit_id) {
            deal_damage(state, row, col, this.amount);
            poison(state, row, col);
        }
    }
}

fn trekking_aldermen(state: &mut GameState, cards: &[Card], this: Use) {
    let enemies = find_targets(state, cards, this.player, Kind::EnemyUnit, &all_tiles());
    spread_damage_on_tiles(state, &this, &enemies, this.damage);
}

fn trueshot_post(state: &mut GameState, cards: &[Card], this: Use) {
    if let Some((row, col)) = most_forward(state, cards, &this, Kind::Enemy) {
        deal_damage(state, row, col, this.amount);
    }
}

fn trusty_shepherds(state: &mut GameState, cards: &[Card], this: Use) {
    let others = others(state, cards, &this, Kind::FriendlyUnit).len() as i32;
    gain(state, &this, this.amount * others.min(this.second_amount));
}

fn twilight_prowlers(state: &mut GameState, _cards: &[Card], this: Use) {
    if borders_own_base(&this) {
        give_speed(state, this.row, this.col, this.amount);
    }
}

fn ubass_the_hunter(state: &mut GameState, cards: &[Card], this: Use) {
    let around = surrounding_tiles(this.row, this.col);
    let units = find_targets(state, cards, this.player, Kind::Unit, &around);
    for _ in primary_types(state, cards, &units) {
        damage_random_enemy(state, cards, &this, this.amount);
    }
}

fn underground_spring(state: &mut GameState, _cards: &[Card], this: Use) {
    let moved = this.amount.min(strength_at(state, this.row, this.col));
    lose_strength(state, this.row, this.col, moved);
    strengthen_base(state, this.player, moved);
}

fn unhealthy_hysteria(state: &mut GameState, cards: &[Card], this: Use) {
    force_attack(state, cards, this.row, this.col);
}

fn can_be_forced(state: &GameState, cards: &[Card], _player: usize, (row, col): Tile) -> bool {
    !forced_targets(state, cards, row, col).is_empty()
}

fn unstable_build(state: &mut GameState, _cards: &[Card], this: Use) {
    deal_damage(state, this.row, this.col, this.amount);
}

fn upgrade_point(state: &mut GameState, cards: &[Card], this: Use) {
    let around = surrounding_tiles(this.row, this.col);
    let constructs = friendly_type(state, cards, &this, UnitType::Construct, &around);
    strengthen_all(state, &constructs, this.amount);
}

/// It hurts its own side instead when it's forced to attack it
fn victors_of_the_melee(state: &mut GameState, cards: &[Card], this: Use) {
    let around = surrounding_tiles(this.row, this.col);
    let kind = if this.forced { Kind::Friendly } else { Kind::Enemy };
    let targets = find_targets(state, cards, this.player, kind, &around);
    damage_all(state, &targets, this.amount);
}

fn vindicators(state: &mut GameState, cards: &[Card], this: Use) {
    if this.attacked.is_some() {
        damage_enemy_base(state, cards, this);
    }
}

fn vindictive_wretches(state: &mut GameState, cards: &[Card], this: Use) {
    let enemies = find_targets(state, cards, this.player, Kind::EnemyUnit, &all_tiles());
    let mut weakest = weakest(state, enemies);
    weakest.retain(|&(row, col)| strength_at(state, row, col) <= this.amount);
    if let Some((row, col)) = pick_random(&mut state.rng, &weakest) {
        destroy(state, row, col);
    }
}

fn voidsurgers(state: &mut GameState, cards: &[Card], this: Use) {
    let around = surrounding_tiles(this.row, this.col);
    let enemies = find_targets(state, cards, this.player, Kind::Enemy, &around);
    if enemies.len() >= 3 {
        damage_all(state, &enemies, this.amount);
    }
}

fn wandering_wyrms(state: &mut GameState, cards: &[Card], this: Use) {
    let bordering = bordering_tiles(this.row, this.col);
    if friendly_type(state, cards, &this, UnitType::Dragon, &bordering).is_empty() {
        return;
    }
    if let Some((row, col)) = strongest_enemy_unit(state, cards, &this) {
        deal_damage(state, row, col, this.amount);
    }
}

fn wetland_deceivers(state: &mut GameState, cards: &[Card], this: Use) {
    let around = surrounding_tiles(this.row, this.col);
    let units = find_targets(state, cards, this.player, Kind::Unit, &around);
    destroy_weak(state, &units, this.amount);
}

fn wild_saberpaws(state: &mut GameState, cards: &[Card], this: Use) {
    if find_targets(state, cards, this.player, Kind::Unit, &surrounding_tiles(this.row, this.col)).is_empty() {
        give_speed(state, this.row, this.col, 2);
    } else if find_targets(state, cards, this.player, Kind::Unit, &bordering_tiles(this.row, this.col)).is_empty() {
        give_speed(state, this.row, this.col, 1);
    }
}

fn windmakers(state: &mut GameState, cards: &[Card], this: Use) {
    let Some(enemy) = attacked_unit(state, cards, &this) else {
        return;
    };
    if strength_at(state, enemy.0, enemy.1) > strength_at(state, this.row, this.col) {
        let (row, col) = push_away(state, (this.row, this.col), enemy);
        deal_damage(state, row, col, this.amount);
    }
}

fn wisp_cloud(state: &mut GameState, cards: &[Card], this: Use) {
    let Some((row, col)) = attacked_unit(state, cards, &this) else {
        return;
    };
    if is_frozen(state, row, col) && state.board.get(row, col).unwrap().owner != this.player {
        let around = surrounding_tiles(this.row, this.col);
        let mut enemies = find_targets(state, cards, this.player, Kind::EnemyUnit, &around);
        enemies.retain(|&(row, col)| is_frozen(state, row, col));
        damage_all(state, &enemies, this.amount);
    }
}

fn witches_of_the_wild(state: &mut GameState, cards: &[Card], this: Use) {
    let bordering = bordering_tiles(this.row, this.col);
    for (row, col) in find_targets(state, cards, this.player, Kind::Unit, &bordering) {
        drain(state, &this, row, col, this.amount);
    }
}

fn wolfcloaks(state: &mut GameState, cards: &[Card], this: Use) {
    let others = others(state, cards, &this, Kind::FriendlyUnit);
    lose_strength(state, this.row, this.col, this.amount * others.len() as i32);
}

fn xuri_lord_of_life(state: &mut GameState, cards: &[Card], this: Use) {
    let in_front = tiles_in_front(this.player, this.row, this.col);
    let Some(landing) = in_front.iter().position(|&(row, col)| is_empty(state, row, col)) else {
        return;
    };
    let (row, col) = in_front[landing];
    move_unit(state, this.row, this.col, row, col);
    for (row, col) in find_targets(state, cards, this.player, Kind::FriendlyUnit, &in_front[..landing]) {
        give_strength(state, row, col, this.amount);
        vitalize(state, row, col);
    }
}

fn yowling_weavers(state: &mut GameState, cards: &[Card], this: Use) {
    let mut units = others(state, cards, &this, Kind::FriendlyUnit);
    units.retain(|&(row, col)| !has_type(state, cards, row, col, UnitType::Dragon));
    if let Some((row, col)) = pick_random(&mut state.rng, &units) {
        destroy(state, row, col);
    }
}
