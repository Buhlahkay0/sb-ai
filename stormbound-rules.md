# Stormbound Rules Reference (for engine / AI work)

A digest of community-documented Stormbound mechanics, written in my own words from Stormbound Kitty's pages. There is no official rulebook, so treat edge cases as community knowledge, not ground truth. For exact wording and worked examples, read the source pages listed at the bottom.

## 1. Match basics

- 1v1, turn-based, on a grid of tiles, played like checkers. First player is random.
- Win by reducing the opponent's base (fortress) health to 0. Enemy units that reach a base damage it.
- Base health starts at 10 and tops out at 20 (Fortress Level, from collecting and upgrading cards). Ranked caps by league: Diamond/Heroes 20, Platinum 17, Gold 14, Silver 12, Bronze 11, Iron/Starter 10.
- Turn timer is 90 seconds (it keeps running during animations).

## 2. Turn structure

1. Structure phase: your structures resolve their abilities, top to bottom, left to right.
2. Movement phase: your units apply status effects, then move forward, top to bottom, left to right.
3. Play phase: play cards (up to 4 per turn, limited by mana).
4. End of turn: press "End turn" or the timer expires. Per a third-party guide (LevelWinner): draw back up to 4 cards, regain mana, and max mana rises by 1.

## 3. Mana, deck, hand

