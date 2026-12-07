import { describe, expect, it } from "vitest";
import { joinArgs, missing, splitArgs } from "./PluginFinder";

describe("plugin form", () => {
  it("splits and joins arguments with spaces", () => {
    expect(splitArgs('-y pkg "/home/me/My Docs" \'a b\' ""')).toEqual(["-y", "pkg", "/home/me/My Docs", "a b", ""]);
    const args = ["mcp-server-git", "--repository", "/home/me/My Project"];
    expect(splitArgs(joinArgs(args))).toEqual(args);
  });
  it("knows what is still missing", () => {
    const env = [
      { name: "API_KEY", description: "", required: true, secret: true },
      { name: "OPT", description: "", required: false, secret: false },
    ];
    expect(missing(["--repository", "{folder}"], env, {})).toEqual(["args", "API_KEY"]);
    expect(missing(["--token", "<token>"], [], {})).toEqual(["args"]);
    expect(missing(["x"], env, { API_KEY: "k" })).toEqual([]);
  });
});
