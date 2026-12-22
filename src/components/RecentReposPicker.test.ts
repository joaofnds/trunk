import { invoke } from "@tauri-apps/api/core";
import { fireEvent, render, screen } from "@testing-library/svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { BackendCall } from "../__tests__/helpers/backend-call.js";
import { getRecentRepos } from "../lib/store.js";
import { _resetToasts, toasts } from "../lib/toast.svelte.js";
import RecentReposPicker from "./RecentReposPicker.svelte";
import "../__tests__/helpers/tauri-mock";

vi.mock("@tauri-apps/api/core", () => ({
	invoke: vi.fn().mockResolvedValue(undefined),
}));

/** A Fake of the saved choice to show hidden folders, which shows a change
 *  at once and then saves it, as the store's shared preferences do. */
const hiddenFolders = vi.hoisted(() => {
	type Snapshot = { value: boolean; resolved: boolean };
	const watchers = new Set<(snapshot: Snapshot) => void>();
	let shown = false;
	let saving: "works" | "fails" = "works";

	function show(next: boolean) {
		shown = next;
		for (const watch of watchers) watch({ value: shown, resolved: true });
	}

	return {
		preference: {
			subscribe(watch: (snapshot: Snapshot) => void) {
				watch({ value: shown, resolved: true });
				watchers.add(watch);
				return () => watchers.delete(watch);
			},
		},
		async change(next: boolean) {
			show(next);
			if (saving === "fails") throw new Error("the disk is full");
		},
		get shown() {
			return shown;
		},
		failSaving() {
			saving = "fails";
		},
		reset() {
			shown = false;
			saving = "works";
		},
	};
});

vi.mock("../lib/store.js", () => ({
	getRecentRepos: vi.fn().mockResolvedValue([]),
	removeRecentRepo: vi.fn().mockResolvedValue(undefined),
	hiddenFoldersPreference: hiddenFolders.preference,
	changeHiddenFoldersShown: hiddenFolders.change,
}));

beforeEach(() => {
	hiddenFolders.reset();
	_resetToasts();
});

const twoRepos = [
	{ name: "trunk", path: "/Users/test/code/trunk" },
	{ name: "dotfiles", path: "/Users/test/code/dotfiles" },
];

/** Has `invoke` answer each command from `answers`, a Mac's recent
 *  repositories by the Mac's name, and any other command with `otherwise`. */
