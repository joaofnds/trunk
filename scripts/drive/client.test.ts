import { describe, expect, it } from "vitest";
import { preferencesOpening } from "./client.js";

describe("preferencesOpening", () => {
	it.each([
		["/Users/ada/code/atlas", "atlas"],
		["tailnet://delta/Users/ada/code/atlas", "atlas on delta"],
	])("names the tab on %s as the app does, %s", (repo, name) => {
		expect(preferencesOpening(repo).open_tabs[0].repoName).toBe(name);
	});
});
