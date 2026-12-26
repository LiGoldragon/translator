#!/bin/sh
# Tries the paste of the Listener, with its own program, listener-paste, and
# stand-ins for the desktop: nothing is sent to a window.
# paster.sh DIRECTORY LISTENER_PASTE: a new directory; the listener-paste.bash
# to try.
here=$(cd "$(dirname "$0")" && pwd)
script=$(readlink -f "$2")
matrix='5000' tuning='None [ ]'
. "$here/start.sh" paster "$1"

# The desktop: what is focused is in a file, and what is done is written down.
mkdir "$place/desktop"
cat > "$place/desktop/niri" <<N
#!/bin/sh
cat "$place/focused"
N
cat > "$place/desktop/wl-copy" <<N
#!/bin/sh
cat > "$place/clipboard"
N
cat > "$place/desktop/wtype" <<N
#!/bin/sh
echo "\$@" >> "$place/typed"
N
cat > "$place/listener-paste" <<N
#!$(command -v bash)
set -euo pipefail
PATH=$place/desktop:\$PATH
. $script
N
printf '#!/bin/sh\nexit 0\n' > "$place/deaf"
printf '#!/bin/sh\necho no display >&2\nexit 1\n' > "$place/desktop/blind"
printf '#!/bin/sh\nsleep 30\n' > "$place/slow"
printf '#!/bin/sh\nkill -TERM $$\n' > "$place/broken"
chmod +x "$place"/desktop/* "$place"/listener-paste "$place"/deaf "$place"/slow "$place"/broken
echo '{"id":7,"app_id":"foot"}' > "$place/focused"

compile && start_nexus && start_translator

program() { answers paster-nexus-tune "Tune.PasteProgram.$1" "Tuned.PasteProgram.$1"; }

echo '-- no program is tuned; then no arguments'
answers paster 'Paste.«a word»' 'Pasted.Untuned'
program "$place/listener-paste"
answers paster 'Paste.«a word»' 'Pasted.PasteExit.WrongArguments'

echo '-- delivered'
answers paster-nexus-tune \
  'Tune.Arguments.[ --mode paste --injector wtype --chord ctrl+v --settle 10 ]' \
  'Tuned.Arguments.[ --mode paste --injector wtype --chord ctrl+v --settle 10 ]'
answers paster 'Paste.«two lines, “quoted”
and $HOME `as written`»' 'Pasted.PasteExit.Delivered'
printf 'two lines, “quoted”\nand $HOME `as written`' | cmp - "$place/clipboard" || wrong=$((wrong + 1))
cat "$place/typed"

echo '-- nothing focused, and a focus that is not known'
echo null > "$place/focused"
answers paster 'Paste.«a word»' 'Pasted.PasteExit.NoFocusedWindow'
echo nonsense > "$place/focused"
answers paster 'Paste.«a word»' 'Pasted.PasteExit.FocusUnknown'

echo '-- the focus moves'
printf '#!/bin/sh\ncat "%s"\necho "{\\"id\\":8}" > "%s"\n' "$place/focused" "$place/focused" > "$place/desktop/niri"
echo '{"id":7,"app_id":"foot"}' > "$place/focused"
answers paster 'Paste.«a word»' 'Pasted.PasteExit.FocusMoved'

echo '-- a tool of its fails'
mv "$place/desktop/blind" "$place/desktop/wl-copy"
answers paster 'Paste.«a word»' 'Pasted.PasteExit.FailedTool.{ 1 «no display*» }'

echo '-- one that reads nothing, one that is killed, one that is not there, one too slow'
program "$place/deaf"
answers paster 'Paste.«a word»' 'Pasted.TextNotTakenWhole'
program "$place/broken"
answers paster 'Paste.«a word»' 'Pasted.ProcessSignal.Terminate'
program /nowhere
answers paster 'Paste.«a word»' 'Pasted.Unstarted.NotFound'
program "$place/slow"
answers paster-meta 'Configure.Timeout.200' 'Configured.Timeout.200'
answers paster 'Paste.«a word»' 'Pasted.Stopped.TimedOut'
ended
