import { isShiftEnter, lineScrollStep, linesPerRepeat, pageScrollStep, turnsAfterFlip, wheelTurns, wheelWay, xtermTypes } from "$lib/keys";
import { Channel, invoke } from "@tauri-apps/api/core";
import { store } from "$lib/store";
import { Terminal } from "@xterm/xterm";
import { FitAddon } from "@xterm/addon-fit";
import { SerializeAddon } from "@xterm/addon-serialize";
import { shownAgain } from "$lib/screen";
import { reportedCommand, SHELL_OSC } from "$lib/shell";
import { Unicode11Addon } from "@xterm/addon-unicode11";
import { WebglAddon } from "@xterm/addon-webgl";
import "@xterm/xterm/css/xterm.css";

type ExitMessage = { exitCode: number | null };
/** Comes before the output of a program shown again, still running (F43). */
type RunningMessage = { running: true };

// Rendered output is acknowledged in batches, well below the backend's limit
// of unacknowledged bytes (MAX_UNACKED_BYTES in src-tauri/src/pty.rs).
const ACK_BATCH_BYTES = 32 * 1024;

/**
 * Keys to send when the IME turns `before` into `after`: a backspace for each
 * character that changed, then the new characters.
 */
export function replacementKeys(before: string, after: string): string {
  const old = Array.from(before);
  const now = Array.from(after);
  let same = 0;
  while (same < old.length && same < now.length && old[same] === now[same]) same++;
  return "\x7f".repeat(old.length - same) + now.slice(same).join("");
}

/**
 * On macOS WebKit the Korean IME sends no composition events. It inserts the
 * first jamo as plain text, often before the key's own keydown event, then
 * rewrites it as the syllable grows ("ㅇ" -> "아" -> "안") with
 * `insertReplacementText`. xterm.js ignores the rewrites and drops inserts
 * that arrive while another key is still down. Forward both ourselves, so the
 * program receives the same text the user sees.
 *
 * Listeners sit on `container` in the capture phase so they run before
 * xterm.js's own listeners on the textarea and can keep it from also
 * handling the events forwarded here.
 */
function forwardImeInput(term: Terminal, container: HTMLElement) {
  const textarea = term.textarea;
  if (!textarea) return;
  // True between a regular keydown and its text input; xterm.js sends that
  // text itself.
  let keyHandledByXterm = false;
  let before = "";
  const fromTextarea = (event: Event) => event.target === textarea;
  container.addEventListener("keydown", (event) => {
    if (fromTextarea(event)) keyHandledByXterm = xtermTypes(event);
  }, true);
  container.addEventListener("keyup", (event) => {
    if (fromTextarea(event)) keyHandledByXterm = false;
  }, true);
  container.addEventListener("beforeinput", (event) => {
    if (fromTextarea(event)) before = textarea.value;
  }, true);
  container.addEventListener("input", (event) => {
    if (!fromTextarea(event)) return;
    const input = event as InputEvent;
    if (input.inputType === "insertReplacementText") {
      input.stopImmediatePropagation();
      const keys = replacementKeys(before, textarea.value);
      if (keys) term.input(keys, true);
    } else if (input.inputType === "insertText" && input.data && !input.isComposing && !keyHandledByXterm) {
      input.stopImmediatePropagation();
      term.input(input.data, true);
    }
    keyHandledByXterm = false;
  }, true);
}

export type TerminalHandle = {
  focus(): void;
  /** What the terminal shows, screen and scrollback, to show again (F23). */
  serialize(): string;
  /** The command line running, as the shell reported it, if it did (F24-4). */
  command(): string | null;
  /** The selected text, empty with no selection (F29-3). */
  selection(): string;
  selectAll(): void;
  /** Pastes `text` as ⌘V does, bracketed when the program asks for it. */
  paste(text: string): void;
  /** Sends `data` to the program as typed keys, such as `\r` for Return. */
  write(data: string): void;
  /** Sets the font size in points and fits the terminal to it (F31). */
  setFontSize(size: number): void;
  /** Ends the shell and removes the terminal. */
  dispose(): void;
  /**
   * Lets go of the terminal as the page goes, its program running on for
   * the next page to show again where quasd runs it (F43-3).
   */
  release(): void;
};