- Starting mana: first player 3, second player 4. Mana grows by 1 per turn.
- Unspent mana does not carry over in standard rules (that's a Brawl modifier).
- Deck: 12 cards. Hand: 4 cards.
- Cycling: once per turn you may swap one hand card for a random deck card. Per Kitty's drawing guide, cycling = "play" the card into the deck (discard) then draw.
- Faction rule: Neutral cards plus at most one other faction (Shadowfen, Ironclad, Winter, Swarm). Brawl modes can break this.
- Token cards (e.g. from Collector Mirz): can push the deck past 12, exist only for that battle, have no level, 1 movement, 0 mana cost, and names start with "Token".
- Rogue Sheep copies: single-use copies that can be cycled freely, are destroyed when played, and the opponent keeps their own card.

## 4. Card types

- Units: move across the board and hit the base when they reach it.
- Structures: immobile. Act at the start of the turn before movement. Immune to status effects and most displacement or control abilities (drain, convert, push, pull, command), but can take damage and be destroyed.
- Spells: one-time effects.
- Unit "types" are mostly cosmetic but some cards check them. Elder, Ancient and Hero are extra types that matter (see triggers).

## 5. Placement and movement

- Frontline: the furthest row a player can place cards on; depends on friendly units/structures and shifts during battle.
- Baseline: the row adjacent to a player's base.
- Initial movement: units with a boot icon move immediately when placed. Each point of movement follows FIO (forward / inward / outward):
  1. attack an enemy directly in front if there is one;
  2. else attack an enemy to the side, moving inward;
  3. else attack an enemy to the side, moving outward;
  4. else move forward;
  5. repeat until movement is used up.
- Ongoing movement: after placement, units move one tile forward per turn, attacking an enemy directly in front if present. They never move sideways unless confused.
- Random spawns always land within the frontline and never shift it.
- Push: slides a unit along a row/column until blocked by the edge or another unit/structure. Cannot push into a base.
- Pull: only works along the same row/column with nothing in between.
- Command: forces a unit to move forward, ignoring FIO.
- Forced attacks trigger both "before attacking" and "after attacking" abilities.

## 6. Combat resolution

- When effects are simultaneous, defenders (units and bases) resolve first. Base damage applies before the attacker's death trigger.
- Multiple effects on the same side resolve in the attack-pattern order of the non-active player.
- Area damage hits all affected units at once.
- Reducing strength is not damage and does not trigger "after surviving damage" effects.
- Destroy removes a target regardless of its strength.
- Drain damages one unit and gives the same amount of health to another.
- Convert switches a unit to the other player's control.

## 7. Status effects

- Poison: 1 damage at the start of each turn until the unit dies or gets vitality.
- Vitality: +1 strength at the start of each turn until poisoned.
- Freeze: cannot move next turn and ability disabled; lasts one turn.
- Confusion: moves randomly sideways during movement; lasts one turn.
- Disable: loses its ability until it dies.

## 8. Ability triggers

- On play: once, when summoned.
- Before moving: Ancient cards only.
- Before attacking / after attacking: around the attack.
- After surviving damage (STE): Elder cards only.
- On death (DTE): on death, on walking into the base, or any other removal.

### Death trigger (DTE) resolution (Kitty and Derk's trigger guide)

- Two DTE units fight and both die: the attacked unit's DTE resolves first, then the attacker's.
- Several units die at once from area damage: resolve in the non-active player's attack pattern order. On your turn that is right to left, then front to back; on the opponent's turn it is the reverse.
- A unit attacking a base always dies right after the damage lands, and its DTE resolves immediately (moot if the base is destroyed).
- Edge case: a unit spawned onto the tile where another unit just died is not "surrounding" it for buffs.
- A unit spawned by a DTE during a spell's resolution is not hit by that spell's damage, even if it appears before the damage applies.
- Worked examples (Toxic Sacrifice, Crimson Sentry, Dubious Hags) are in the source guide; they are good test cases for an engine.

### Survive trigger (STE) notes

- Elders have STEs, such as draining up to 1 of damage received from a base, dealing up to 3 remaining strength to the enemy in front, randomly giving strength to 2 other friendly units equal to damage received, or destroying enemies in front.
- Same ordering rules as DTE per the guide.
- Poison damage can cause an STE. Forced attacks (e.g. from Hair-Raising Cats) can cause one. Some cards have no STE (Confinement, Siren of the Seas).
- STE resolves after push/pull effects for cards like Eloth the Ignited, Windmakers, Flaming Stream, Armed Schemers.
- Cards with an initial STE then a possible second one (e.g. life-drain before attacking): the first STE only happens if the elder survives it.

## 9. Card drawing (weighted random)

Source: Kitty's "Drawing Mechanics" guide.

- Each deck card has a weight; higher weight means more likely to be drawn.
- Update rule: new weight = old weight x 1.6 + 100.
- Opening: shuffle the deck. The first card gets weight 1; each next card gets (previous weight x 1.6 + 100): 1, 101.6, 262.56, and so on. Draw 4 by weighted random.
- When a card is drawn, its weight resets to 1.
- When a card is played, every other card in the deck (not the hand) is reweighed with the formula. A card just played goes back into the deck with weight 0, so it can't be redrawn the same turn unless another play or cycle reweighs the deck.
- Guide does not state the selection rule. Probability = weight / total deck weight is the natural reading but is an assumption.
- Special cases:
  - Queen of Herds: summons non-Hero Satyrs by uniform random (ignores weight): 1 at levels 1 to 3, 2 at levels 4 to 5. Summoned cards don't trigger a reweigh.
  - Counselor Ahmi and Temple of Space can return to hand with weight 1 (appear to be forced draws).
  - Archdruid Earyn: randomly plays 1 spell (2 at levels 4 to 5) from hand costing up to her mana cost; these plays reweigh the deck.
  - Collector Mirz / Harvesters of Souls: add a card to the deck at weight 1 with no extra reweigh.
  - Pirates: First Mutineer and Goldgrubbers discard a random non-Pirate card into the deck; Goldgrubbers and Freebooters draw by weighted random; Snake Eyes (first card played, full hand) discards the hand and draws 3 to 4.
  - Guardi the Lightbringer: generated cards use an unknown algorithm.

## 10. Levels and upgrades

- Extra copies needed for levels 2 to 5: Common 2/5/12/30 (49 total), Rare 2/4/10/24 (40), Epic 1/3/7/18 (29), Legendary 1/2/5/12 (20).
- Coin costs: 50 (L2), 100 (L3), 300 (L4), 1000 (L5), regardless of rarity.
- Draft mode: everything is level 1 and you can draft cards you don't own.

## 11. Known gaps

The sources I read do not state: exact board dimensions, per-card strength/health values (use the cards JSON), a mana cap, or the exact weighted-selection formula. Kitty's FAQ says its dry-run simulator supports only specific card mechanics correctly, so it is not a complete reference engine.

## Sources

- Rulebook: https://stormbound-kitty-6jouhuujn-stormbound.vercel.app/rulebook
- Drawing Mechanics: https://stormbound-kitty-6jouhuujn-stormbound.vercel.app/guides/drawing
- About Triggers (Kitty and Derk): https://stormbound-kitty-79zsw4amt-stormbound.vercel.app/guides/triggers
- Turn-order summary: https://www.levelwinner.com/?p=91232
- FAQ (cards JSON, simulator coverage): https://stormbound-kitty-fsuggqadj-stormbound.vercel.app/faq
- Site source code: https://github.com/Stormbound-Games/stormbound-kitty
- Main site: https://stormbound-kitty.com
