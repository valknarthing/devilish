# Gameplay

Best of three rounds, 99 seconds each. All times are frames: 60 frames are one second.

## Modes

- **Arcade:** the six other fighters in random order, then the Devil. The Devil's own run has eight
  circles. Losing offers nine seconds to go on against the same opponent, but the score starts again at zero.
  Each fight takes place in the opponent's home.
- **Versus, Duel:** single matches with a win counter, in an arena of your choice. The round length
  is an option.
- **Survival:** one round per enemy. Each victory gives back 20% of full health, and enemies get better.
- **First steps:** fourteen lessons from walking to judgment. The partner attacks, blocks or stands
  still as needed. The game goes on where you left off.
- **Combos:** six for every fighter. The pause menu shows how it is done. Your timing is free, only the
  hits have to follow each other. After a broken combo both return to the start.
- **Free training:** F5 records the dummy, F6 plays it, F7 goes back to the middle, F1 shows hit boxes.
  The pause menu offers the same and more, for example practising Damnations.

### Difficulty

| Level | Bonus |
|---|---|
| Mercy | x 1.0 |
| Penance | x 1.5 |
| Torment | x 2.0 |
| Perdition | x 2.5 |
| Oblivion | x 3.0 |

Opponents get a little better with every circle. They react later than you may fear: even on Oblivion
they see what you do with a delay, and never which buttons you press.

### The endboss

When the Devil would lose the match, they stand up once more with 70% health, hit 15% harder, move
35% faster and gain Sin by themselves. The clock starts again. A freed, playable Devil has none of this.

### Score

| For | Points |
|---|---|
| Damage | 10 per point |
| Combos from three hits on | 60 x number of hits, for every further hit |
| First blood, per round | 500 |
| Round won without losing any health | 5,000 |
| Time left in won rounds | 50 per second |
| Damnation | 5,000 |
| Victory | 2,000 |

The sum is multiplied by the bonus of the difficulty. In Survival the bonus grows by 10% per enemy.
There is a table of ten for every difficulty and one for Survival.

## Basics

- **Block** is a button. Standing block stops high, mid and overhead attacks, crouching block stops
  high, mid and low ones. Nothing stops a throw except a throw.
- **High attacks** miss crouching fighters.
- **Dash** by tapping forward or back twice.
- **Commands** that begin with Down also work after crouching: let go of Down before the button.
- **Projectiles:** one per fighter. While it flies, the command gives a normal attack and costs nothing.
- **Dives** out of the air need a moment after landing. A blocked one gives the defender the first move.
- **Throws** work against blocking fighters. Press Throw within 10 frames to break free.
- **Getting up:** hold down to stay on the floor a little longer. You cannot be hit there.

## Combos

- Some normals cancel into follow-ups. After touching the opponent, normals cancel into specials
  or straight into Infernal Wrath. Specials do not cancel into Infernal Wrath.
- Whatever is pressed while an impact freezes the picture comes out right after it.
- From the third hit on, each hit does 10% less damage, down to 30%. Stun shrinks too.
- Launched opponents fall faster with every further hit and cannot be hit more than 8 times.

## One button for specials

The button *Special* performs a move without its command:

| Held direction | Move |
|---|---|
| none | First special of the move list that fits, in the air an air move |
| Forward | Second one |
| Back | Third one |
| Down | Infernal Wrath, with three full segments |

The game enters the command, so the move starts a few frames later than one typed by a quick hand.
Pressing Block afterwards still makes it enhanced.

## Sin meter

Three segments, filled by dealing, taking and blocking damage. It carries over between rounds.

| Cost | Effect | Input |
|---|---|---|
| 1 | Enhanced special | Block right after the special's command |
| 2 | Breaker: escape a combo | Forward + Block while being hit |
| 3 | Infernal Wrath | Down, Back, Forward + Heavy punch |

## Judgment

The loser of the match gets up once more and sways for 8 seconds. Until half a second
after getting up the loser cannot be hit, then any hit ends it. A **Damnation**
ends it properly: stand at the right distance and enter its command.

| Fighter | Damnation | Command | Distance |
|---|---|---|---|
| Lucifer | Bow | Down, Down + Heavy punch | 0.5 to 1.7 m |
| Lucifer | Fallen Star | Back, Forward + Heavy kick | 0.5 to 1.8 m |
| Hel | Frostbite | Down, Down + Light punch | 0.4 to 1.7 m |
| Hel | Grave Embrace | Forward, Down + Heavy kick | 0.9 to 2.6 m |
| Lord | Last Communion | Forward, Down + Light punch | 0.3 to 1.4 m |
| Lord | Blood Moon | Down, Back + Heavy kick | 0.5 to 2.4 m |
| Queen | Crown of Thorns | Down, Down + Heavy kick | 0.6 to 2.6 m |
| Queen | Off with the Head | Back, Forward + Heavy punch | 1.2 to 3.4 m |
| Marquis | Thousand Cuts | Back, Forward + Light punch | 0.5 to 1.9 m |
| Marquis | Final Curtain | Down, Down + Heavy punch | 0.7 to 2.4 m |
| Harpy | Carrion | Down, Down + Heavy kick | 0.5 to 1.8 m |
| Harpy | Tempest | Back, Forward + Light punch | 0.7 to 2.6 m |
| Reaper | The Last Hour | Down, Down + Light punch | 0.5 to 2.2 m |
| Reaper | Harvest | Back, Forward + Heavy punch | 0.5 to 1.9 m |
| Devil | Hellmouth | Down, Down + Heavy kick | 0.7 to 2.6 m |
| Devil | Skewer | Back, Forward + Heavy punch | 0.6 to 2.2 m |

