# Changelog

## Unreleased

- All media on the marketing page are filmed with DLSS: the screenshots, clips, trailer and the
  arena pictures (which the game's arena selection uses too). Films honour DLSS when it is chosen
  (`shoot.py` always chooses it); `shoot.py --smaa` films without it. The media are filmed without
  motion blur, so that pictures of hits stay sharp

## 0.12.0 (2026-12-24)

- macOS: one app for Apple silicon and Intel Macs, on a disk image. Saves go to
  `~/Library/Application Support/Devilish`
- DLSS on Windows too: the Windows package is now built with MSVC and needs no Visual C++ runtime
- The project moved to GitHub (`github.com/valknarthing/devilish`). GitHub Actions builds all three
  packages from a version tag and publishes the release, one file per system instead of parts;
  the marketing page offers macOS and still deploys to the server
- `tools/package.sh` and its container are gone; `tools/package/assemble.py` puts a package
  together on any system

## 0.11.0 (2026-12-23)

- Film mode for marketing media: `--film DIR` advances time by exactly 1/60 s per picture and saves
  every picture, at any size and quality, the same every time; the sounds are written down and mixed
  afterwards. With `--slow` for slow motion, `--clean` without displays, `--orbit` for a camera
  through an empty arena, `--watch` for a fight of two computer players and `--combo` for the combo
  trials
- `cargo xtask media` films a list of shots and makes screenshots, store pictures in exact sizes,
  README loops, social clips in English and German, the trailer and terminal tapes, see
  `docs/MEDIA.md`
- A marketing page for devilish.pivoine.art in English and German (`site/`), filled from the game
  files and the media by `tools/media/site.py`, deployed by `.gitea/workflows/site.yml`
- Licence: the source is available under the PolyForm Noncommercial License 1.0.0 (`LICENSE.md`,
  `NOTICE.md`): free for any noncommercial use, mods included, but not for sale. The packages contain it
- All 16 Damnations and 8 stage kills are filmed anew: wide-screen bands, a close-up of the winner's
  intent, the strike in slow motion with a push-in, the victim's end, and a low shot of the winner to
  close. The camera eases, turns and breathes; the arena dims around the pair under a key light and a
  rim light in the winner's colour
- Stronger strikes: a burst of light and a shock wave, pools of blood with full gore, soil breaking
  under the grave hands, old bone, glowing crystals and pits, bats with red eyes, and a riser and a
  deep blow while the music falls silent
- Grave hands have jointed bones and close their fingers on the victim, in Damnations and in Hel's
  spell. Bats have a body, ears and leathery wings that beat and let light through; they lean into
  their turns and swoop in to bite
- When the winner stands on the right, the scenes are mirrored as a whole: the same shots, the same
  weapon hand
- Smoother fighters: clips blend with an eased curve and at their own pace, quickly into strikes and
  hits, slowly between standing, walking and blocking. Head and upper body turn toward the opponent,
  hits make the victim flinch away from the blow, and the frozen victim trembles in the hit stop
  (not with the calm picture). The rules and the timing of every hit are unchanged
- Faces that move: brows knit in anger and rise in pain and fear, lips curl, mouths grin or pull
  down, jaws drop when stunned or beaten. The shapes are made by the fighter build from a mouth
  measured on each face; a cut-off head keeps its last expression
- Eyes that feel: anger slants the lids down toward the nose and widens the pupils, pain squeezes
  the eyes and narrows the pupils, fear opens them wide, a grin lifts the lower lids, the beaten
  stare half-closed. Feelings come and go at their own pace; the eyes glance aside while waiting and
  blink at every hit. The Reaper's glowing sockets flare with anger. `--face MOOD` shows a mood in
  close-up, for tuning
- Motion blur on high and ultra quality: fast strikes smear a little, standing poses stay sharp.
  The blur stays as long at fewer pictures a second. A new option under Options › Picture, off with
  the calm picture. Films use it too
- Edge smoothing under Options › Picture: SMAA as before, TAA for calmer hair, chains and feathers,
  and NVIDIA DLSS on RTX cards in the Linux package. Builds with DLSS show "Uses NVIDIA DLSS" on the
  title screen and in the credits, and carry NVIDIA's licence and notices in `docs/NVIDIA-DLSS/`. See
  `docs/DLSS.md`. The Windows package has no DLSS: NVIDIA's Windows library does not link with its
  toolchain
- Hot air, shock waves and smears are drawn after the motion blur and before the bloom, so hit
  frames no longer turn dark when motion blur is on

## 0.10.0 (2026-12-21)

- New logo: the script in black iron with red edges, grown over with blood red thorns. It is forged on the title
  screen, then moves to the beat of the title theme
- New light in all arenas: armour reflects the surroundings, light falls between columns and through
  windows, fires glow in the haze and cast shadows, floors shine, and the background is softly blurred
- High picture quality draws at most 1160 lines on large screens, to stay above 60 pictures a second,
  and enlarges them along their edges: slanted lines and feathers no longer turn into steps
- Menus keep their size after changing the picture quality
- Repainted fighters: metal, engraved edges, cloth, leather, skin and feathers have their own
  colours instead of one tint; paler outline lights, new portraits and colours for mirror matches
- Finer fighters: 4K textures, engravings with real depth, velvet that shines at its edges, light
  through skin and feathers, and real eyes. Eyes, gems, runes and the Queen's blade glow, the brighter
  the more Sin is gathered
- Upstyled effects: star flares, shock rings, light streaks, embers and smoke on every hit; cold
  sparks on blocks; ember trails and white-hot edges on weapons; a burst for Infernal Wrath
- Effects that touch their surroundings: fire, sparks and magic light the fighters and the floor in
  their colour, hot air shimmers over flames, heavy hits send a shock wave and smear the picture for
  a moment, hellfire smokes, smoke dissolves in shreds, and blood is wet and leaves pools. The calm
  setting leaves out shock waves and smears
- High picture quality is 5 to 8 pictures a second faster, with simpler shadows of the fires
- Fighters stand out at fighting distance: light from the side they face gives them shape, haze stays
  behind them, engravings no longer turn into grain, pale faces keep their features, and the
  depth blur leaves their edges sharp
- Wet floors: puddles, damp and worn stone, and a true mirror image of fighters, fires and scenery
  (High and Ultra). In the Aerie rain falls into the puddles
- Fuller arenas: fallen weapons, skulls, rubble, banners, books, tombs, coffins, laid tables, masks,
  lanterns and cages; behind them stranded longships, frozen waterfalls, lava falls and far towers
- Life in the background: ravens circle around the tree of the Aerie, bats haunt the Cathedral, small
  lights wander through Helheim and the Ossuary, and couples dance past behind the ball room windows
- Richer arenas: a moonlit garden behind the ball room, woven banners and a carpet with emblems, carved
  pews and arches in the Cathedral, an iron-bound gate in Helheim, towers with buttresses and lit
  windows, worn brass in the floors, rubies without white sides and round stars that twinkle
- Finer scenery: wrought fire bowls with real coals and an own crown in each arena, tongues of flame
  instead of soft dots, hewn steps before the throne, an engraved halo, lava with a crust, frozen
  waterfalls that cling to the rock, finer rubble, and open lamps in the cathedral
- Cloth that moves: skirts, coats and loincloths of all fighters and the Queen's ponytail swing behind
  the body, fall over raised legs, hang from lifted victims and spread out on the floor
- Rules: the loser of a match can no longer be hit while falling, so a Damnation is always possible;
  presses during the freeze of an impact are kept, so combos are reliable; on a time-out the fuller
  life bar wins; the Devil also takes his second life when time runs out; computer fighters break
  out of combos. Older replays do not play any more
- Rules: attacks and throws of the loser end with the time; blocked dives of Lucifer and the Harpy no
  longer leave the attacker first to act; a second projectile no longer starts and costs nothing;
  "Untouched" needs a round without any loss of health, healed or not; commands that begin with Down
  also work after crouching
- German: all menus, attacks and stories can be read in German or English. The first start follows the
  language of the system, existing saves stay English. The announcer speaks English
- New options: sharpness of the picture, limit of pictures a second, larger small print, and numbers
  above the fighters ("1" in a square, "2" in a circle) for players who cannot rely on colours.
  Picture and reading aids have pages of their own
- The controls page names the buttons of your gamepad (Xbox, PlayStation or Nintendo)
- Damnations: "Carrion" and "Fallen Star" follow both fighters into the sky and the body on its way down,
  "Crown of Thorns" ends on the Queen herself; wings of victims hang, trail and sink to the floor
  instead of standing out like boards
- Living eyes: they blink, look at the opponent, narrow in pain and close when a fighter is beaten
- Fixed: three of the seven splinters of the Queen's ruby shot were missing, and development builds
  stopped with an error when she cast it
- "Cast Out" leaves the tail of a comet instead of a column of dots
- Objects that hold up from close: forged swords, spears, axes and hammers with a look of their own in
  every arena, real skulls, a rose window of leaded glass, a new throne between cloudy rubies, a
  chandelier with curved arms and glass drops, an old tree with bark, and an engraved clock whose
  pendulum is a ground blade. Damnations throw stone, ice and flesh with real surfaces
- Flames and drops of the chandelier, and hands and gears of the clock, no longer move away from
  the parts they belong to
- Movement is smooth on screens with more than 60 pictures a second: limbs, weapons and projectiles
  follow between the steps of the rules, and effects look the same at every speed
- Fine textures no longer flicker or darken in the distance, and flashes are no longer flat discs
- The game pauses when its window loses the focus or a gamepad is lost, stores options when the
  window is closed on them, and returns to the menu if a match cannot be loaded
- Severed heads, stones and bats no longer appear late in the first Damnations after a new installation
- A press left over from the fight no longer skips the result or the offer to continue
- Music at volume 0 is silent, and new pieces start at the chosen volume
- Losers kneel on the floor in "Bow", "Last Hour" and "Harvest" instead of above it
- Quitting no longer crashes the graphics driver when new shaders are requested at the last moment
- Tools for generated music (MusicGen) and sound effects (Stable Audio Open) in `tools/audio/`
- New sound effects for hits, swings, blocks, throws, falls, every magic and the Damnations,
  generated with Stable Audio Open and chosen by ear; each sound varies in pitch and loudness
- A new program icon at every size, also on the seals of the Sin meter: the D of the logo
- Menu entries stand in the middle between their red lines
- A metal soundtrack, generated with MusicGen and chosen by ear: a theme for the menus and each of
  the eight arenas, and for the judgment
- A fanfare when a player wins and a ballad for the Arcade endings
- New stingers for the start of a round, the fight, victory and the Damnations
- An announcer, half beast and half executioner, who calls the rounds, the fight, the winner, the
  judgment and the Damnations; music steps back while it speaks
- First steps: fourteen short lessons that show the real keys or gamepad buttons and wait until it works
- Combo trials: 48 combos, six for every fighter, with "Show me" and a memory for what was mastered
- Demo fights: always two different fighters, everybody gets a turn, and the two computers no longer
  make the same decisions at the same time

## 0.9.0 (2026-12-20)

A trial version: complete, but not yet tested with real gamepads and on real Windows systems.

- Fight simulation: movement, blocking, throws, combos, projectiles, Sin meter, breakers, rounds
  and judgment
- Two fighters as data: Lucifer and Reaper
- Animated models for both, with clip times driven by the simulation, crossfades, a mace and
  wings that fold and spread
- Asset tools: `tools/build_fighter.py` (retargeting, fists, attachments), model viewer example
- 52 shared clips, so every move has its own animation, and the Reaper's ghostly scythe
- The Shattered Firmament, the first finished arena
- Damnations, with Lucifer's "Bow" as the first, and three gore settings
- Health bars, Sin seals, portraits, announcements and remarks
- Blood, sparks, dust, weapon trails, projectiles of light, camera scenes and slow motion
- Sound effects and music
- Loading curtain: a match starts when everything is ready
- Hel, the zoner, and the Lord, who counters and steals life. New rules for them: slowing cold,
  counters, stolen life and stepping behind the opponent
- The Queen, who rules the middle distance with rubies, and the Marquis, who lunges, parries and
  bluffs. Weapons can be aimed for true thrusts
- The Harpy, with folding wings, a second jump and an air throw, and the Devil, with a moving tail,
  hellfire and a trident that really leaves the hand. All eight fighters are playable
- Fixed: when both fighters hit each other at a wall in the same frame, one side was pushed further
- Each fighter's magic has its own colour. Skeletal hands, bats, frost, and trails that show level
  swings too
- Keyboard for two players, gamepads with press-to-join, pause when a gamepad disconnects
- Replays, hit box view, frame stepping
- Computer opponents with five difficulties and a personality for every fighter
- Arcade, Versus, Duel, Survival, Training and Demo, with menus for keyboard and gamepad
- The Devil as endboss with a second life, playable after Arcade runs with all seven others
- Scores, highscore tables, endings, options and saved progress
- Balance of all fighters measured with thousands of computer matches
- Seven more arenas: the Gates of Helheim, the Blood Cathedral, the Crimson Throne, the Rotting
  Masquerade, the Storm Aerie, the Ossuary of Hours and the Ninth Circle. Arcade visits the homes of
  the opponents, Versus and Duel let you choose
- Two Damnations for every fighter and a stage kill in every arena
- Fixed: a rematch counted the last victory a second time
- Fixed: crashes of the graphics driver when the game was closed while it still prepared shaders
- Keys and gamepad buttons can be changed, for both players
- A button that performs specials without their commands
- Gamepads rumble
- Second colours when both players choose the same fighter
- Options for picture quality, full screen, rumble, and a calm picture without flashes and shaking
- Large screens: the scene is drawn with limited resolution, the interface stays sharp
- New typeface for titles, with capitals that are easier to read
- Evenly loud sounds, and music that steps back during finishers
- Round weapon trails
- Credits page
- Packages for Linux and Windows, built with `tools/package.sh`
- Move lists with frame data for every fighter in `docs/fighters/`, made from the game's own files
- `crash.txt` beside the save explains a crash
