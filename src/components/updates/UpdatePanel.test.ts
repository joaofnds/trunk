import { fireEvent, render, screen } from "@testing-library/svelte";
import { describe, expect, it } from "vitest";
import type { UpdateStatus } from "../../lib/command-replies.js";
import UpdatePanel from "./UpdatePanel.svelte";

const ready: UpdateStatus = {
	phase: "ready",
	current_version: "1.0.0",
	version: "2.0.0",
	notes: "<script>untrusted release notes</script>",
	message: null,
	downloaded: 100,
	total: 100,
	eligible: true,
};

function mount(
	status = ready,
	frozen = false,
	confirmVersion: string | null = null,
	waiting = false,
) {
	const calls: string[] = [];
	const view = render(UpdatePanel, {
		props: {
			status,
			frozen,
			waiting,
			busy: false,
			error: null,
			retry: undefined,
			confirmVersion,
			onconfirm: (version: string) => calls.push(`confirm:${version}`),
			onconfirmcancel: () => calls.push("confirm-cancel"),
			onwaitcancel: () => calls.push("wait-cancel"),
			onclose: () => calls.push("close"),
			oncheck: () => calls.push("check"),
			ondownload: (version: string) => calls.push(`download:${version}`),
			onrestart: (version: string) => calls.push(`restart:${version}`),
			oncancel: () => calls.push("cancel"),
		},
	});
	return { calls, ...view };
}