export type TerminalEvents = {
  /** The backend's id for the terminal, once its program runs. */
  /** With the agent's session as reported while no page showed it (F43-9). */
  onStart?: (id: number, session?: string) => void;
  /** The program exited; the owner closes the terminal. */
  onExit?: (exitCode: number | null) => void;
  /** The program wrote output, changing what the terminal shows. */
  onOutput?: () => void;
  /** A command ended and the shell is back at its prompt, as Quas's zsh integration reports (F38-2). */
  onCommandEnd?: () => void;
  /** The user typed or pasted `data` into the terminal: keys, not mouse or focus reports. */
  onInput?: (data: string) => void;
};

/** What a terminal tab showed before a restart, and was running (F23, F24). */
export type KeptTerminal = {
  /** Milliseconds since the Unix epoch. */
  savedAt: number;
  screen: string;
  cwd?: string | null;
  command?: string | null;
};

/** What ⇧↵ sends in an agent tab: ESC then ↵, as ⌥↵ does with Option as Meta (F34). */
const NEW_LINE = "\x1b\r";

/** Lines of scrollback a terminal holds and keeps (F23-1). */
const SCROLLBACK = 1000;

/** Where a terminal starts and what it runs. */
/** How many frames a terminal waits for its pane to be laid out before it starts. */
const SIZE_FRAMES = 10;
const SIZE_KEY = "quas.terminalSize:";

/** The size a tab's terminal last showed at, for when it starts hidden (F23-5). */
function lastSize(key: string): { cols: number; rows: number } | null {
  try {
    const value = JSON.parse(store.getItem(SIZE_KEY + key) ?? "null");
    return Number.isInteger(value?.cols) && Number.isInteger(value?.rows) && value.cols > 0 && value.rows > 0 ? value : null;
  } catch {
    return null;
  }
}

function keepSize(key: string, cols: number, rows: number) {
  try {
    store.setItem(SIZE_KEY + key, JSON.stringify({ cols, rows }));
  } catch {
    // Only not kept.
  }
}

function forgetSize(key: string) {
  store.removeItem(SIZE_KEY + key);
}

export type TerminalStart = {
  /** Directory; the home directory when undefined. */
  cwd?: string;
  /** Id of the agent to run; the user's login shell when undefined. */
  agent?: string;
  /** The agent's session to resume, if any (F20). */
  session?: string;
  /** The name a new agent session takes (F56-3). */
  name?: string;
  /** The tab's id, which quasd runs the program under: shown again while it runs (F20-9, F43-2). */
  key: string;
  /** What to show above the program and the command to offer it (F23, F24). */
  kept?: KeptTerminal;
  /** Font size in points; 13 when undefined (F31). */
  fontSize?: number;
};

/** How long a terminal's size stays shown after it last changed (F37). */
const SIZE_SHOWN_MS = 800;

/** The terminal's background. */
const BACKGROUND = "#111111";

/** How long a new shell's output must pause before a command is typed into it. */
const SETTLED_MS = 300;

