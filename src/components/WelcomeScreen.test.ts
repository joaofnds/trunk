import { screen } from "@testing-library/svelte";
import { tick } from "svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { getByTooltip } from "../__tests__/helpers/by-tooltip.js";
import { reportSizes } from "../__tests__/helpers/fake-resize-observer.js";
import { droppedFolders } from "../__tests__/helpers/files/shown-path-label.js";
import { tooltipOver } from "../__tests__/helpers/hovered-tooltip.js";
import { press } from "../__tests__/helpers/press-button.js";
import { RepositoryReadHost } from "../__tests__/helpers/repository-read-host.js";
import { errorsShown } from "../__tests__/helpers/shown-toasts.js";
import {
	rememberRecents,
	showWelcomeScreen,
} from "../__tests__/helpers/shown-welcome-screen.js";
import { stubTextWidth } from "../__tests__/helpers/text-canvas.js";
import { layOutText } from "../__tests__/helpers/text-layout.js";
import WelcomeScreen from "./WelcomeScreen.svelte";

const trunk = { name: "trunk", path: "/Users/test/code/trunk" };
const other = { name: "other", path: "/Users/test/code/other" };

describe(WelcomeScreen, () => {
	let host: RepositoryReadHost;

	beforeEach(() => {
		host = RepositoryReadHost.untilTestEnds();
	});

	it("draws Open Repository as the large primary action", async () => {
		await showWelcomeScreen();

		expect(screen.getByRole("button", { name: "Open Repository" })).toHaveClass(
			"bg-accent",
			"h-control-lg",
		);
	});

	it("asks for a folder choice at Open Repository", async () => {
		const asked = await showWelcomeScreen();

		await press("Open Repository");

		expect(asked).toEqual(["choose"]);
	});

	describe("the recent repositories", () => {
		it("are listed under a Recent heading", async () => {
			rememberRecents(host, trunk, other);

			await showWelcomeScreen();

			expect(screen.getByText("Recent")).toBeInTheDocument();
			expect(screen.getByText("trunk")).toBeInTheDocument();
			expect(screen.getByText("other")).toBeInTheDocument();
		});

		it("are named first, and keep their full path", async () => {
			rememberRecents(host, trunk);

			await showWelcomeScreen();

			const row = getByTooltip(document.body, trunk.path);
			expect(row.textContent?.trim()).toMatch(/^trunk\s*~?\//);
		});

		it("show their full path under the pointer once the row cuts it", async () => {
			rememberRecents(host, trunk);
			await showWelcomeScreen();
			const row = getByTooltip(document.body, trunk.path);
			layOutText(row, 400, 150);

			expect(tooltipOver(row)).toBe(trunk.path);
		});

		it("show no tooltip while the row has room for the path", async () => {
			rememberRecents(host, trunk);
			await showWelcomeScreen();
			const row = getByTooltip(document.body, trunk.path);
			layOutText(row, 150, 150);

			expect(tooltipOver(row)).toBeNull();
		});

		it("name the folder and network parent of a Windows checkout", async () => {
			const path = "\\\\build\\repos\\trunk\\";
			rememberRecents(host, { name: "old", path });

			await showWelcomeScreen();

			expect(screen.getByText("trunk")).toBeVisible();
			expect(screen.getByText("\\\\build\\repos")).toBeVisible();
			expect(
				screen.getByRole("button", { name: `trunk, ${path}` }),
			).toHaveAttribute("data-tooltip", path);
		});

		it("leave out whole folders where the row is too narrow for them", async () => {
			const sizes = reportSizes(() => ({
				width: stubTextWidth("…/code"),
				height: 0,
			}));
			rememberRecents(host, trunk);
			await showWelcomeScreen();

			sizes.report();
			await tick();

			expect(droppedFolders()).toEqual(["/Users/test/"]);
		});

		it("name the folder one on another machine sits in there", async () => {
			rememberRecents(host, {
				name: "atlas",
				path: "tailnet://delta/Users/ada/code/atlas",
			});

			await showWelcomeScreen();

			expect(screen.getByText("atlas on delta")).toBeVisible();
			expect(screen.getByText("/Users/ada/code")).toBeVisible();
		});

		it("open on a click", async () => {
			rememberRecents(host, trunk);
			const asked = await showWelcomeScreen();

			await press(/^trunk/);

			expect(asked).toEqual([trunk]);
		});

		it("are removed without being opened", async () => {
			rememberRecents(host, trunk);
			const asked = await showWelcomeScreen();

			await press("Remove from recent");

			expect(screen.queryByText("trunk")).toBeNull();
			expect(host.preferences.get("recent_repos")).toEqual([]);
			expect(asked).toEqual([]);
		});

		it("are reported when they cannot be read", async () => {
			host.refuses("prefs_get", {
				code: "io_error",
				message: "disk not ready",
			});

			await showWelcomeScreen();

			expect(errorsShown()).toEqual(["disk not ready"]);
		});

		it("stay listed, with the reason, when one cannot be removed", async () => {
			rememberRecents(host, trunk);
			await showWelcomeScreen();
			host.refuses("prefs_set", { code: "io_error", message: "disk full" });

			await press("Remove from recent");

			expect(errorsShown()).toEqual(["disk full"]);
			expect(screen.getByText("trunk")).toBeInTheDocument();
		});

		it("show their remove control, a small ghost icon, under the pointer", async () => {
			rememberRecents(host, trunk);

			await showWelcomeScreen();

			const remove = screen.getByLabelText("Remove from recent");
			expect(remove).toHaveClass("w-control-sm", "bg-transparent");
			expect(remove.parentElement).toHaveClass("group-hover:opacity-100");
		});
	});

	describe("while opening a repository", () => {
		it("says so, and still offers to choose another folder", async () => {
			const asked = await showWelcomeScreen({
				opening: { machine: null, cancel: () => {} },
			});

			await press("Open Repository");

			expect(asked).toEqual(["choose"]);
			expect(screen.getByRole("status")).toHaveTextContent(
				"Opening repository…",
			);
		});

		it("offers no Cancel", async () => {
			await showWelcomeScreen({ opening: { machine: null, cancel: () => {} } });

			expect(screen.queryByRole("button", { name: "Cancel" })).toBeNull();
		});
	});

	it("says why the open failed in the place it said it was under way", async () => {
		await showWelcomeScreen({ failure: "Could not open atlas: it moved" });

		expect(screen.getByRole("status")).toHaveTextContent(
			"Could not open atlas: it moved",
		);
	});

	describe("while opening a repository on another machine", () => {
		it("says it is connecting to that machine", async () => {
			await showWelcomeScreen({
				opening: { machine: "delta", cancel: () => {} },
			});

			expect(screen.getByRole("status")).toHaveTextContent(
				"Connecting to delta…",
			);
		});

		it("cancels the open at Cancel", async () => {
			const cancelled: string[] = [];
			await showWelcomeScreen({
				opening: { machine: "delta", cancel: () => cancelled.push("delta") },
			});

			await press("Cancel");

			expect(cancelled).toEqual(["delta"]);
		});

		it("hands the keys to Open Repository once cancelled", async () => {
			await showWelcomeScreen({
				opening: { machine: "delta", cancel: () => {} },
			});
			screen.getByRole("button", { name: "Cancel" }).focus();

			await press("Cancel");

			expect(
				screen.getByRole("button", { name: "Open Repository" }),
			).toHaveFocus();
		});
	});
});
