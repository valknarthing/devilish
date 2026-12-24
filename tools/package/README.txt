DEVILISH
A dark 1v1 fighting game

START
  Windows: devilish.exe. Windows may warn about an unknown publisher:
           choose "More info", then "Run anyway".
  Linux:   ./devilish
  Keep the program and the folder "assets" together.
  macOS:   drag Devilish into Applications and open it. The app is not notarized by
           Apple, so the first time macOS refuses it: open System Settings, Privacy &
           Security, and choose "Open Anyway" next to Devilish (on macOS 14 and older:
           right-click the app, Open). Afterwards it opens normally.

NEEDS
  A graphics card with Vulkan and current drivers; on a Mac, macOS 11 or newer.
  Linux: the usual desktop libraries (ALSA, Wayland, udev), glibc 2.35 or newer.
  If it is slow: Options, Picture quality.

CONTROLS               Player 1      Player 2        Gamepad (Xbox / PlayStation)
  Move                 W A S D       Arrow keys      D-pad or left stick
  Light, heavy punch   U, I          Numpad 4, 5     X, Y / Square, Triangle
  Light, heavy kick    J, K          Numpad 1, 2     A, B / Cross, Circle
  Block                L             Numpad 3        RB, RT / R1, R2
  Throw                O             Numpad 6        LB / L1
  Special              P             Numpad 0        LT / L2
  Pause                Esc                           Start
  Full screen          F11
  A gamepad joins when you press any of its buttons.
  Everything can be changed under Options, Controls.

MORE
  docs/GAMEPLAY.md     rules, modes, Damnations
  docs/fighters/       moves of every fighter
  docs/CREDITS.md      sources, docs/LICENCES.txt libraries
  LICENSE.md           free for any noncommercial use, not for sale (see NOTICE.md)

SAVES
  Windows: %APPDATA%\Devilish        Linux: ~/.local/share/devilish
  macOS:   ~/Library/Application Support/Devilish
  If the game crashes, crash.txt in this folder says why.
