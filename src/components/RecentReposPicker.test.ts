import { invoke } from "@tauri-apps/api/core";
import { fireEvent, render, screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { getRecentRepos } from "../lib/store.js";
import RecentReposPicker from "./RecentReposPicker.svelte";
import "../__tests__/helpers/tauri-mock";

vi.mock("@tauri-apps/api/core", () => ({
	invoke: vi.fn().mockResolvedValue(undefined),
}));

vi.mock("../lib/store.js", () => ({
	getRecentRepos: vi.fn().mockResolvedValue([]),
	removeRecentRepo: vi.fn().mockResolvedValue(undefined),
}));

const twoRepos = [
	{ name: "trunk", path: "/Users/test/code/trunk" },
	{ name: "dotfiles", path: "/Users/test/code/dotfiles" },
];

/** Has `invoke` answer each command from `answers`, a Mac's recent
 *  repositories by the Mac's name, and any other command with `otherwise`. */
function answering(answers: Record<string, unknown>, otherwise?: unknown) {
	vi.mocked(invoke).mockImplementation(async (command, args) => {
		if (command === "machine_recent_repositories")
			return answers[(args as { machine: string }).machine];
		return command in answers ? answers[command] : otherwise;
	});
}

const noTailscale = { list_macs: { kind: "no_tailscale" } };

beforeEach(() => answering(noTailscale));

function mount(
	props: Partial<{ onpick: () => void; onclose: () => void }> = {},
) {
	return render(RecentReposPicker, {
		props: { open: true, onpick: vi.fn(), onclose: vi.fn(), ...props },
	});
}

describe("RecentReposPicker", () => {
	it("offers Open Repository as the primary action when nothing is recent", async () => {
		vi.mocked(getRecentRepos).mockResolvedValue([]);
		mount();

		expect(await screen.findByText("Open Repository")).toHaveClass("bg-accent");
	});

	it("opens as a modal named for assistive tech", async () => {
		mount();

		expect(
			await screen.findByRole("dialog", { name: "Open a recent repository" }),
		).toHaveAttribute("open");
	});

	it("takes the focus in its search field once the recents load", async () => {
		vi.mocked(getRecentRepos).mockResolvedValue(twoRepos);
		mount();

		await screen.findAllByRole("option");

		expect(
			screen.getByRole("textbox", { name: "Search recent repositories" }),
		).toHaveFocus();
	});

	it("lists each recent repository as an option", async () => {
		vi.mocked(getRecentRepos).mockResolvedValue(twoRepos);
		mount();

		const options = await screen.findAllByRole("option");

		expect(options.map((o) => o.textContent?.trim().split(/\s+/)[0])).toEqual([
			"trunk",
			"dotfiles",
		]);
	});

	it("lists a recent repository it could not open, as an unplugged drive leaves it", async () => {
		vi.mocked(getRecentRepos).mockResolvedValue(twoRepos);
		answering(noTailscale, false);
		mount();

		const options = await screen.findAllByRole("option");

		expect(options.map((o) => o.textContent?.trim().split(/\s+/)[0])).toEqual([
			"trunk",
			"dotfiles",
		]);
	});

	it("picks the option that is clicked", async () => {
		vi.mocked(getRecentRepos).mockResolvedValue(twoRepos);
		const onpick = vi.fn();
		mount({ onpick });

		await fireEvent.click(
			await screen.findByRole("option", { name: /dotfiles/ }),
		);

		expect(onpick).toHaveBeenCalledWith(twoRepos[1]);
	});

	it("requests a folder choice when its Open Repository button is clicked", async () => {
		vi.mocked(getRecentRepos).mockResolvedValue([]);
		const onpick = vi.fn();
		mount({ onpick });

		await fireEvent.click(await screen.findByText("Open Repository"));

		expect(onpick).toHaveBeenCalledWith();
	});

	it("closes when the dialog is cancelled", async () => {
		const onclose = vi.fn();
		mount({ onclose });

		await fireEvent(await screen.findByRole("dialog"), new Event("cancel"));

		expect(onclose).toHaveBeenCalled();
	});

	describe("with the user's other Macs", () => {
		const atlas = {
			name: "tailnet://m5p/Users/ada/atlas",
			path: "/Users/ada/atlas",
		};

		const twoMacs = {
			list_macs: {
				kind: "listed",
				https: true,
				macs: [
					{ name: "m5p", online: true, last_seen: null },
					{ name: "delta", online: true, last_seen: null },
				],
			},
			m5p: { kind: "sharing", repositories: [atlas], dropped: 0 },
			delta: {
				kind: "unreached",
				reason: "not_sharing",
				why: "Trunk is not sharing there",
			},
		};

		it("lists each Mac below the recent repositories with how it stands", async () => {
			vi.mocked(getRecentRepos).mockResolvedValue(twoRepos);
			answering(twoMacs);
			mount();

			const delta = await screen.findByRole("option", {
				name: /delta.*Not sharing/,
			});

			expect(delta).toHaveTextContent(
				"Turn on Sharing in Trunk's Settings there",
			);
			expect(
				await screen.findByRole("option", { name: /m5p.*Sharing/ }),
			).toBeInTheDocument();
			expect(
				screen
					.getAllByRole("option")
					.map((o) => o.textContent?.trim().split(/\s+/)[0]),
			).toEqual(["trunk", "dotfiles", "m5p", "delta"]);
		});

		it("opens a repository on a sharing Mac in a tab once the Mac is chosen", async () => {
			vi.mocked(getRecentRepos).mockResolvedValue(twoRepos);
			answering(twoMacs);
			const onpick = vi.fn();
			mount({ onpick });

			await fireEvent.click(
				await screen.findByRole("option", { name: /m5p.*Sharing/ }),
			);
			await fireEvent.click(
				await screen.findByRole("option", { name: /atlas/ }),
			);

			expect(onpick).toHaveBeenCalledWith({
				name: "atlas on m5p",
				path: "tailnet://m5p/Users/ada/atlas",
			});
		});

		it("goes back to every Mac on Backspace in an empty search, and stays open", async () => {
			vi.mocked(getRecentRepos).mockResolvedValue(twoRepos);
			answering(twoMacs);
			const onclose = vi.fn();
			mount({ onclose });
			await fireEvent.click(
				await screen.findByRole("option", { name: /m5p.*Sharing/ }),
			);
			const search = await screen.findByRole("textbox", { name: "Search m5p" });

			await fireEvent.keyDown(search, { key: "Backspace" });

			expect(
				await screen.findByRole("textbox", {
					name: "Search recent repositories",
				}),
			).toBeInTheDocument();
			expect(onclose).not.toHaveBeenCalled();
		});

		it("does not go into a Mac that is not sharing", async () => {
			vi.mocked(getRecentRepos).mockResolvedValue(twoRepos);
			answering(twoMacs);
			mount();

			await fireEvent.click(
				await screen.findByRole("option", { name: /delta.*Not sharing/ }),
			);

			expect(
				screen.getByRole("textbox", { name: "Search recent repositories" }),
			).toBeInTheDocument();
		});

		it("reconnects to a Mac it lost once the Mac is chosen, and lists it again", async () => {
			vi.mocked(getRecentRepos).mockResolvedValue(twoRepos);
			let reconnected = false;
			vi.mocked(invoke).mockImplementation(async (command) => {
				if (command === "list_macs") return twoMacs.list_macs;
				if (command === "reconnect_machine") reconnected = true;
				if (command === "machine_recent_repositories")
					return reconnected ? twoMacs.m5p : { kind: "not_connected" };
			});
			mount();

			await fireEvent.click(
				await screen.findByRole("option", { name: /m5p.*Not connected/ }),
			);

			expect(
				await screen.findByRole("option", { name: /m5p.*Sharing/ }),
			).toBeInTheDocument();
		});

		it("says why it lists no Mac where Tailscale cannot list them", async () => {
			vi.mocked(getRecentRepos).mockResolvedValue(twoRepos);
			answering({ list_macs: { kind: "no_magic_dns" } });
			mount();

			expect(
				await screen.findByText(/MagicDNS is off for the tailnet/),
			).toBeInTheDocument();
		});

		it("lists the Macs where this Mac has no recent repository", async () => {
			vi.mocked(getRecentRepos).mockResolvedValue([]);
			answering(twoMacs);
			mount();

			expect(
				await screen.findByRole("option", { name: /m5p/ }),
			).toBeInTheDocument();
			expect(screen.getByText("Open Repository")).toBeInTheDocument();
		});
	});
});
