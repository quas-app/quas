/**
 * Setting up Slack through Socket Mode (ADR 0017, F50-11): the manifest that
 * creates the user's Slack app with its scopes and events, and the checks on
 * the two tokens as they are pasted.
 */

/** Where a Slack app is created from a manifest. */
export const SLACK_APPS_URL = "https://api.slack.com/apps?new_app=1";
/** The user's Slack apps, where an app's events are turned back on. */
export const SLACK_APP_LIST_URL = "https://api.slack.com/apps";

/** The user scopes the app asks for: all read, none write (ADR 0017). */
export const SLACK_USER_SCOPES = [
  "im:history",
  "mpim:history",
  "channels:history",
  "groups:history",
  "users:read",
  "usergroups:read",
  "channels:read",
  "groups:read",
  "search:read",
];

/** The events Slack sends on behalf of the user. */
export const SLACK_USER_EVENTS = ["message.im", "message.mpim", "message.channels", "message.groups"];

/** The app's manifest, pasted at api.slack.com under Create app › From a manifest. */
export function slackManifest(): string {
  return JSON.stringify(
    {
      display_information: {
        name: "Message reader (read-only)",
        description: "Finds messages that need you: direct messages, mentions and replies in your threads. Read-only; never posts or changes anything.",
      },
      oauth_config: { scopes: { user: SLACK_USER_SCOPES } },
      settings: {
        event_subscriptions: { user_events: SLACK_USER_EVENTS },
        socket_mode_enabled: true,
        org_deploy_enabled: false,
        token_rotation_enabled: false,
      },
    },
    null,
    2,
  );
}

export type TokenField = "app" | "user";

const PREFIX: Record<TokenField, string> = { app: "xapp-", user: "xoxp-" };

/** What is wrong with a token as entered, or null: empty or right is nothing to say. */
export function tokenProblem(field: TokenField, value: string): string | null {
  const token = value.trim();
  return !token || token.startsWith(PREFIX[field]) ? null : `Starts with ${PREFIX[field]}`;
}

/** Which field a pasted token belongs in, by its prefix, or null when neither. */
export function tokenField(value: string): TokenField | null {
  const token = value.trim();
  return token.startsWith(PREFIX.app) ? "app" : token.startsWith(PREFIX.user) ? "user" : null;
}
