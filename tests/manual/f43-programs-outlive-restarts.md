# Manual checks: F43 programs that outlive a restart

Steps to verify the acceptance criteria of [F43](../../docs/requirements.md#f43-programs-that-outlive-a-restart), in a test Quas (D2) started with `QUAS_DEBUG=1 scripts/test-quas.sh start`. "Its programs" are found with `pgrep -fl -P <quasd's pid>`, or `scripts/quasd.py <socket> list`. A page reload is made by touching `src/app.html`.

## Setup

In the test Quas's `retry`, have a Claude Code tab and a terminal tab, and in the terminal run `for i in $(seq 1 600); do echo $i; sleep 1; done`.

## F43-1, F43-2 Run by quasd

Expected: `pgrep -fl "quas-app daemon"` shows the test Quas's quasd, the parent of both tabs' programs; the Quas in use has its own.

## F43-3 A page reload

1. `touch src/app.html` in the test Quas's checkout, so the page reloads.

Expected: both programs keep their process ids; the numbers go on without a gap, and the terminal shows those written meanwhile.

## F43-4, F43-5 A restart

1. Save a file under `src-tauri/src/`, so `tauri dev` restarts the test Quas.
2. `kill -9` the test Quas's `quas-app`, then start it with `scripts/test-quas.sh stop` and `start` within 5 minutes.

Expected: each time, the programs keep their process ids, the tabs show them with their earlier output, and the counting goes on. A terminal tab that came back with a kept screen still shows it above.

## F43-6 Quitting

1. With Claude Code in the middle of a turn, press `⌘Q`, then cancel; press `⌘Q` again and quit.

Expected: the question names the Claude Code tab as working on a prompt. After quitting, neither quasd nor the programs run.

## F43-7 From the Dock

1. With the counter running, choose Quit on the test Quas's Dock icon.

Expected: Quas asks first, as `⌘Q` does.

## F43-8 Gone for good

1. `kill -9` the test Quas's `quas-app` and wait 6 minutes.

Expected: the programs have ended, then quasd.

## F43-9 Hooks

1. In Claude Code, run `/clear`, restart the test Quas as in F43-4, then quit it and start it again after quasd ended.

Expected: the tab resumes the conversation that followed `/clear`.

## F43-2 Early output

1. Open a terminal tab, then a Claude Code tab, each in a workspace never opened before.

Expected: each tab shows its prompt or welcome at once; none stays blank.

## F43-12 The log

1. With the test Quas started with `QUAS_DEBUG=1`, open a tab, reload the page, then close the tab.

Expected: the log beside quasd's socket has the tab's opening, its output in bytes, its showing again after the reload, and its program's end; a test Quas started without it writes no log.

## F43-11 After a reboot

1. Quit the test Quas, so the programs end, and start it again.

Expected: Claude Code resumes its conversation and the terminal shows its kept screen.
