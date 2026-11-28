# Manual checks: F1 terminal in the app

Steps to verify the acceptance criteria of [F1](../../docs/requirements.md#f1-terminal-in-the-app). Each check names the criterion it covers. Checks marked *regression* guard bugs that were found and fixed.

## Setup

```sh
npm install
npm run tauri dev
```

The Korean 2-Set input source must be installed for F1-4.

## F1-1 Login shell

1. Launch the app.
2. Run `pwd; ps -o comm= -p $$`.

Expected: the prompt appears in the home directory, `pwd` prints it, and the shell name starts with `-` (for example `-zsh`), which marks a login shell.

## F1-2 Environment

1. Build and open the bundled app from Finder, not from a terminal:
   `npm run tauri build -- --debug --bundles app`, then open `target/debug/bundle/macos/Quas.app` in Finder.
2. Run `echo $TERM $COLORTERM $LANG; command -v claude brew`.
3. Run `echo $TERM_PROGRAM $TERM_PROGRAM_VERSION ${TERM_SESSION_ID-unset}`.
4. Quit it, start the development build from Terminal.app with `npm run tauri dev`, and open a terminal tab.

Expected: `xterm-256color truecolor`, a UTF-8 `LANG`, and the same paths for `claude` and `brew` as in a regular terminal app. Step 3 prints `Quas`, Quas's version and `unset`. In step 4 the new tab shows no `Restored session:` line.

## F1-3 Agent rendering

1. `cd` into a project you trust and run `claude`.
2. Type a prompt, scroll through the output, and open a menu (for example `/`).

Expected: colors, bold and underlined text, the cursor, input and redraws look the same as in a regular terminal app.

## F1-4 Korean input

With the Korean 2-Set input source:

1. At the prompt, type `echo ` in English, switch to Korean and type `dkssud gktpdy` ("안녕 하세요").
2. Type `rkr` ("각"), press Backspace once ("가"), then switch back to English and press Enter.
3. Repeat step 1 typing as fast as you can.
4. Type `echo ` in English, switch to Korean and type `rk Rk gotTdj` ("가 까 했어"), then switch back to English and press Enter.

Expected:

- While typing, the syllable being composed appears at the cursor, not elsewhere.
- The output is exactly `안녕 하세요 가`. No jamo is lost or doubled, and no space disappears.
- Each syllable takes two columns: the cursor sits right after the last one, with no gap and no overlap.
- Step 4 prints exactly `가 까 했어`: the doubled consonants typed with Shift arrive, and the spaces before them stay.

*Regression:* macOS WebKit sends no composition events for Korean. It inserts the first jamo and rewrites it with `insertReplacementText`, sometimes before the key's own keydown (`forwardImeInput` in `src/lib/terminal.ts`). Before the fix, "안녕" arrived as `ㅇㄴ`, and fast typing dropped the first jamo of a syllable.

Note: test this at a shell prompt, not in `cat`. `cat` relies on the terminal driver's line editing, which erases a byte, not a character, per Backspace, so Hangul looks broken there in any terminal.

## F1-5 Resize

1. Run `stty size`, make the window smaller, run `stty size` again.
2. Run `top`, resize the window, then quit with `q`.

Expected: the rows and columns change with the window, and `top` redraws at the new size.

## F1-6 Key ownership

1. Run `cat -v`.
2. Press `Option-b`, then `Ctrl-a`, then `⌘K`, then `Esc`, then Enter. Finish with `Ctrl-d`.

Expected: the line shows `^[b^A^[`. `Option` arrives as Meta (`^[`), `Ctrl` and `Esc` go to the terminal, and `⌘K` does not reach it.

## F1-7 Copy and paste

1. Run `echo copy-me`, double-click `copy-me` in the output, press `⌘C`, and paste it into another app.
2. Copy `붙여넣기 test` in another app, then press `⌘V` at the prompt.

Expected: the other app receives `copy-me`, and the prompt shows `붙여넣기 test`.

## F1-8 Heavy output

1. Run `yes`, wait three seconds, press `Ctrl-c`.
2. Type `echo after` and press Enter.

Expected: the output stops within about a second, and `echo after` runs right away.

*Regression:* output used to queue without limit in the webview. After `Ctrl-c` the screen kept scrolling and typed commands did not run for more than ten seconds. Output now pauses once 256 KiB are unacknowledged (`MAX_UNACKED_BYTES` in `src-tauri/src/pty.rs`).

## F1-9 Exit

1. Run `exit 7`.

Expected: the terminal's tab closes ([F7-3](../../docs/requirements.md#f7-tabs)).

## F1-10 Nothing of npm

1. With Quas run by `npm run tauri dev`, open a terminal tab and run `env | grep -E '^(npm_|INIT_CWD|NODE=|COLOR=|EDITOR=)'`, then `echo $PATH | tr : '\n' | grep node_modules`, then `bindkey -lL main`.

Expected: the first two print nothing, unless the user's shell configuration sets those itself, and the last reads `bindkey -A emacs main`, unless the configuration chooses vi mode.

