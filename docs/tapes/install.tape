# Installing Devilish from the release, on Linux. Run from the root of the project, after
# `tools/package.sh linux`:   vhs docs/tapes/install.tape
# Everything happens in a new temporary folder in target/ (not /tmp, which may be small), removed at the end. The game window itself
# is not part of a terminal recording; the trailer shows the game.

Output target/media/tapes/install.gif
Output target/media/tapes/install.mp4
Source docs/tapes/theme.tape

Hide
Type "R=$PWD; T=$(mktemp -d -p $R/target); cd $T && V=$(grep -m1 ^version $R/Cargo.toml | tr -dc 0-9.) && cp $R/target/package/devilish-$V-linux-x86_64-part*.tar.gz . && export PS1='\[\e[38;2;200;20;30m\]❯ \[\e[0m\]' && clear"
Enter
Sleep 1
Show

Type "# The release comes in parts. Unpack all of them into one folder:"
Enter
Sleep 600ms
Type "ls"
Enter
Sleep 1.5
Type "for part in devilish-*-linux-x86_64-part*.tar.gz; do tar xzf $part; done"
Enter
Sleep 4
Type "cd devilish-*-linux-x86_64 && ls"
Enter
Sleep 2
Type "./devilish --version"
Enter
Sleep 1.5
Type "./devilish --help | head -12"
Enter
Sleep 5
Type "# Start the title screen. It needs a graphics card with Vulkan:"
Enter
Sleep 600ms
Type "./devilish"
Sleep 2.5

Hide
Ctrl+U
Type `cd "$R" && rm -rf "${T:?}" && clear`
Enter
Sleep 500ms
