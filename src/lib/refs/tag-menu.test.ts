import { describe, expect, it } from "vitest";
import { aRemoteName, aTagName } from "../../__tests__/helpers/git-names.js";
import { menuTexts } from "../../__tests__/helpers/refs/menu-texts.js";
import { tagMenuEntriesOf } from "./tag-menu.js";

describe(tagMenuEntriesOf, () => {
	it("offers a push to each remote, then a delete here and on each remote", () => {
		const groups = tagMenuEntriesOf(
			aTagName("v1.0"),
			[aRemoteName("origin"), aRemoteName("fork")],
			{ remoteBusy: false },
		);

		expect(menuTexts(groups)).toEqual([
			["Push v1.0 to origin", "Push v1.0 to fork"],
			[
				"Delete v1.0 Locally",
				"Delete v1.0 from origin",
				"Delete v1.0 from fork",
			],
		]);
		expect(groups[1]?.map((entry) => entry.action)).toEqual([
			{ kind: "delete" },
			{ kind: "delete_remote", remote: "origin" },
			{ kind: "delete_remote", remote: "fork" },
		]);
	});

	it("offers only the delete in a repository with no remote", () => {
		expect(
			menuTexts(tagMenuEntriesOf(aTagName("v1.0"), [], { remoteBusy: false })),
		).toEqual([["Delete v1.0"]]);
	});

	it("turns off what talks to a remote while a remote operation runs", () => {
		const enabled = tagMenuEntriesOf(
			aTagName("v1.0"),
			[aRemoteName("origin")],
			{
				remoteBusy: true,
			},
		).map((group) => group.map((entry) => [entry.text, entry.enabled]));

		expect(enabled).toEqual([
			[["Push v1.0 to origin", false]],
			[
				["Delete v1.0 Locally", true],
				["Delete v1.0 from origin", false],
			],
		]);
	});
});