function answering(answers: Record<string, unknown>, otherwise?: unknown) {
	vi.mocked<BackendCall>(invoke).mockImplementation(async (command, args) => {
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

	it("finds a recent repository by the letters of its folders and name, as fzf does", async () => {
		const lms = { name: "api", path: "/Users/test/code/livefire/lms/api" };
		vi.mocked(getRecentRepos).mockResolvedValue([...twoRepos, lms]);
		mount();
		const field = await screen.findByRole("textbox", {
			name: "Search recent repositories",
		});
		await screen.findAllByRole("option");

		await fireEvent.input(field, { target: { value: "livefire api" } });

		expect(
			screen.getAllByRole("option").map((option) => option.textContent),
		).toEqual([expect.stringContaining("livefire/lms/api")]);
	});

	it("marks the letters the search matches in a recent repository's name and path", async () => {
		vi.mocked(getRecentRepos).mockResolvedValue(twoRepos);
		mount();
		const field = await screen.findByRole("textbox", {
			name: "Search recent repositories",
		});
		await screen.findAllByRole("option");

		await fireEvent.input(field, { target: { value: "trk" } });

		const marked = screen.getByRole("option", { name: /trunk/ });
		expect(
			[...marked.querySelectorAll("mark")].map((mark) => mark.textContent),
		).toEqual(["tr", "k", "tr", "k"]);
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

	it("leaves Enter to an input method that is composing", async () => {
		vi.mocked(getRecentRepos).mockResolvedValue(twoRepos);
		const onpick = vi.fn();
		mount({ onpick });
		const field = screen.getByRole("textbox", {
			name: "Search recent repositories",
		});

		await screen.findAllByRole("option");

		await fireEvent.keyDown(field, { key: "Enter", isComposing: true });
		await fireEvent.keyDown(field, { key: "Enter", keyCode: 229 });

		expect(onpick).not.toHaveBeenCalled();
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

		it("marks the letters the search matches in a sharing Mac's repository", async () => {
			vi.mocked(getRecentRepos).mockResolvedValue(twoRepos);
			answering(twoMacs);
			mount();
			await fireEvent.click(
				await screen.findByRole("option", { name: /m5p.*Sharing/ }),
			);
			const search = await screen.findByRole("textbox", { name: "Search m5p" });

			await fireEvent.input(search, { target: { value: "atls" } });

			const marked = screen.getByRole("option", { name: /atlas/ });
			expect(
				[...marked.querySelectorAll("mark")].map((mark) => mark.textContent),
			).toEqual(["atl", "s", "atl", "s"]);
		});

		it("goes back to every Mac on Backspace in an empty search, and stays open", async () => {
			vi.mocked(getRecentRepos).mockResolvedValue(twoRepos);
			answering(twoMacs);
			const onclose = vi.fn();
			mount({ onclose });
			await fireEvent.click(
				await screen.findByRole("option", { name: /m5p.*Sharing/ }),
			);
			const search = await screen.findByRole("textbox", {
				name: "Search m5p",
			});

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
			vi.mocked<BackendCall>(invoke).mockImplementation(async (command) => {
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

	describe("browsing a Mac's folders", () => {
		const macs = {
			kind: "listed",
			https: true,
			macs: [{ name: "m5p", online: true, last_seen: null }],
		};

		function folder(path: string, entries: object[], repository = false) {
			return {
				kind: "listed",
				name: `tailnet://m5p${path}`,
				path,
				repository,
				entries,
				dropped: 0,
			};
		}

		function subfolder(path: string, is: object = {}) {
			return {
				name: `tailnet://m5p${path}`,
				path,
				repository: false,
				hidden: false,
				modified: 0,
				...is,
			};
		}

		const home = folder("/Users/ada", [
			subfolder("/Users/ada/.t3", { hidden: true }),
			subfolder("/Users/ada/code"),
		]);
		const folders: Record<string, unknown> = {
			"~": home,
			"~/.t3": folder("/Users/ada/.t3", [
				subfolder("/Users/ada/.t3/wt", { repository: true }),
			]),
			"~/code": folder("/Users/ada/code", []),
			"~/code/trunk": folder("/Users/ada/code/trunk", [], true),
			"/Users": folder("/Users", [subfolder("/Users/ada")]),
			"/gone": { kind: "failed", why: "/gone does not exist" },
		};
		let asked: string[] = [];

		// jsdom lays nothing out, so it has no scrollIntoView for the arrow keys
		// to bring the highlighted folder into view with.
		const scrollIntoView = Element.prototype.scrollIntoView;
		beforeEach(() => {
			Element.prototype.scrollIntoView = () => {};
		});
		afterEach(() => {
			Element.prototype.scrollIntoView = scrollIntoView;
		});

		/** Has the one Mac share and answer each folder from `folders`, and
		 *  records the folders it is asked for. */
		function sharingFolders(answer = (key: string) => folders[key]) {
			asked = [];
			vi.mocked<BackendCall>(invoke).mockImplementation(
				async (command, args) => {
					if (command === "list_macs") return macs;
					if (command === "machine_recent_repositories")
						return { kind: "sharing", repositories: [], dropped: 0 };
					if (command === "machine_folder") {
						const named = (args as { folder: string }).folder;
						asked.push(named);
						return answer(named);
					}
				},
			);
		}

		async function browseHome() {
			vi.mocked(getRecentRepos).mockResolvedValue(twoRepos);
			const onpick = vi.fn();
			mount({ onpick });
			await browseFromTheMac();
			return onpick;
		}

		/** Picks the Mac in the open picker and browses its home folder. */
		async function browseFromTheMac() {
			await fireEvent.click(
				await screen.findByRole("option", { name: /m5p.*Sharing/ }),
			);
			await fireEvent.click(
				await screen.findByRole("option", { name: "Browse folders on m5p…" }),
			);
			await screen.findByRole("option", { name: /code/ });
		}

		/** Waits until the picker has taken in every answer already given: the
		 *  stubbed commands answer in promise jobs, which all run before the
		 *  next task. */
		function answersTakenIn() {
			return new Promise((resolve) => setTimeout(resolve));
		}

		function field(): HTMLInputElement {
			return screen.getByRole("textbox", { name: "Search folders on m5p" });
		}

		function type(value: string) {
			return fireEvent.input(field(), { target: { value } });
		}

		function press(key: string) {
			return fireEvent.keyDown(field(), { key });
		}

		it("starts at home, with its path in the field", async () => {
			sharingFolders();
			await browseHome();

			expect(asked).toEqual(["~"]);
			expect(field()).toHaveValue("~/");
		});

		it("lists the folder a typed path names, filtered by what follows its last slash", async () => {
			sharingFolders();
			await browseHome();

			await type("~/.t3/w");

			expect(
				await screen.findByRole("option", { name: /^wt/ }),
			).toBeInTheDocument();
			expect(asked).toEqual(["~", "~/.t3"]);
		});

		it("marks the letters the filter matches in each folder's name", async () => {
			sharingFolders();
			await browseHome();

			await type("~/cd");

			const marked = screen.getByRole("option", { name: /code/ });
			expect(
				[...marked.querySelectorAll("mark")].map((mark) => mark.textContent),
			).toEqual(["c", "d"]);
		});

		it("goes into the first subfolder on Tab, putting its path in the field", async () => {
			sharingFolders();
			await browseHome();

			await press("Tab");

			expect(field()).toHaveValue("~/code/");
			expect(await screen.findByText("No folders here")).toBeInTheDocument();
		});

		it("goes into the highlighted subfolder on Return", async () => {
			sharingFolders();
			await browseHome();

			await press("Enter");

			expect(field()).toHaveValue("~/code/");
		});

		it("goes up to the enclosing folder from the way up the arrow keys reach", async () => {
			sharingFolders();
			await browseHome();

			await press("ArrowUp");
			await press("Enter");

			expect(field()).toHaveValue("/Users/");
		});

		it("completes a repository's name on Tab and opens it on Return", async () => {
			sharingFolders();
			const onpick = await browseHome();
			await type("~/.t3/w");
			await screen.findByRole("option", { name: /^wt/ });

			await press("Tab");
			expect(onpick).not.toHaveBeenCalled();
			expect(field()).toHaveValue("~/.t3/wt");
			await press("Enter");

			expect(onpick).toHaveBeenCalledWith({
				name: "wt on m5p",
				path: "tailnet://m5p/Users/ada/.t3/wt",
			});
		});

		it("goes to the enclosing folder when the slash after a folder is deleted", async () => {
			sharingFolders();
			await browseHome();
			await press("Enter");
			await screen.findByText("No folders here");

			await type("~/code");

			expect(
				await screen.findByRole("option", { name: /code/ }),
			).toBeInTheDocument();
			expect(asked).toEqual(["~", "~/code", "~"]);
		});

		it("goes up on the way-up row", async () => {
			sharingFolders();
			await browseHome();
			await press("Enter");
			await screen.findByText("No folders here");

			await fireEvent.click(
				screen.getByRole("option", { name: /Up to the enclosing folder/ }),
			);

			expect(field()).toHaveValue("~/");
		});

		it("opens a repository in a hidden folder that Trunk there never opened", async () => {
			sharingFolders();
			const onpick = await browseHome();

			await fireEvent.keyDown(field(), {
				key: ">",
				metaKey: true,
				shiftKey: true,
			});
			await fireEvent.click(screen.getByRole("option", { name: /\.t3/ }));
			await fireEvent.click(await screen.findByRole("option", { name: /wt/ }));

			expect(onpick).toHaveBeenCalledWith({
				name: "wt on m5p",
				path: "tailnet://m5p/Users/ada/.t3/wt",
			});
		});

		it("names a repository among the folders as one, for those who cannot see its icon", async () => {
			sharingFolders();
			await browseHome();
			const plainName = screen.getByRole("option", {
				name: /code/,
			}).textContent;

			await type("~/.t3/");

			expect(plainName).not.toMatch(/Repository/);
			expect(
				await screen.findByRole("option", { name: /^wt Repository/ }),
			).toBeInTheDocument();
		});

		it("shows the hidden folders once the filter starts with a dot", async () => {
			sharingFolders();
			await browseHome();

			await type("~/.");

			expect(screen.getByRole("option", { name: /\.t3/ })).toBeInTheDocument();
		});

		it("shows the hidden folders while its toggle is pressed, and remembers it", async () => {
			sharingFolders();
			await browseHome();
			const toggle = screen.getByRole("button", {
				name: "Show hidden folders",
			});

			await fireEvent.click(toggle);

			expect(toggle).toHaveAttribute("aria-pressed", "true");
			expect(screen.getByRole("option", { name: /\.t3/ })).toBeInTheDocument();
			expect(hiddenFolders.shown).toBe(true);
		});

		it("shows the hidden folders from the start where the user last showed them", async () => {
			await hiddenFolders.change(true);
			sharingFolders();
			await browseHome();

			expect(screen.getByRole("option", { name: /\.t3/ })).toBeInTheDocument();
		});

		it("keeps showing the hidden folders when it opens again", async () => {
			sharingFolders();
			vi.mocked(getRecentRepos).mockResolvedValue(twoRepos);
			const { rerender } = mount();
			await browseFromTheMac();
			await fireEvent.click(
				screen.getByRole("button", { name: "Show hidden folders" }),
			);

			await rerender({ open: false });
			await rerender({ open: true });
			await browseFromTheMac();

			expect(screen.getByRole("option", { name: /\.t3/ })).toBeInTheDocument();
		});

		it("says so when it cannot save the choice to show hidden folders", async () => {
			hiddenFolders.failSaving();
			sharingFolders();
			await browseHome();

			await fireEvent.click(
				screen.getByRole("button", { name: "Show hidden folders" }),
			);
			await answersTakenIn();

			expect(toasts.items).toContainEqual(
				expect.objectContaining({
					message: "Could not save the hidden folders setting",
					kind: "error",
				}),
			);
		});

		it("tells assistive tech the shortcut that shows the hidden folders", async () => {
			sharingFolders();
			await browseHome();

			expect(
				screen.getByRole("button", { name: "Show hidden folders" }),
			).toHaveAttribute("aria-keyshortcuts", "Meta+Shift+Period");
		});

		it("names the keys the highlighted folder answers to", async () => {
			sharingFolders();
			await browseHome();

			const pairs = [
				...screen.getByRole("note", { name: "Keyboard shortcuts" }).children,
			].map((pair) => pair.textContent?.trim());

			expect(pairs).toContain("↵ enter folder");
			expect(pairs).toContain("⇥ complete");
		});

		it("goes back to the Mac on Backspace in an empty field, and stays open", async () => {
			sharingFolders();
			const onclose = vi.fn();
			await browseHome();

			await type("");
			await press("Backspace");

			expect(
				await screen.findByRole("textbox", { name: "Search m5p" }),
			).toBeInTheDocument();
			expect(onclose).not.toHaveBeenCalled();
		});

		it("says why it could not list a folder", async () => {
			sharingFolders();
			await browseHome();

			await type("/gone/");

			expect(await screen.findByRole("status")).toHaveTextContent(
				"/gone does not exist",
			);
			expect(screen.queryByText("No matches")).toBeNull();
		});

		it("stops saying why a folder could not be listed once the field names no folder", async () => {
			sharingFolders();
			await browseHome();
			await type("/gone/");
			await screen.findByRole("status");

			await type("");

			expect(screen.getByRole("status")).not.toHaveTextContent(
				"/gone does not exist",
			);
		});

		it("offers to reconnect to a Mac it lost while browsing, once the user goes back to it", async () => {
			sharingFolders((key) =>
				key === "/gone" ? { kind: "not_connected" } : folders[key],
			);
			await browseHome();
			await type("/gone/");
			await screen.findByText(/Not connected/);

			await type("");
			await press("Backspace");
			await fireEvent.keyDown(
				await screen.findByRole("textbox", { name: "Search m5p" }),
				{ key: "Backspace" },
			);

			expect(
				await screen.findByRole("option", { name: /m5p.*Not connected/ }),
			).toBeInTheDocument();
		});

		it("writes paths from home once home answers, even after the user went on", async () => {
			let answerHome: (answer: unknown) => void = () => {};
			sharingFolders((key) => {
				if (key === "~")
					return new Promise((resolve) => (answerHome = resolve));
				return key === "/Users/ada" ? home : folders[key];
			});
			vi.mocked(getRecentRepos).mockResolvedValue(twoRepos);
			mount();
			await fireEvent.click(
				await screen.findByRole("option", { name: /m5p.*Sharing/ }),
			);
			await fireEvent.click(
				await screen.findByRole("option", { name: "Browse folders on m5p…" }),
			);
			await type("/Users/ada/");
			await screen.findByRole("option", { name: /code/ });
			answerHome(home);
			await answersTakenIn();

			await press("Enter");

			expect(field()).toHaveValue("~/code/");
		});

		it("keeps the folder the user went on to when the one they left answers late", async () => {
			const answers = new Map<string, (answer: unknown) => void>();
			sharingFolders((key) =>
				key === "~/code" || key === "~/code/trunk"
					? new Promise((resolve) => answers.set(key, resolve))
					: folders[key],
			);
			await browseHome();
			await press("Enter");
			await type("~/code/trunk/");
			answers.get("~/code/trunk")?.(folders["~/code/trunk"]);
			await answersTakenIn();
			// The same turn takes in the answer the user waits for, so it is
			// long enough for the one they left.
			expect(
				screen.getByRole("option", { name: "Open trunk on m5p" }),
			).toBeInTheDocument();

			answers.get("~/code")?.(folders["~/.t3"]);
			await answersTakenIn();

			expect(
				screen.getByRole("option", { name: "Open trunk on m5p" }),
			).toBeInTheDocument();
			expect(screen.queryByRole("option", { name: /wt/ })).toBeNull();
		});
	});
});
