# 0017. Slack through Socket Mode

- Status: Proposed
- Date: 2026-11-29

## Context

Aide ([F50](../requirements.md#f50-aide-experimental)) gathers what may need the user. Agents' reports reach it at once through their hooks, but Slack is read by Claude Code without a terminal, through the user's claude.ai Slack connector, every 10 to 30 minutes, until it was removed ([F50-5](../requirements.md#f50-aide-experimental), [F50-6](../requirements.md#f50-aide-experimental)). That has three costs:

- **Late.** A message waits up to 30 minutes, the run's own minute included, before Aide shows it.
- **Paid.** Each run cost about $0.24 at API prices, most of it Claude Code's own prompt and the tool definitions of every connector the account has, written anew each run; at 10 minutes that is some $35 a day, and most runs found nothing.
- **Unreliable.** What counts as needing the user is left to a model reading search results, and the run sees only what its searches happen to find.

The work that decides what reaches the user (is this a direct message, does it mention me, is it in a thread I am in) needs no model; only summarizing and judging importance might.

## Decision

- **A Slack app of the user's own, connected by Socket Mode.** The user creates a Slack app for their workspace and installs it for themselves. Quas opens a WebSocket to Slack with the app's app-level token (`xapp-…`, scope `connections:write`) through `apps.connections.open`, and Slack pushes events over it. Socket Mode needs no public URL, which suits a desktop app, and costs nothing.
- **Events on behalf of the user.** The app subscribes to events on behalf of users, so Slack sends what the user can see, with a user token (`xoxp-…`), not what a bot was invited to:

  | Event | Why | User scope |
  |---|---|---|
  | `message.im` | Direct messages | `im:history` |
  | `message.mpim` | Group direct messages | `mpim:history` |
  | `message.channels` | Mentions and thread replies in public channels the user is in | `channels:history` |
  | `message.groups` | The same in private channels | `groups:history` |

  To name things and link to them, the user token also takes `users:read` (people's names), `usergroups:read` (which groups the user is in, for `@group` mentions), `channels:read` and `groups:read` (channel names), and `search:read` (catching up, below). Every scope reads; none writes or sends.
- **Rules decide, without a model.** A small Rust module in the app receives each event, acknowledges it within Slack's three seconds by its `envelope_id`, and keeps it only when it needs the user:
  - a direct or group direct message to the user, not from the user;
  - a message mentioning the user (`<@U…>`) or a group the user is in (`<!subteam^S…>`), or `@here`/`@channel` in a channel on the user's list (below);
  - a reply in a thread the user started or replied in;
  - not the user's own message, a bot's unless it mentions the user, or an edit or a join.

  A kept message becomes an Aide item at once, with its place, author, text, time and permalink (`chat.getPermalink`), as a Slack item is today.
- **A model only where it adds something, one message at a time.** A summary and a one-line why are made for long messages only, by a small model given that one message and its thread, and not for short ones, which show as written. Cost goes with messages kept, not with time, and is a small fraction of a cent each.
- **`@here` and `@channel` only where the user asks.** They count only in channels on a list the user keeps. The list starts empty and Quas never offers to fill it: a channel is added or removed only when the user asks, such as from a Slack item's menu in Aide or in Slack's setup.
- **Dealt with only by the user, in Aide.** A message stays in Needs you until the user marks it with `E` ([F50-10](../requirements.md#f50-aide-experimental)). The user's reply does not deal with it, since a reply may close the request, ask back, or only promise to look soon, and nothing in the reply tells which; reactions are not read either, for now.
- **Catching up.** When Quas starts or the socket comes back after a gap, it asks `search.messages` with the user token for what mentioned the user or came to them directly since the last event it kept, so nothing sent while Quas was closed is missed.
- **Tokens in the Keychain.** Both tokens are kept in the macOS Keychain under Quas's name, entered once in a setup step, never in a file or the page's storage, and never sent anywhere but Slack.
- **One workspace.** Quas connects to one Slack workspace, the user's own. Tokens are kept as a pair per workspace and the connection is opened per pair, so more workspaces can be added later without changing the shape.
- **Staying connected.** Slack closes Socket Mode connections from time to time and says so with a `disconnect` message; Quas opens a new one then, and after a network loss backs off from one second to a minute. The sidebar's Aide entry says when Slack is not connected.
- **Claude's Slack run is removed.** The Claude run, its schedule, `Gather now` and its cost display are removed outright, ahead of the socket, with no daily sweep kept in reserve: Slack reaches Aide only through the user's own app. What that loses is said plainly in Slack's setup: channel talk that does not mention the user, workspaces whose admins do not approve the app, and messages sent while Quas is closed until catching up exists.

## Setting up

1. At api.slack.com/apps, create an app from scratch in the workspace.
2. Under Socket Mode, enable it and create an app-level token with `connections:write`; copy it (`xapp-…`).
3. Under OAuth & Permissions, add the user token scopes above.
4. Under Event Subscriptions, enable events and, under "Subscribe to events on behalf of users", add `message.im`, `message.mpim`, `message.channels` and `message.groups`.
5. Install the app to the workspace, approving as the user, and copy the user OAuth token (`xoxp-…`). A workspace that requires an admin's approval for apps asks for it here.
6. In Quas, paste both tokens into Aide's Slack setup, which keeps them in the Keychain and connects.

## Alternatives considered

| Alternative | Why not |
|---|---|
| Keep the Claude run through the claude.ai connector | Late, about $0.24 a run, and leaves deciding to a model reading search results (Context). |
| Ask the Web API every minute with the same user token | Free, but a minute late at best, against rate limits, and more code to page through conversations than events need. |
| Read Slack's notifications from macOS Notification Center | No Slack setup and free, but needs Full Disk Access to a private database that changes between macOS versions, and misses channels whose notifications are off. |
| The Events API over HTTP | Needs a public URL to receive events, which a desktop app has not. |
| The legacy RTM API | Not offered to new apps. |
| A bot token instead of a user token | A bot sees only conversations it was added to, not the user's direct messages or mentions. |

## Consequences

- Messages reach Aide within seconds, and asking Slack costs nothing; only summaries of long messages cost, per message.
- The user creates and installs a Slack app once, and an organization may have to approve it.
- Quas holds a token that reads everything the user can read in Slack; it stays in the Keychain, is used only to talk to Slack, and the app can be removed in Slack at any time, which revokes it.
- Slack's rate limits apply to catching up and permalinks, not to receiving events.
- Other sources (mail, issue trackers) can follow the same shape: events pushed where offered, rules first, a model per item only where it helps.

