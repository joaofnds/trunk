import { describe, expect, it } from "vitest";
import type { Mac, Macs, Recent } from "../command-replies.js";
import {
	machineItems,
	recentItems,
	type ShownRepository,
	viewLabels,
} from "./recent-picker-items.js";

const m5p: Mac = { name: "m5p", online: true, last_seen: null };
const uscca: Mac = { name: "uscca", online: false, last_seen: null };
const macs: Macs = { kind: "listed", macs: [m5p, uscca], https: true };

const trunk = shown("trunk", "~/trunk");

function shown(name: string, path: string): ShownRepository {
	return { repo: { name, path: path.replace("~", "/Users/me") }, name, path };
}

describe("this Mac's recent repositories", () => {
	it("stand alone where there are no Macs", () => {
		expect(recentItems("", [trunk], { kind: "no_tailscale" })).toEqual([
			{ kind: "repository", ...trunk, marks: [] },
		]);
	});

	it("come above the Macs", () => {
		expect(recentItems("", [trunk], macs)).toEqual([
			{ kind: "section", label: "Recent" },
			{ kind: "repository", ...trunk, marks: [] },
			{ kind: "section", label: "Machines" },
			{ kind: "mac", mac: m5p },
			{ kind: "mac", mac: uscca },
		]);
	});

	it("come above why no Mac is listed", () => {
		expect(recentItems("", [trunk], { kind: "tagged" })).toEqual([
			{ kind: "section", label: "Recent" },
			{ kind: "repository", ...trunk, marks: [] },
			{ kind: "section", label: "Machines" },
			{
				kind: "notice",
				text: "This Mac is tagged in Tailscale, so no Mac is its own",
			},
		]);
	});

	it("are filtered by the search as the Macs are", () => {
		expect(recentItems("usc", [trunk], macs)).toEqual([
			{ kind: "section", label: "Machines" },
			{ kind: "mac", mac: uscca },
		]);
	});

	it("match fuzzily on the path shown, which marks the letters", () => {
		const lms = shown("api", "~/code/livefire/lms/api");

		expect(recentItems("lf api", [trunk, lms], null)).toEqual([
			{ kind: "repository", ...lms, marks: [7, 11, 20, 21, 22] },
		]);
	});
});

describe("a chosen Mac's recent repositories", () => {
	const sharing: Recent = {
		kind: "sharing",
		repositories: [
			{ name: "tailnet://m5p/Users/ada/atlas", path: "/Users/ada/atlas" },
			{ name: "tailnet://m5p/Users/ada/trunk", path: "/Users/ada/trunk" },
		],
		dropped: 0,
	};

	it("come above the way to browse its folders", () => {
		expect(machineItems({ query: "tru", machine: "m5p" }, sharing)).toEqual([
			{ kind: "section", label: "Recent on m5p" },
			{
				kind: "repository",
				repo: { name: "trunk on m5p", path: "tailnet://m5p/Users/ada/trunk" },
				name: "trunk",
				path: "/Users/ada/trunk",
				marks: [11, 12, 13],
			},
			{ kind: "browse", machine: "m5p" },
		]);
	});

	it("match fuzzily, which marks the letters", () => {
		expect(
			machineItems({ query: "atls", machine: "m5p" }, sharing),
		).toContainEqual(
			expect.objectContaining({ name: "atlas", marks: [11, 12, 13, 15] }),
		);
	});

	it("say so where the Mac opened none", () => {
		const none: Recent = { kind: "sharing", repositories: [], dropped: 0 };

		expect(machineItems({ query: "", machine: "m5p" }, none)).toEqual([
			{ kind: "section", label: "Recent on m5p" },
			{ kind: "notice", text: "Trunk there has opened no repository yet" },
			{ kind: "browse", machine: "m5p" },
		]);
	});
});

describe("what the picker calls its search field and list", () => {
	it.each([
		[
			{ kind: "all" },
			"Search recent repositories",
			"Search recent repositories",
			"Recent repositories",
		],
		[
			{ kind: "machine", machine: "m5p" },
			"Search m5p",
			"Search m5p",
			"Recent repositories on m5p",
		],
		[
			{ kind: "folder", machine: "m5p" },
			"Search folders on m5p",
			"Type a path, like ~/code/",
			"Folders in ~/code on m5p",
		],
	] as const)(
		"names the search field and list for %j",
		(view, search, placeholder, list) => {
			expect(viewLabels(view, "~/code")).toEqual({ search, placeholder, list });
		},
	);
});