/** Shows a terminal inside `container` running what `start` asks for. */
export function mountTerminal(container: HTMLElement, start: TerminalStart, events: TerminalEvents = {}): TerminalHandle {
  const term = new Terminal({
    allowProposedApi: true,
    cursorBlink: true,
    scrollback: SCROLLBACK,
    fontFamily: "Menlo, monospace",
    fontSize: start.fontSize ?? 13,
    // Option acts as Meta for terminal programs; the app uses Cmd only
    // (docs/decisions/0002-keyboard-ownership.md).
    macOptionIsMeta: true,
    theme: { background: BACKGROUND, foreground: "#e6e6e6" },
  });

  const fit = new FitAddon();
  term.loadAddon(fit);
  const serializer = new SerializeAddon();
  term.loadAddon(serializer);
  term.loadAddon(new Unicode11Addon());
  term.unicode.activeVersion = "11";
  term.open(container);
  try {
    const webgl = new WebglAddon();
    webgl.onContextLoss(() => webgl.dispose());
    term.loadAddon(webgl);
  } catch {
    // Fall back to the default DOM renderer.
  }
  fit.fit();
  /** What is drawn above the program, which quasd keeps ahead of its output (F43-5). */
  let shown: string | undefined;
  if (start.kept) {
    // Without the prompt the new shell draws again, or a full-screen
    // program's screen (F23-2).
    const screen = shownAgain(start.kept.screen, Boolean(start.kept.command));
    // The new shell starts on a line of its own.
    if (screen) shown = `${screen}\r\n`;
  }
  term.focus();
  forwardImeInput(term, container);

  // The command line running, as Quas's zsh integration reports it.
  let typed: string | null = null;
  term.parser.registerOscHandler(SHELL_OSC, (payload) => {
    typed = reportedCommand(payload);
    if (typed === null) events.onCommandEnd?.();
    return true;
  });

  /** When the ⇧↑ or ⇧↓ being held was first pressed (F44-5). */
  let scrollHeldSince = 0;
  /**
   * The way the last wheel report sent to the program turned, -1 up, 1 down or
   * 0 none, and when, whether from the mouse or ⇧↑ ⇧↓ (F44-7).
   */
  let wheel = { way: 0, at: 0 };
  // Cmd combinations belong to the app and never reach the terminal. Returning
  // false also leaves Cmd+C and Cmd+V to the browser, which copies the
  // selection and pastes into the terminal.
  term.attachCustomKeyEventHandler((event) => {
    if (event.metaKey) return false;
    // ⇧↑ ⇧↓ scroll a line through the scrollback; a program filling the
    // terminal with a screen of its own, which has none, gets them (F44).
    const lines = lineScrollStep(event);
    const pages = pageScrollStep(event);
    // An agent taking the mouse scrolls itself, its conversation drawn in
    // place (F44-7): it pages with PageUp PageDown of its own, and scrolls a
    // line only with the wheel, which ⇧↑ ⇧↓ turn.
    const scrollsItself = start.agent && term.modes.mouseTrackingMode !== "none";
    if (pages && scrollsItself) {
      // Sent as is, ⇧ or not: xterm would scroll its own empty scrollback for ⇧.
      if (event.type === "keydown") {
        event.preventDefault();
        term.input(pages < 0 ? "\x1b[5~" : "\x1b[6~", false);
      }
      return false;
    }
    if (lines && scrollsItself) {
      if (event.type === "keydown") {
        event.preventDefault();
        if (!event.repeat) scrollHeldSince = event.timeStamp;
        const asked = lines * linesPerRepeat(event.timeStamp - scrollHeldSince);
        // Claude Code drops a turn going the other way soon after: one more makes up for it.
        const turns = turnsAfterFlip(asked, wheel.way, wheel.at, performance.now());
        const encoding =
          (term as unknown as { _core?: { coreMouseService?: { activeEncoding?: string } } })._core?.coreMouseService?.activeEncoding ?? "SGR";
        term.input(wheelTurns(turns, Math.ceil(term.cols / 2), Math.ceil(term.rows / 2), encoding), false);
      }
      return false;
    }
    if (lines && term.buffer.active.type === "normal") {
      if (event.type === "keydown") {
        event.preventDefault();
        // Held down, it speeds up from where the press began (F44-5).
        if (!event.repeat) scrollHeldSince = event.timeStamp;
        term.scrollLines(lines * linesPerRepeat(event.timeStamp - scrollHeldSince));
      }
      return false;
    }
    // PageUp PageDown scroll a page, as in Terminal.app, rather than reach a
    // shell, where zsh in vi mode takes their escape for its command mode
    // (F44-2); a program with a screen of its own gets them.
    if (pages && term.buffer.active.type === "normal") {
      if (event.type === "keydown") {
        event.preventDefault();
        term.scrollPages(pages);
      }
      return false;
    }
    // In an agent's input, ⇧↵ starts a new line: it is sent as ESC ↵, as
    // ⌥↵ is, which Claude Code reads as a new line instead of submitting
    // (F34). Shells keep ⇧↵ as ↵.
    if (start.agent && isShiftEnter(event)) {
      if (event.type === "keydown") {
        // Nor does the hidden textarea get a line break of its own.
        event.preventDefault();
        if (id !== null) invoke("terminal_write", { id, data: NEW_LINE });
      }
      return false;
    }
    return true;
  });

  let id: number | null = null;
  // Set when the program exits, which can happen before `terminal_open`
  // has even returned its id.
  let ended = false;
  let disposed = false;
  /** When output last arrived, or 0 before any did. */
  let lastOutput = 0;
  /** Set while the recent output of a program shown again is drawn (F43-13). */
  let replaying = false;

  /**
   * Gives the terminal its size before its program starts or is shown again,
   * so the program draws for the width it shows at: zsh drew its
   * end-of-line mark for 80 columns in a narrower pane, a `%` left on a
   * line of its own. A hidden pane has no size; it takes the one it last
   * showed at, if any (F23-5).
   */
  async function size() {
    for (let frame = 0; frame < SIZE_FRAMES && !(container.clientWidth > 0 && container.clientHeight > 0); frame++) {
      await new Promise((done) => requestAnimationFrame(done));
    }
    if (disposed) return;
    if (container.clientWidth > 0 && container.clientHeight > 0) fit.fit();
    else {
      const last = lastSize(start.key);
      if (last) term.resize(last.cols, last.rows);
    }
    if (shown && !disposed) term.write(shown);
  }

  async function launch() {
    await size();
    if (disposed) return;
    let rendered = 0;
    const channel = new Channel<ArrayBuffer | ExitMessage | RunningMessage>();
    channel.onmessage = (message) => {
      if (disposed) return;
      if (!(message instanceof ArrayBuffer) && "running" in message) {
        // Its recent output follows and draws it again, so what was drawn
        // for it meanwhile, such as its kept screen, goes (F43-5).
        term.reset();
        replaying = true;
        // In case nothing was kept: typing is not held back for long.
        setTimeout(() => (replaying = false), 2000);
        return;
      }
      if (message instanceof ArrayBuffer) {
        lastOutput = performance.now();
        events.onOutput?.();
        const length = message.byteLength;
        term.write(new Uint8Array(message), () => {
          // The recent output comes in one piece, the first after it.
          replaying = false;
          rendered += length;
          if (rendered >= ACK_BATCH_BYTES && id !== null) {
            invoke("terminal_ack", { id, bytes: rendered });
            rendered = 0;
          }
        });
      } else {
        id = null;
        ended = true;
        // A terminal disposed of by its owner ends its program too; that is
        // no exit to report. Reporting it would close the tab and drop what
        // is kept for it, as when the page reloads (F23-3).
        if (!disposed) events.onExit?.(message.exitCode);
      }
    };
    const { cols, rows } = term;
    const opened = await invoke<{ id: number; running: boolean; session: string | null }>("terminal_open", {
      cols,
      rows,
      cwd: start.cwd,
      agent: start.agent,
      session: start.session,
      name: start.name,
      key: start.key,
      shown,
      channel,
    });
    id = opened.id;
    // Disposed of while opening: no one else will close it.
    if (disposed) {
      invoke("terminal_close", { id });
      return;
    }
    if (ended) {
      id = null;
      return;
    }
    // A resize while the terminal was opening had no id to go to, and the
    // shell would keep the old size, as when it opened in a hidden pane:
    // zsh then wraps the spaces after its end-of-line mark, an extra line
    // after every prompt.
    if (term.cols !== cols || term.rows !== rows) invoke("terminal_resize", { id, cols: term.cols, rows: term.rows });
    events.onStart?.(id, opened.session ?? undefined);
    // The command it ran before is typed, not run, once the shell has drawn
    // its prompt and gone quiet (F24-3); a program shown again runs it still.
    const command = opened.running ? undefined : start.kept?.command;
    if (command) {
      const started = performance.now();
      const timer = setInterval(() => {
        const now = performance.now();
        if (id === null || now - started > 10_000) return clearInterval(timer);
        if (lastOutput === 0 || now - lastOutput < SETTLED_MS) return;
        clearInterval(timer);
        invoke("terminal_write", { id, data: command });
      }, 100);
    }
  }

  term.onData((data) => {
    // What the terminal answers to the queries in recent output drawn again,
    // such as its colors or the cursor's place, is not sent: the program
    // asked long ago, and the shell at its prompt would take the answers
    // for typing (F43-13).
    if (replaying) return;
    const way = wheelWay(data);
    if (way !== 0) wheel = { way, at: performance.now() };
    if (id !== null) invoke("terminal_write", { id, data });
    // Mouse reports and focus in or out are not the user's typing.
    if (way === 0 && !/^\x1b\[(<|M|I$|O$)/.test(data)) events.onInput?.(data);
  });

  // The program learns every size at once, so it redraws along with a
  // dragged edge (F27-5). The terminal resizes at most once a frame anyway.
  term.onResize(({ cols, rows }) => {
    if (id !== null) invoke("terminal_resize", { id, cols, rows });
    if (container.clientWidth > 0) keepSize(start.key, cols, rows);
    showSize(cols, rows);
  });

  // Its size in columns and rows shows in the middle while it changes, and
  // fades once it has stayed put (F37). Not at the first fit.
  const sizeLabel = document.createElement("div");
  sizeLabel.className = "terminal-size";
  sizeLabel.setAttribute("aria-hidden", "true");
  container.append(sizeLabel);
  let sizeTimer: ReturnType<typeof setTimeout> | undefined;
  function showSize(cols: number, rows: number) {
    if (id === null) return;
    sizeLabel.textContent = `${cols} × ${rows}`;
    sizeLabel.classList.add("shown");
    clearTimeout(sizeTimer);
    sizeTimer = setTimeout(() => sizeLabel.classList.remove("shown"), SIZE_SHOWN_MS);
  }

  // Resizing the WebGL canvas clears it, and xterm draws it again only at
  // the next animation frame, so WebKit shows a blank frame at every resize:
  // dragged edges flickered (F27-5). Drawing it at once, in this callback,
  // which runs before the page is painted, leaves no blank frame. The render
  // service is xterm's own; without it, xterm still draws a frame later.
  const fitAndDraw = () => {
    fit.fit();
    try {
      (term as unknown as { _core?: { _renderService?: { _renderRows?(start: number, end: number): void } } })._core
        ?._renderService?._renderRows?.(0, term.rows - 1);
    } catch {
      // Drawn at the next frame instead.
    }
  };
  const observer = new ResizeObserver(fitAndDraw);
  observer.observe(container);

  // Without quasd no program runs; the tab says why, and closing it and
  // opening another tries again (F43-1).
  launch().catch((cause) => {
    ended = true;
    term.write(`\r\n\x1b[31mQuas could not run this tab's program: ${String(cause)}\x1b[0m\r\n`);
  });

  return {
    focus: () => term.focus(),
    // Without the modes, which the new shell would start in, such as mouse
    // tracking typing into zsh. A full-screen program's alternate screen is
    // kept behind its marker, for shownAgain to leave it out (F23-2).
    serialize: () => serializer.serialize({ scrollback: SCROLLBACK, excludeModes: true }),
    command: () => typed,
    selection: () => term.getSelection(),
    selectAll: () => term.selectAll(),
    paste: (text) => term.paste(text),
    write: (data) => {
      if (id !== null) invoke("terminal_write", { id, data });
    },
    setFontSize: (size) => {
      term.options.fontSize = size;
      // The area keeps its size, so no resize is observed; fit by hand.
      fitAndDraw();
    },
    dispose: () => {
      disposed = true;
      forgetSize(start.key);
      if (id !== null) invoke("terminal_close", { id });
      observer.disconnect();
      clearTimeout(sizeTimer);

      term.dispose();
    },
    release: () => {
      disposed = true;
      if (id !== null) invoke("terminal_detach", { id });
      observer.disconnect();
      clearTimeout(sizeTimer);
      term.dispose();
    },
  };
}