describe("update panel", () => {
	it("announces an error once when the status carries the same message", async () => {
		const message = "Update service returned an unsuccessful response";
		const view = mount({ ...ready, phase: "manual", message });

		await view.rerender({ error: message });

		expect(screen.getAllByText(message)).toHaveLength(1);
		expect(screen.getByRole("alert")).toHaveTextContent(message);
	});

	it("requires an explicit restart for the displayed prepared version", async () => {
		const { calls } = mount();

		await fireEvent.click(
			screen.getByRole("button", { name: "Restart Trunk" }),
		);

		expect(calls).toEqual(["restart:2.0.0"]);
	});

	it("shows update guidance in a nonmodal region", () => {
		mount();

		expect(screen.getByRole("region", { name: "Trunk updates" })).toBeVisible();
		expect(screen.getByRole("heading", { name: "Trunk 2.0.0" })).toBeVisible();
		expect(screen.queryByRole("dialog")).toBeNull();
	});

	it("shows the installed version when no update is pending", () => {
		mount({ ...ready, phase: "idle", version: null });

		expect(screen.getByText("Installed version 1.0.0")).toBeVisible();
	});

	it("keeps long release notes out of the panel", () => {
		const notes = "<script>untrusted release notes</script>".repeat(1_000);
		const { container } = mount({ ...ready, notes });

		expect(container).not.toHaveTextContent("untrusted release notes");
		expect(container.querySelector("script")).toBeNull();
		expect(screen.getByRole("link", { name: "Update details" })).toBeVisible();
	});

	it.each([
		["2.0.0", "https://github.com/joaofnds/trunk/releases/tag/v2.0.0"],
		[
			"2.0.0+release/candidate",
			"https://github.com/joaofnds/trunk/releases/tag/v2.0.0%2Brelease%2Fcandidate",
		],
		[null, "https://github.com/joaofnds/trunk/releases/latest"],
	])("links update details to the release for %s", (version, href) => {
		mount({ ...ready, version });

		expect(
			screen.getByRole("link", { name: "Update details" }),
		).toHaveAttribute("href", href);
	});

	it("confirms the displayed version explicitly within the panel", async () => {
		const { calls } = mount(ready, false, "2.0.0");

		await fireEvent.click(
			screen.getByRole("button", { name: "Restart and install 2.0.0" }),
		);

		expect(
			screen.getByRole("heading", { name: "Restart and install 2.0.0?" }),
		).toBeVisible();
		expect(screen.queryByRole("dialog")).toBeNull();
		expect(calls).toEqual(["confirm:2.0.0"]);
	});

	it("cancels restart confirmation without requesting installation", async () => {
		const { calls } = mount(ready, false, "2.0.0");

		await fireEvent.click(screen.getByRole("button", { name: "Cancel" }));

		expect(calls).toEqual(["confirm-cancel"]);
	});

	it("shows how much of the download has arrived", () => {
		mount({ ...ready, phase: "downloading", downloaded: 50 });

		expect(
			screen.getByRole("progressbar", { name: "Update download" }),
		).toHaveProperty("value", 50);
	});

	it("says each step in the status region it already had", async () => {
		const view = mount();
		const region = screen.getByRole("status");
		expect(region).toBeEmptyDOMElement();

		await view.rerender({ status: { ...ready, phase: "checking" } });

		expect(screen.getByRole("status")).toBe(region);
		expect(region).toHaveTextContent("Checking for updates…");
	});

	it("leaves the percentage out of what is read aloud, since each one would be", () => {
		mount({ ...ready, phase: "downloading", downloaded: 50 });

		expect(screen.getByRole("status")).toHaveTextContent(/^Downloading…$/);
		expect(screen.getByText("50%")).toBeVisible();
	});

	it("keeps the restart it asks about while a check runs", () => {
		mount({ ...ready, phase: "checking" }, false, "2.0.0");

		expect(
			screen.getByRole("heading", { name: "Restart and install 2.0.0?" }),
		).toBeVisible();
	});

	it("cancels a download from its progress panel", async () => {
		const { calls } = mount({ ...ready, phase: "downloading", downloaded: 50 });

		await fireEvent.click(
			screen.getByRole("button", { name: "Cancel download" }),
		);

		expect(calls).toEqual(["cancel"]);
	});

	it("draws no bar while the download's size is unknown", () => {
		mount({ ...ready, phase: "downloading", downloaded: 50, total: null });

		expect(screen.getByRole("status")).toHaveTextContent("Downloading…");
		expect(screen.queryByRole("progressbar")).toBeNull();
	});

	it("sends a copy that cannot install updates to the release page", () => {
		mount({
			...ready,
			phase: "manual",
			version: null,
			eligible: false,
		});

		expect(
			screen.getByRole("link", { name: "Download a release" }),
		).toHaveAttribute(
			"href",
			"https://github.com/joaofnds/trunk/releases/latest",
		);
		expect(screen.queryByRole("button", { name: /Restart Trunk/ })).toBeNull();
	});

	describe("while an update action runs", () => {
		const manual: UpdateStatus = {
			...ready,
			phase: "available",
			eligible: false,
		};

		function mountStartingWork() {
			const view = mount(manual);
			view.rerender({ oncheck: () => view.rerender({ busy: true }) });
			return view;
		}

		function action(name: string): HTMLElement {
			return screen.getByRole("button", { name });
		}

		it("shows the pressed action as busy under its own label and holds the others", async () => {
			mountStartingWork();

			await fireEvent.click(action("Check for updates"));

			expect(action("Check for updates")).toHaveAttribute("aria-busy", "true");
			expect(action("Check for updates")).toBeEnabled();
			expect(action("Download update")).toBeDisabled();
		});

		it("holds every action while work it did not start runs", () => {
			const view = mount(manual);

			view.rerender({ busy: true });

			expect(action("Check for updates")).toBeDisabled();
			expect(action("Check for updates")).not.toHaveAttribute("aria-busy");
			expect(action("Download update")).toBeDisabled();
		});

		it("lets go of a pressed action whose work never started", async () => {
			const view = mount(manual);
			await fireEvent.click(action("Check for updates"));

			view.rerender({ busy: true });

			expect(action("Check for updates")).not.toHaveAttribute("aria-busy");
		});

		it("lets go of the pressed action once its work ends", async () => {
			const view = mountStartingWork();
			await fireEvent.click(action("Check for updates"));
			view.rerender({ busy: false });

			view.rerender({ busy: true });

			expect(action("Check for updates")).not.toHaveAttribute("aria-busy");
		});
	});

	it("offers no close or restart action during preparation", () => {
		const { calls } = mount(ready, true);

		expect(screen.getByRole("status")).toHaveTextContent(
			"Saving drafts and preparing to restart…",
		);
		expect(screen.queryByRole("button", { name: "Close" })).toBeNull();
		expect(screen.queryByRole("button", { name: /Restart/ })).toBeNull();
		expect(calls).toEqual([]);
	});
	it.each([
		{ stage: "while Trunk stays usable", frozen: false },
		{ stage: "while the backend finishes earlier work", frozen: true },
	])("offers to cancel a waiting restart $stage", async ({ frozen }) => {
		const { calls } = mount(ready, frozen, null, true);

		await fireEvent.click(
			screen.getByRole("button", { name: "Cancel restart" }),
		);

		expect(screen.getByRole("status")).toHaveTextContent(
			"Trunk will restart when the current work finishes.",
		);
		expect(calls).toEqual(["wait-cancel"]);
	});
	it("keeps keyboard focus inside the panel while the app is frozen", async () => {
		const view = mount();
		screen.getByRole("button", { name: "Restart Trunk" }).focus();

		await view.rerender({ frozen: true });

		expect(screen.getByRole("region", { name: "Trunk updates" })).toHaveFocus();
	});
	it("offers an earlier version while saved data cannot be opened", () => {
		mount({ ...ready, phase: "recovery" }, true);

		expect(
			screen.getByRole("link", { name: "Download a release" }),
		).toHaveAttribute("href", "https://github.com/joaofnds/trunk/releases");
		expect(
			screen.getByText(
				"The version you had before may still open it. Keep your application data if you reinstall.",
			),
		).toBeVisible();
		expect(
			screen.queryByText("Saving drafts and preparing to restart…"),
		).toBeNull();
		expect(screen.queryByRole("button", { name: "Close" })).toBeNull();
	});
});
