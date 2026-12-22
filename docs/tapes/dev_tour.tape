# A short tour for people who want to change or extend Devilish. Run from the root of the project,
# after a build (`cargo build --workspace`), so nothing compiles during the recording:
#   vhs docs/tapes/dev_tour.tape
# Only commands without a game window are run; the media commands are shown, not started.

Output target/media/tapes/dev_tour.gif
Output target/media/tapes/dev_tour.mp4
Source docs/tapes/theme.tape

Hide
Type "export PS1='\[\e[38;2;200;20;30m\]devilish ❯ \[\e[0m\]' CARGO_TERM_QUIET=true && clear"
Enter
Sleep 1
Show

Type "# The rules live in devilish_sim: no engine, no floats, no clock."
Enter
Sleep 600ms
Type "ls crates assets/fighters"
Enter
Wait@20s /❯\s*$/
Sleep 2
Type "cargo test -p devilish_sim 2>&1 | grep -o 'ok. [0-9]* passed' | head -3"
Enter
Wait@60s /❯\s*$/
Sleep 2
Type "# Fighters, models, sounds and pictures must fit together:"
Enter
Sleep 600ms
Type "cargo xtask check-assets"
Enter
Wait@60s /❯\s*$/
Sleep 3
Type "# Combo trials, found by the computer with cargo xtask trials:"
Enter
Sleep 600ms
Type `grep -A4 '"queen"' assets/trials.ron`
Enter
Wait@20s /❯\s*$/
Sleep 3
Type "# Matches, replays, menu scripts and films from the command line:"
Enter
Sleep 600ms
Type "target/debug/devilish --help | grep -E 'record|replay|script|combo|film'"
Enter
Wait@20s /❯\s*$/
Sleep 4
Type "# How to add a fighter, step by step:"
Enter
Sleep 600ms
Type "grep '^#' docs/ADDING_A_FIGHTER.md"
Enter
Wait@20s /❯\s*$/
Sleep 4
