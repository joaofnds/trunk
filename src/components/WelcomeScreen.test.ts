import { invoke } from "@tauri-apps/api/core";
import { fireEvent, render, screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { FakePreferences } from "../__tests__/helpers/fake-preferences.js";
import WelcomeScreen from "./WelcomeScreen.svelte";

// Shared Tauri mock (mocks invoke, dialog, clipboard, etc.)
import "../__tests__/helpers/tauri-mock";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

// Explicitly mock @tauri-apps/api/path to prevent real homeDir call
vi.mock("@tauri-apps/api/path", () => ({
	homeDir: vi.fn().mockResolvedValue("/Users/test"),
}));

describe("WelcomeScreen", () => {
	let preferences: FakePreferences;

	beforeEach(() => {
		preferences = new FakePreferences();
		vi.mocked(invoke).mockImplementation(
			(command, args): Promise<unknown> =>
				preferences.answer(command, args as Record<string, unknown>),
		);
	});

	// Renders with one recent repo seeded and returns its clickable row.
	async function renderWithRecentRepo(onopen = vi.fn()) {
		preferences.saved.set("recent_repos", [
			{ name: "trunk", path: "/Users/test/code/trunk" },
		]);

		render(WelcomeScreen, { props: { onopen } });
		const row = (await screen.findByText("trunk")).closest("button");

		expect(row).toBeTruthy();
		return { row: row as Element, onopen };
	}

	it("renders 'Open Repository' button", () => {
		render(WelcomeScreen, {
			props: { onopen: vi.fn() },
		});
		expect(screen.getByText("Open Repository")).toBeInTheDocument();
	});

	it("draws Open Repository as the large primary action", () => {
		render(WelcomeScreen, { props: { onopen: vi.fn() } });

		expect(screen.getByText("Open Repository")).toHaveClass(
			"bg-accent",
			"h-control-lg",
		);
	});

	it("keeps the remove control a small ghost icon that shows under the pointer", async () => {
		await renderWithRecentRepo();

		const remove = screen.getByLabelText("Remove from recent");
		expect(remove).toHaveClass("w-control-sm", "bg-transparent");
		expect(remove.parentElement).toHaveClass("group-hover:opacity-100");
	});

	it("identifies a recent repository by its name first and retains its full path", async () => {
		const { row } = await renderWithRecentRepo();
		expect(row.textContent?.trim()).toMatch(/^trunk\s*~?\//);
		expect(row).toHaveAttribute("title", "/Users/test/code/trunk");
	});

	it("lists every recent repo under a Recent heading", async () => {
		preferences.saved.set("recent_repos", [
			{ name: "trunk", path: "/Users/test/code/trunk" },
			{ name: "other", path: "/Users/test/code/other" },
		]);

		render(WelcomeScreen, { props: { onopen: vi.fn() } });

		expect(await screen.findByText("Recent")).toBeInTheDocument();
		expect(screen.getByText("trunk")).toBeInTheDocument();
		expect(screen.getByText("other")).toBeInTheDocument();
	});

	it("shows the folder and network parent of a recent Windows checkout", async () => {
		const path = "\\\\build\\repos\\trunk\\";
		preferences.saved.set("recent_repos", [{ name: "old", path }]);
		render(WelcomeScreen, { props: { onopen: vi.fn() } });

		expect(await screen.findByText("trunk")).toBeVisible();
		expect(screen.getByText("\\\\build\\repos")).toBeVisible();
		expect(
			screen.getByRole("button", { name: `trunk, ${path}` }),
		).toHaveAttribute("title", path);
	});

	it("shows the folder a recent repository on another machine sits in there", async () => {
		const path = "tailnet://delta/Users/ada/code/atlas";
		preferences.saved.set("recent_repos", [{ name: "atlas", path }]);
		render(WelcomeScreen, { props: { onopen: vi.fn() } });

		expect(await screen.findByText("atlas on delta")).toBeVisible();
		expect(screen.getByText("/Users/ada/code")).toBeVisible();
	});

	it("opens the repo the operator clicked", async () => {
		const { row, onopen } = await renderWithRecentRepo();

		await fireEvent.click(row);

		await vi.waitFor(() => {
			expect(onopen).toHaveBeenCalledWith({
				path: "/Users/test/code/trunk",
				name: "trunk",
			});
		});
	});

	it("removes a recent repo without opening it", async () => {
		const onopen = vi.fn();
		preferences.saved.set("recent_repos", [
			{ name: "trunk", path: "/Users/test/code/trunk" },
		]);
		render(WelcomeScreen, { props: { onopen } });
		await screen.findByText("trunk");

		await fireEvent.click(screen.getByLabelText("Remove from recent"));

		await vi.waitFor(() => {
			expect(screen.queryByText("trunk")).not.toBeInTheDocument();
		});
		expect(preferences.saved.get("recent_repos")).toEqual([]);
		expect(onopen).not.toHaveBeenCalled();
	});

	it("offers to choose another folder while opening a repository", async () => {
		const onopen = vi.fn();
		render(WelcomeScreen, {
			props: { onopen, opening: { machine: null, cancel: () => {} } },
		});

		await fireEvent.click(
			screen.getByRole("button", { name: "Open Repository" }),
		);

		expect(onopen).toHaveBeenCalledWith();
		expect(screen.getByRole("status")).toHaveTextContent("Opening repository…");
	});

	describe("while opening a repository on another machine", () => {
		it("says it is connecting to that machine", () => {
			render(WelcomeScreen, {
				props: {
					onopen: () => {},
					opening: { machine: "delta", cancel: () => {} },
				},
			});

			expect(screen.getByRole("status")).toHaveTextContent(
				"Connecting to delta…",
			);
		});

		it("cancels the open at Cancel", async () => {
			let cancelled = 0;
			render(WelcomeScreen, {
				props: {
					onopen: () => {},
					opening: { machine: "delta", cancel: () => cancelled++ },
				},
			});

			await fireEvent.click(screen.getByRole("button", { name: "Cancel" }));

			expect(cancelled).toBe(1);
		});

		it("hands the keys to Open Repository once cancelled", async () => {
			render(WelcomeScreen, {
				props: {
					onopen: () => {},
					opening: { machine: "delta", cancel: () => {} },
				},
			});
			const cancel = screen.getByRole("button", { name: "Cancel" });
			cancel.focus();

			await fireEvent.click(cancel);

			expect(
				screen.getByRole("button", { name: "Open Repository" }),
			).toHaveFocus();
		});

		it("offers no Cancel for a repository on this machine", () => {
			render(WelcomeScreen, {
				props: {
					onopen: () => {},
					opening: { machine: null, cancel: () => {} },
				},
			});

			expect(screen.queryByRole("button", { name: "Cancel" })).toBeNull();
		});
	});
});
