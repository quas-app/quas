// What scripts/ui.sh does to one process's window (D2-5):
//
//   check                          whether the terminal may click and capture
//   window <pid>                   id x y width height of its window, in points
//   front <pid>                    brings it to the front; fails unless it is
//   click <pid> left|right <x> <y> at a point of its window, once in front
//   key <pid> <key code> [command] [shift] [option] [control]
//                                  presses a key, once in front
//   type <pid> <text>              types text, once in front; \n presses Return
//
// The window comes from the window list, which has it as soon as it shows.
import AppKit
import ApplicationServices
import CoreGraphics

func fail(_ message: String, _ code: Int32 = 1) -> Never {
    FileHandle.standardError.write("\(message)\n".data(using: .utf8)!)
    exit(code)
}

/// The process's largest window on screen at the normal level.
func window(of pid: pid_t) -> (id: CGWindowID, frame: CGRect)? {
    let list = CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as? [[String: Any]] ?? []
    var best: (CGWindowID, CGRect)?
    for info in list {
        guard (info[kCGWindowOwnerPID as String] as? pid_t) == pid,
              (info[kCGWindowLayer as String] as? Int) == 0,
              let id = info[kCGWindowNumber as String] as? CGWindowID,
              let bounds = info[kCGWindowBounds as String] as? NSDictionary,
              let frame = CGRect(dictionaryRepresentation: bounds) else { continue }
        if best.map({ frame.width * frame.height > $0.1.width * $0.1.height }) ?? true {
            best = (id, frame)
        }
    }
    return best
}

func front(_ pid: pid_t) {
    guard NSRunningApplication(processIdentifier: pid) != nil else { fail("no app with process id \(pid)") }
    // As System Events does: macOS ignores activate() asked by an app in the back.
    let app = AXUIElementCreateApplication(pid)
    AXUIElementSetAttributeValue(app, kAXFrontmostAttribute as CFString, kCFBooleanTrue)
    for _ in 0..<20 {
        if NSWorkspace.shared.frontmostApplication?.processIdentifier == pid { return }
        usleep(100_000)
    }
    fail("process \(pid) is not in front; nothing done")
}

func post(_ event: CGEvent?) {
    event?.post(tap: .cghidEventTap)
    usleep(60_000)
}

let arguments = Array(CommandLine.arguments.dropFirst())
guard let command = arguments.first else { fail("usage: see the top of scripts/ui/ui.swift", 2) }
if command == "check" {
    let clicks = AXIsProcessTrusted()
    let captures = CGPreflightScreenCaptureAccess()
    print("Accessibility (click, key): \(clicks ? "yes" : "NO")")
    print("Screen Recording (shot): \(captures ? "yes" : "NO")")
    exit(clicks && captures ? 0 : 1)
}
guard arguments.count >= 2, let pid = pid_t(arguments[1]) else { fail("usage: see the top of scripts/ui/ui.swift", 2) }
// A window can take a moment to reach the list after its process starts.
var found = window(of: pid)
for _ in 0..<30 where found == nil {
    usleep(100_000)
    found = window(of: pid)
}
guard let (id, frame) = found else { fail("process \(pid) shows no window") }

switch command {
case "window":
    print(id, Int(frame.minX), Int(frame.minY), Int(frame.width), Int(frame.height))
case "front":
    front(pid)
case "click":
    guard arguments.count == 5, let x = Double(arguments[3]), let y = Double(arguments[4]) else {
        fail("usage: click <pid> left|right <x> <y>", 2)
    }
    front(pid)
    let right = arguments[2] == "right"
    let point = CGPoint(x: frame.minX + x, y: frame.minY + y)
    let button: CGMouseButton = right ? .right : .left
    for type: CGEventType in [.mouseMoved, right ? .rightMouseDown : .leftMouseDown, right ? .rightMouseUp : .leftMouseUp] {
        post(CGEvent(mouseEventSource: nil, mouseType: type, mouseCursorPosition: point, mouseButton: button))
    }
case "key":
    guard arguments.count >= 3, let code = CGKeyCode(arguments[2]) else { fail("usage: key <pid> <key code> [modifiers]", 2) }
    var flags: CGEventFlags = []
    for modifier in arguments.dropFirst(3) {
        switch modifier {
        case "command": flags.insert(.maskCommand)
        case "shift": flags.insert(.maskShift)
        case "option": flags.insert(.maskAlternate)
        case "control": flags.insert(.maskControl)
        default: fail("unknown modifier \(modifier)", 2)
        }
    }
    front(pid)
    for down in [true, false] {
        let event = CGEvent(keyboardEventSource: nil, virtualKey: code, keyDown: down)
        event?.flags = flags
        post(event)
    }
case "type":
    guard arguments.count == 3 else { fail("usage: type <pid> <text>", 2) }
    front(pid)
    for character in arguments[2].replacingOccurrences(of: "\\n", with: "\n") {
        if character == "\n" {
            for down in [true, false] { post(CGEvent(keyboardEventSource: nil, virtualKey: 36, keyDown: down)) }
            continue
        }
        let units = Array(String(character).utf16)
        for down in [true, false] {
            let event = CGEvent(keyboardEventSource: nil, virtualKey: 0, keyDown: down)
            event?.keyboardSetUnicodeString(stringLength: units.count, unicodeString: units)
            post(event)
        }
    }
default:
    fail("unknown command \(command)", 2)
}
