#!/usr/bin/env python3
"""Asks a quasd what it runs, without the screen (F43-12 in docs/requirements.md).

  scripts/quasd.py sockets              the quasd sockets in $TMPDIR
  scripts/quasd.py <socket> list        the tab ids of its programs
  scripts/quasd.py <socket> peek <id>   what it keeps of one's output, as text
  scripts/quasd.py <socket> quit        ends every program, as a confirmed quit

Peeking leaves the program with the app showing it; quitting does not ask.
"""
import glob
import json
import os
import socket
import struct
import sys

JSON, OUTPUT = 1, 2


def send(conn, message):
    data = json.dumps(message).encode()
    conn.sendall(struct.pack(">I", len(data) + 1) + bytes([JSON]) + data)


def receive(conn):
    def exactly(n):
        data = b""
        while len(data) < n:
            chunk = conn.recv(n - len(data))
            if not chunk:
                return None
            data += chunk
        return data

    head = exactly(4)
    if head is None:
        return None
    body = exactly(struct.unpack(">I", head)[0])
    return None if body is None else (body[0], body[1:])


def connect(path):
    conn = socket.socket(socket.AF_UNIX)
    conn.settimeout(5)
    conn.connect(path)
    return conn


def reply(conn):
    frame = receive(conn)
    if frame is None or frame[0] != JSON:
        sys.exit("quasd did not answer")
    answer = json.loads(frame[1])
    if not answer.get("ok"):
        sys.exit(f"quasd refused: {answer.get('error')}")
    return answer


def main(args):
    if args[:1] == ["sockets"]:
        for path in sorted(glob.glob(os.path.join(os.environ.get("TMPDIR", "/tmp"), "quasd-*.sock"))):
            print(path)
        return
    if len(args) < 2:
        sys.exit(__doc__)
    path, command = args[0], args[1]
    conn = connect(path)
    if command == "list":
        send(conn, {"op": "list"})
        for key in reply(conn).get("keys", []):
            print(key)
    elif command == "peek" and len(args) == 3:
        send(conn, {"op": "peek", "key": args[2]})
        print(f"process {reply(conn).get('pid')}", file=sys.stderr)
        frame = receive(conn)
        sys.stdout.write(frame[1].decode("utf-8", "replace") if frame else "")
    elif command == "quit":
        send(conn, {"op": "app", "version": 1})
        reply(conn)
        send(conn, {"op": "quit"})
        # Hooks quasd kept may come before the answer to quitting.
        while True:
            frame = receive(conn)
            if frame is None or json.loads(frame[1]).get("ok"):
                break
    else:
        sys.exit(__doc__)


if __name__ == "__main__":
    main(sys.argv[1:])
