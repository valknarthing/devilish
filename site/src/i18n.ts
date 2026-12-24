// Every text of the page, in English and German. Names of fighters, arenas and Damnations, the
// tagline and the fighters' wishes come from the game itself (src/data/game.json, made by
// tools/media/site.py), so they always match it.

export type Lang = 'en' | 'de';

export const words = {
  en: {
    title: 'Devilish, a dark fighting game for Linux, Windows and macOS',
    description:
      'Seven cursed fighters fight their way down through the circles of hell, and the Devil waits at the bottom. A one-on-one fighting game with combos, Infernal Wrath and sixteen Damnations.',
    skip: 'Skip to the content',
    nav: { fight: 'The fight', fighters: 'Fighters', arenas: 'Arenas', download: 'Download' },
    other: 'Deutsch',
    pitch:
      'A dark one-on-one fighting game. Seven cursed fighters climb down through the circles of hell. At the bottom the Devil is waiting, and has been expecting you.',
    download: 'Download the free trial',
    trailer: 'Watch the trailer',
    close: 'Close',
    edition: (version: string) => `Version ${version}, free trial, for Linux, Windows and macOS`,
    fight: {
      heading: 'The fight',
      combos: {
        heading: 'Combos you can learn',
        text: 'Every fighter has six combo trials, from easy to hard. The game shows each one before you try it, and fourteen lessons teach everything else, at your own pace.',
      },
      wrath: {
        heading: 'Infernal Wrath',
        text: 'Every hit you land or take gathers Sin. With three seals full, a fighter can let loose their Infernal Wrath, once, and preferably at the right moment.',
      },
      damnation: {
        heading: 'Sixteen Damnations',
        text: 'Whoever wins the match passes judgment. Every fighter has two Damnations, and every arena has a death of its own. Blood can be reduced or switched off in the options.',
      },
    },
    roster: {
      heading: 'Choose your sin',
      text: 'Eight fighters, each with a wish, a home and a way of ending things. Finish Arcade with all seven to play as the Devil.',
      pick: 'Fighter',
      damnations: 'Damnations',
      home: 'Home',
      combo: (name: string) => `The hardest combo of ${name}`,
    },
    arenas: {
      heading: 'Eight arenas',
      text: 'Every fighter has a home, and every home has its own music, its own light and its own way to die.',
    },
    shots: {
      heading: 'From the game',
      text: 'Taken in the game on Ultra at 4K. Nothing painted over.',
      open: 'Open in full size',
    },
    modes: {
      heading: 'Ways to play',
      list: [
        ['Arcade', 'Seven circles, the last one is the Devil. Five difficulties, highscores and an ending for everyone.'],
        ['Versus', 'Two players on one computer.'],
        ['Duel', 'One match against the computer.'],
        ['Survival', 'One life against an endless row of enemies.'],
        ['Training', 'Fourteen lessons, 48 combos and a dummy with many habits.'],
      ],
    },
    get: {
      heading: 'Download',
      text: (version: string) =>
        `Version ${version} is a trial version: free, complete and still changing.`,
      steps: [
        'Download the file for your system.',
        'Unpack it and start devilish, or devilish.exe on Windows.',
        'On a Mac, open the disk image and drag Devilish into Applications. The first time, macOS refuses the app: allow it under System Settings, Privacy & Security, "Open Anyway".',
      ],
      linux: 'Linux',
      windows: 'Windows',
      macos: 'macOS',
      file: 'Download',
      part: (n: number, of: number) => `Part ${n} of ${of}`,
      all: 'All files and checksums on the release page',
      soon: 'Coming with this version',
      needs: 'What it needs',
      requirements: [
        'Linux, Windows 10 and newer (64 bit), or macOS 11 and newer',
        'A graphics card with Vulkan, or any Mac with Metal',
        'Keyboard or gamepad',
        'About 1.5 GB of free space',
      ],
      untested: 'The Windows and Mac versions and real gamepads have been tested less than Linux and the keyboard so far.',
    },
    footer: {
      made: 'Made with Rust and Bevy.',
      source: 'Source code',
      credits: 'Credits and licences',
      changes: 'Changes',
      licence: 'Licence: free for noncommercial use',
    },
  },
  de: {
    title: 'Devilish, ein düsteres Kampfspiel für Linux, Windows und macOS',
    description:
      'Sieben verfluchte Kämpfer kämpfen sich durch die Kreise der Hölle hinab, und unten wartet der Teufel. Ein Eins-gegen-eins-Kampfspiel mit Kombos, Höllenzorn und sechzehn Verdammnissen.',
    skip: 'Zum Inhalt springen',
    nav: { fight: 'Der Kampf', fighters: 'Kämpfer', arenas: 'Arenen', download: 'Download' },
    other: 'English',
    pitch:
      'Ein düsteres Kampfspiel, eins gegen eins. Sieben verfluchte Kämpfer steigen durch die Kreise der Hölle hinab. Ganz unten wartet der Teufel, und er hat dich schon erwartet.',
    download: 'Kostenlose Testversion laden',
    trailer: 'Trailer ansehen',
    close: 'Schließen',
    edition: (version: string) => `Version ${version}, kostenlose Testversion, für Linux, Windows und macOS`,
    fight: {
      heading: 'Der Kampf',
      combos: {
        heading: 'Kombos zum Lernen',
        text: 'Jeder Kämpfer hat sechs Kombo-Prüfungen, von leicht bis schwer. Das Spiel zeigt jede vor, bevor du sie versuchst, und vierzehn Lektionen lehren den Rest, in deinem Tempo.',
      },
      wrath: {
        heading: 'Höllenzorn',
        text: 'Jeder Treffer, den du landest oder einsteckst, sammelt Sünde. Mit drei vollen Siegeln entfesselt ein Kämpfer seinen Höllenzorn, einmal, und am besten im richtigen Moment.',
      },
      damnation: {
        heading: 'Sechzehn Verdammnisse',
        text: 'Wer das Match gewinnt, spricht das Urteil. Jeder Kämpfer hat zwei Verdammnisse, und jede Arena einen eigenen Tod. Blut lässt sich in den Optionen verringern oder abschalten.',
      },
    },
    roster: {
      heading: 'Wähle deine Sünde',
      text: 'Acht Kämpfer, jeder mit einem Wunsch, einer Heimat und einer eigenen Art, Dinge zu beenden. Schließe den Arcade-Modus mit allen sieben ab, um den Teufel zu spielen.',
      pick: 'Kämpfer',
      damnations: 'Verdammnisse',
      home: 'Heimat',
      combo: (name: string) => `Die schwerste Kombo: ${name}`,
    },
    arenas: {
      heading: 'Acht Arenen',
      text: 'Jeder Kämpfer hat eine Heimat, und jede Heimat ihre eigene Musik, ihr eigenes Licht und ihre eigene Art zu sterben.',
    },
    shots: {
      heading: 'Aus dem Spiel',
      text: 'Im Spiel aufgenommen, auf Ultra in 4K. Nichts übermalt.',
      open: 'In voller Größe öffnen',
    },
    modes: {
      heading: 'Spielarten',
      list: [
        ['Arcade', 'Sieben Kreise, der letzte ist der Teufel. Fünf Schwierigkeitsgrade, Bestenlisten und ein Ende für jeden.'],
        ['Versus', 'Zwei Spieler an einem Computer.'],
        ['Duell', 'Ein Match gegen den Computer.'],
        ['Überleben', 'Ein Leben gegen eine endlose Reihe von Gegnern.'],
        ['Training', 'Vierzehn Lektionen, 48 Kombos und ein Gegner mit vielen Gewohnheiten.'],
      ],
    },
    get: {
      heading: 'Download',
      text: (version: string) =>
        `Version ${version} ist eine Testversion: kostenlos, vollständig und noch in Arbeit.`,
      steps: [
        'Lade die Datei für dein System.',
        'Entpacke sie und starte devilish, unter Windows devilish.exe.',
        'Auf dem Mac: Öffne das Disk-Image und zieh Devilish in Programme. Beim ersten Mal lehnt macOS die App ab: Erlaube sie unter Systemeinstellungen, Datenschutz & Sicherheit, „Trotzdem öffnen“.',
      ],
      linux: 'Linux',
      windows: 'Windows',
      macos: 'macOS',
      file: 'Herunterladen',
      part: (n: number, of: number) => `Teil ${n} von ${of}`,
      all: 'Alle Dateien und Prüfsummen auf der Release-Seite',
      soon: 'Kommt mit dieser Version',
      needs: 'Was es braucht',
      requirements: [
        'Linux, Windows 10 und neuer (64 Bit) oder macOS 11 und neuer',
        'Eine Grafikkarte mit Vulkan oder ein Mac mit Metal',
        'Tastatur oder Gamepad',
        'Etwa 1,5 GB freier Speicher',
      ],
      untested: 'Die Windows- und Mac-Versionen und echte Gamepads sind bisher weniger getestet als Linux und die Tastatur.',
    },
    footer: {
      made: 'Gemacht mit Rust und Bevy.',
      source: 'Quelltext',
      credits: 'Mitwirkende und Lizenzen',
      changes: 'Änderungen',
      licence: 'Lizenz: frei für nichtkommerzielle Nutzung',
    },
  },
} as const;
