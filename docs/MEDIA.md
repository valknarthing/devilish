# Marketing media

Screenshots, videos, the trailer, store pictures and terminal tutorials are made by scripts, so they
can be made again for every version with one command:

```bash
cargo xtask media                 # everything: shoot, stills, cut, tapes, site
cargo xtask media shoot stills    # only some parts
```

Everything goes to `target/media/VERSION/` and is not part of git, except the pictures and loops
copied into `docs/images` for the README. Open `target/media/VERSION/index.html` to see all of it on
one page.

Needs: an NVIDIA RTX card and the DLSS SDK (all media are filmed with DLSS), Python 3.11 with numpy, ffmpeg (NVENC, or `shoot.py --cpu`), ImageMagick 7, and
[VHS](https://github.com/charmbracelet/vhs) for the tapes. Filming at 4K needs a graphics card that
plays the game on Ultra; it does not have to be fast.

## Film mode

`devilish --film DIR` advances time by exactly 1/60 s per picture, however long a picture takes,
and saves every picture as `DIR/00001.png`, `DIR/00002.png`, ... The clock waits until the match
has loaded, and a film always uses the same random seed, so the same command makes the same film.
The game stays silent and writes every sound it would play to `DIR/cues.txt`, with the number of
its picture; `tools/media/mix.py` makes the sound track from that.

| Option | Effect |
|---|---|
| `--film DIR` | the film mode |
| `--film-from N`, `--film-to N` | the first and last picture to save; the game quits after the last |
| `--slow K` | K pictures per step of the rules: slow motion without judder |
| `--clean` | no health bars, timer or texts during the fight |
| `--orbit SECONDS` | with `--empty`: the camera swings through the arena |
| `--watch` | the computer fights itself, without menus |
| `--combo N` | player one performs combo trial N of `assets/trials.ron` |
| `--size WxH` | the size of the pictures. Screens that scale windows enlarge it: `shoot.py` divides by the scale of the screen |

All of these work without `--film` too, except `--film-from`, `--film-to` and `--slow`.

Films use the settings of their data folder: on high and ultra quality with motion blur on (the
default), fast strikes smear. `shoot.py` turns motion blur off, so that stills of hits stay sharp. Edge smoothing in films is DLSS when it is chosen and works,
otherwise always SMAA.

## The steps

1. **`tools/media/shoot.py`** films every shot of `tools/media/shots.toml` at 3840x2160 on Ultra
   with DLSS, with its own data folder (no save is touched). It builds the game with DLSS into
   `target/dlss` and needs `DLSS_SDK` (`docs/DLSS.md`) and an RTX card; a take stops if DLSS does
   not work. `--smaa` films without DLSS. On Hyprland the window opens on a hidden workspace.
   Shots with `displays = "both"` are filmed twice, with displays and clean (`NAME_clean`);
   Damnations once with full and once with reduced gore (`NAME_reduced`). Each take becomes
   `masters/NAME.mp4` (4K, with sound), `NAME.plain.wav` (the sounds without music, for the
   trailer), `NAME.cues.txt` and the screenshots in `stills/`. The frames are deleted afterwards.
   A take that is done is skipped until its options change; `--preview` films everything small and
   fast to check the ranges, `--only 'combo_*'` films some shots, `--again` films done shots
   again, `--gore full` films one gore level, and `--plan FILE` reads another list, for checks.
   The list holds all 16 Damnations and the 8 stage kills.
2. **`tools/media/stills.py`** makes the store pictures in their exact sizes from the screenshots:
   1920x1080 screenshots, the capsules of a Steam page, the cover and banner of itch.io, and
   profile and banner pictures for social media. The background of the pictures with the logo is the
   screenshot named in `[art]` of `shots.toml`.
3. **`tools/media/cut.py`** cuts what `tools/media/cuts.toml` describes: every take at 1080p
   (`web/`), README loops of at most 5 MB (`gifs/`), vertical and square social clips with logo and
   titles in English and German (`social/`), and the trailer at 4K and 1080p (`trailer/`), on
   the title theme with every cut on a strong beat. `--draft` makes the trailer only at 1080p.
4. **`docs/tapes/*.tape`** are VHS recordings: installing the release (`install.tape`, needs
   the Linux package of the release unpacked in `target/package/` first) and a short tour for developers (`dev_tour.tape`, needs a build).
   They write GIF and MP4 files to `target/media/tapes/`.
5. **`tools/media/site.py`** fills the marketing page in `site/` (see below): names, titles, wishes
   and Damnations in English and German from the game files, busts, portraits, arena pictures, the
   screenshots and silent loops listed in `[site]` of `cuts.toml`, the trailer, and the download
   links of the GitHub release (`gh release view`). `--no-video` skips the clips.

## The marketing page

`site/` is the page at [devilish.pivoine.art](https://devilish.pivoine.art): one page in English (`/`)
and German (`/de/`), made with [Astro](https://astro.build) and served by nginx. Its texts are in
`site/src/i18n.ts`; everything taken from the game is in `site/src/data/game.json` and
`site/public/media/`, made by `site.py` and committed (pictures and clips through Git LFS).

```bash
cd site
pnpm install
pnpm dev                          # http://localhost:4321
pnpm build && pnpm e2e            # build, then browser and accessibility tests
```

A push to `main` that touches `site/` runs `.github/workflows/site.yml` on GitHub: it tests the page
and pushes the image `dev.pivoine.art/valknar/devilish:page` to the Gitea registry (secret
`PACKAGE_TOKEN`), which updates the `devilish` stack on the server. The download links point to the
GitHub release `vVERSION`, so publish the release before the page.

## Rules

- Damnations are cut before their end in the trailer and the social clips. Social clips and README
  loops use the reduced gore; the full version only goes where an age note is possible.
- Titles use the words of the game (`assets/words/de.ron`): Kombo, Verdammnis, Arenen, Höllenzorn.
- Nothing is uploaded by these scripts. Choose from the contact sheet, then publish by hand.
- At 4K a take needs about half a gigabyte of frames per second of film while it is made; they go to
  `target/media/frames` and are deleted once the take is encoded.

## Sizes

| Use | Files |
|---|---|
| README, GitHub release | `docs/images/*.png`, loops `gifs/*.gif`, `web/*.mp4`, trailer |
| itch.io | `store/itch/cover.jpg` 630x500, `banner.jpg` 960x240, `store/screens/*.jpg` 1920x1080 |
| Steam page | `store/steam/`: header 920x430, small 462x174, main 1232x706, vertical 748x896, library 600x900, hero 3840x1240, logo 1280x720 (transparent) |
| Social media | `social/*_en.mp4`, `*_de.mp4` (1080x1920 and 1080x1080), `store/social/profile.png` 400x400, `banner.jpg` 1500x500 |
