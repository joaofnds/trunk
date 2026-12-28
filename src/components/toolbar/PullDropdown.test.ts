import { fireEvent, screen, waitFor } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { setLayout, stubLayout } from "../../__tests__/helpers/layout-stub.js";
import {
	openPullOptions,
	pullOptions,
	renderPull,
} from "../../__tests__/helpers/pull-options.js";
import { aPull } from "../../__tests__/helpers/pulled.js";
import {
	aFailureOf,
	idleRemote,
	remoteRunning,
} from "../../__tests__/helpers/remote-state.js";
import { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import { toasts } from "../../lib/toast.svelte.js";
import PullDropdown from "./PullDropdown.svelte";

let host: RepositoryReadHost;

beforeEach(() => {
	host = RepositoryReadHost.untilTestEnds();
});

describe(PullDropdown, () => {
	it("renders the pull button beside its options", () => {
		renderPull();

		expect(screen.getByRole("group")).toContainElement(
			screen.getByRole("button", { name: "Pull" }),
		);
		expect(screen.getByRole("group")).toContainElement(
			screen.getByRole("button", { name: "Pull options" }),
		);
	});

	it("runs the pull action from its main button", async () => {
		let pulls = 0;
		renderPull({
			onpull: () => {
				pulls += 1;
			},
		});

		await fireEvent.click(screen.getByRole("button", { name: "Pull" }));

		expect(pulls).toBe(1);
	});

	it("says that its options open a menu", () => {
		renderPull();

		expect(pullOptions()).toHaveAttribute("aria-haspopup", "menu");
	});

	it("offers a fetch and each way to pull", async () => {
		renderPull();

		await openPullOptions();

		expect(host.contextMenu.groups()).toEqual([
			[
				"Fetch",
				"Fast-forward if Possible",
				"Fast-forward Only",
				"Pull (Rebase)",
			],
		]);
	});

	it("opens the options under their button", async () => {
		stubLayout();
		renderPull();
		setLayout(pullOptions(), { left: 120, top: 8, width: 20, height: 28 });

		await openPullOptions();

		expect(host.contextMenu.openedAt).toEqual({ Logical: { x: 120, y: 36 } });
	});

	it("fetches", async () => {
		host.accepts("git_fetch");
		renderPull();
		await openPullOptions();

		await host.choose("Fetch");

		expect(host.sent("git_fetch")).toEqual([{ path: "/repo" }]);
	});

	it.each([
		{ option: "Fast-forward if Possible", strategy: "ff" },
		{ option: "Fast-forward Only", strategy: "ff-only" },
		{ option: "Pull (Rebase)", strategy: "rebase" },
	])("pulls as $option asks", async ({ option, strategy }) => {
		host.seedResponse("git_pull", aPull());
		renderPull();
		await openPullOptions();

		await host.choose(option);

		expect(host.sent("git_pull")).toEqual([{ path: "/repo", strategy }]);
	});

	it("holds its options while another remote action runs", () => {
		renderPull({ remoteState: remoteRunning("push") });

		expect(pullOptions()).toBeDisabled();
	});

	describe("when a remote operation fails", () => {
		it("records the failure on remoteState without an auto-dismissing toast", async () => {
			host.refuses("git_fetch", {
				code: "non_fast_forward",
				message: "rejected",
			});
			const remoteState = idleRemote();

			renderPull({ remoteState });
			await openPullOptions();
			await host.choose("Fetch");

			await waitFor(() =>
				expect(remoteState.notice).toEqual(
					aFailureOf("fetch", {
						code: "non_fast_forward",
						message: "rejected",
					}),
				),
			);
			expect(toasts.items).toEqual([]);
		});
	});
});
