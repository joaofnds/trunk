import { screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import {
	listMacs,
	macsListed,
	sharing,
} from "../../__tests__/helpers/picker/listed-macs.js";
import {
	keyIn,
	markedIn,
	optionNames,
	pick,
	RECENT_SEARCH,
	ShownPicker,
	searchFor,
	searchNamed,
	twoRecent,
} from "../../__tests__/helpers/picker/shown-repository-picker.js";
import { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import type { Recent } from "../../lib/command-replies.js";
import RecentReposPicker from "./RecentReposPicker.svelte";

const twoMacs = macsListed("m5p", "delta");
const atlas = {
	name: "tailnet://m5p/Users/ada/atlas",
	path: "/Users/ada/atlas",
};
const theirs: Readonly<Record<string, Recent>> = {
	m5p: sharing(atlas),
	delta: {
		kind: "unreached",
		reason: "not_sharing",
		why: "Trunk is not sharing there",
	},
};

describe(RecentReposPicker, () => {
	describe("with the user's other Macs", () => {
		let host: RepositoryReadHost;

		beforeEach(() => {
			host = RepositoryReadHost.untilTestEnds();
			host.preferences.set("recent_repos", twoRecent);
			listMacs(host, twoMacs, theirs);
		});

		it("lists each Mac below the recent repositories", async () => {
			await ShownPicker.show();

			expect(optionNames()).toEqual(["trunk", "dotfiles", "m5p", "delta"]);
		});

		it("lists them where this Mac has no recent repository", async () => {
			host.preferences.set("recent_repos", []);

			await ShownPicker.show();

			expect(optionNames()).toEqual(["m5p", "delta"]);
			expect(screen.getByText("Open Repository")).toBeInTheDocument();
		});

		it("says how each stands, and what turns sharing on where it is off", async () => {
			await ShownPicker.show();

			expect(
				screen.getByRole("option", { name: /m5p.*Sharing/ }),
			).toBeInTheDocument();
			expect(
				screen.getByRole("option", { name: /delta.*Not sharing/ }),
			).toHaveTextContent("Turn on Sharing in Trunk's Settings there");
		});

		it("says why it lists none where Tailscale cannot list them", async () => {
			listMacs(host, { kind: "no_magic_dns" });

			await ShownPicker.show();

			expect(
				screen.getByText(/MagicDNS is off for the tailnet/),
			).toBeInTheDocument();
		});

		it("picks a repository on a sharing Mac once the Mac is chosen", async () => {
			const picker = await ShownPicker.show();
			await pick(/m5p.*Sharing/);

			await pick(/atlas/);

			expect(picker.picked).toEqual([
				{ name: "atlas on m5p", path: "tailnet://m5p/Users/ada/atlas" },
			]);
		});

		it("marks the letters the search matches in a sharing Mac's repository", async () => {
			await ShownPicker.show();
			await pick(/m5p.*Sharing/);

			await searchFor("Search m5p", "atls");

			expect(markedIn(/atlas/)).toEqual(["atl", "s", "atl", "s"]);
		});

		it("goes back to every Mac on Backspace in an empty search, and stays open", async () => {
			const picker = await ShownPicker.show();
			await pick(/m5p.*Sharing/);

			await keyIn("Search m5p", "Backspace");

			expect(searchNamed(RECENT_SEARCH)).toBeInTheDocument();
			expect(picker.closes).toBe(0);
		});

		it("does not go into a Mac that is not sharing", async () => {
			await ShownPicker.show();

			await pick(/delta.*Not sharing/);

			expect(searchNamed(RECENT_SEARCH)).toBeInTheDocument();
		});

		it("reconnects to a Mac it lost once the Mac is chosen, and lists it again", async () => {
			listMacs(host, twoMacs, { ...theirs, m5p: { kind: "not_connected" } });
			host.answers("reconnect_machine", () => listMacs(host, twoMacs, theirs));
			await ShownPicker.show();

			await pick(/m5p.*Not connected/);

			expect(
				screen.getByRole("option", { name: /m5p.*Sharing/ }),
			).toBeInTheDocument();
		});
	});
});
