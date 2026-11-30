import { describe, expect, it } from "vitest";
import { SLACK_USER_EVENTS, SLACK_USER_SCOPES, slackManifest, tokenField, tokenProblem } from "./slack";

describe("slackManifest", () => {
  it("asks for the read scopes and user events over Socket Mode", () => {
    const manifest = JSON.parse(slackManifest());
    expect(manifest.oauth_config.scopes.user).toEqual(SLACK_USER_SCOPES);
    expect(manifest.settings.event_subscriptions.user_events).toEqual(SLACK_USER_EVENTS);
    expect(manifest.settings.socket_mode_enabled).toBe(true);
    expect(manifest.display_information.name.length).toBeLessThanOrEqual(35);
    // Slack refuses a longer short description.
    expect(manifest.display_information.description.length).toBeLessThanOrEqual(140);
    expect(JSON.stringify(manifest.display_information)).not.toMatch(/quas/i);
    expect(SLACK_USER_SCOPES.every((scope) => scope.endsWith(":history") || scope.endsWith(":read"))).toBe(true);
  });
});

describe("tokens", () => {
  it("says nothing of an empty or right token, and the prefix of a wrong one", () => {
    expect(tokenProblem("app", "")).toBeNull();
    expect(tokenProblem("app", " xapp-1-A ")).toBeNull();
    expect(tokenProblem("app", "xoxp-1")).toBe("Starts with xapp-");
    expect(tokenProblem("user", "xapp-1")).toBe("Starts with xoxp-");
  });

  it("places a pasted token by its prefix", () => {
    expect(tokenField("xapp-1-A")).toBe("app");
    expect(tokenField(" xoxp-1 ")).toBe("user");
    expect(tokenField("xoxb-1")).toBeNull();
  });
});