Every arena has a **stage kill** that anyone can use: Down, Down + Light kick, up to 1.5 m away.

| Arena | Home of | Stage kill |
|---|---|---|
| Shattered Firmament | Lucifer | Cast Out |
| Gates of Helheim | Hel | The Gate Remembers |
| Blood Cathedral | Lord | Upon the Altar |
| Crimson Throne | Queen | Crown Jewels |
| Rotting Masquerade | Marquis | Last Dance |
| Storm Aerie | Harpy | Struck Down |
| Ossuary of Hours | Reaper | Right on Time |
| Ninth Circle | Devil | Into the Maw |

`--gore` sets what is shown: `full`, `reduced` (little blood, nothing is severed) or `off` (no blood,
the loser burns away).

## Specials

All moves with damage and frame data are in [fighters/](fighters/).

Directions are relative to the opponent.

| Fighter | Move | Command |
|---|---|---|
| Lucifer | Morningstar (projectile) | Down, Forward + Light punch |
| Lucifer | Falling Star (in the air) | Down, Forward + Heavy kick |
| Lucifer | Wing Guard (absorbs a hit) | Down, Back + Heavy punch |
| Reaper | Hourglass (projectile) | Down, Forward + Light punch |
| Reaper | Soul Hook (pulls) | Back, Forward + Heavy punch |
| Reaper | Reap (command throw) | Down, Back + Light punch |
| Hel | Frost Rot (projectile, slows) | Down, Forward + Light punch |
| Hel | Grave Hands (erupts 2.3 m away, block low) | Down, Back + Light kick |
| Hel | Sickle Pull (pulls) | Back, Forward + Heavy punch |
| Lord | Crimson Riposte (counter, heals) | Down, Back + Heavy punch |
| Lord | Bat Step (appears behind the opponent) | Down, Forward + Light kick |
| Lord | Drain (command throw, heals) | Down, Back + Light punch |
| Queen | Ruby Spikes (along the floor, low) | Down, Forward + Light kick |
| Queen | Shard Fan (climbing projectile, against jumps) | Down, Forward + Light punch |
| Queen | Royal Decree (high, long stun) | Back, Forward + Heavy punch |
| Marquis | Flèche (lunge across half the stage) | Down, Forward + Light punch |
| Marquis | Riposte (counter) | Down, Back + Heavy punch |
| Marquis | Masque (feint, steps back untouchable) | Down, Back + Light kick |
| Marquis | Masque: The Truth (overhead) | Light punch during Masque |
| Marquis | Masque: The Lie (low) | Light kick during Masque |
| Harpy | Talon Dive (in the air, overhead) | Down, Forward + Heavy kick |
| Harpy | Gale (whirlwind, pushes far) | Down, Forward + Light punch |
| Harpy | Sky Snatch (in the air, air throw) | Down, Forward + Light punch |
| Devil | Hellfire Line (along the floor, low) | Down, Forward + Light kick |
| Devil | Trident Throw (high and fast) | Down, Forward + Light punch |
| Devil | Infernal Charge (absorbs one hit) | Down, Back + Heavy punch |

### Special rules

- **Cold:** a slowed fighter walks, dashes and drifts in the air at half speed. Attacks keep their
  speed. Blocking prevents it.
- **Counter:** during its window a counter swallows any strike and answers with a hit of its own. It
  does nothing against throws and projectiles, and it is easy to punish when nobody attacks.
- **Stolen life:** some hits give back a share of their damage, never above full health.
- **Royal Decree:** does little damage but stuns long enough for a full combo. Crouching avoids the
  plain version. The enhanced one hits crouching fighters too and can be blocked.
- **Second jump:** the Harpy can press Up again in the air, once per jump.
- **Air throw:** Sky Snatch only grabs opponents who jump. It is broken like any other throw, and it
  cannot follow a hit.
- **Trades:** when both fighters hit in the same frame, both hits count, and neither side of the
  screen has an advantage.
- **Stepping through space:** Bat Step lands in front of the opponent if a wall leaves no room
  behind. The plain version does no damage, the enhanced one ends in a slash.
