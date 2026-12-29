import { fireEvent, screen, waitFor, within } from "@testing-library/svelte";
import { expect } from "vitest";
import type { StartupHarness } from "./startup-harness.js";

export async function openOnMain(app: StartupHarness): Promise<void> {
	app.start();
	await screen.findAllByText("on main");
}

export async function openAppWhilePushing(app: StartupHarness): Promise<void> {
	await openOnMain(app);
	app.host.holdNextReply("git_push");
	await fireEvent.click(screen.getByRole("button", { name: "Push" }));
	await waitFor(() => expect(app.host.count("git_push")).toBe(1));
}

function branchSidebar() {
	return within(screen.getByTestId("branch-sidebar"));
}

export async function sidebarRow(name: string): Promise<Element> {
	await fireEvent.click(
		await branchSidebar().findByRole("button", { name: "Remote (1)" }),
	);
	await fireEvent.click(
		await branchSidebar().findByRole("button", { name: "Tags (1)" }),
	);

	return branchSidebar().findByText(name);
}

export async function graphPill(name: string): Promise<Element> {
	const buttons = await screen.findAllByRole("button", { name });
	const pills = buttons.filter(
		(button) => button.closest("foreignObject") !== null,
	);
	expect(pills).toHaveLength(1);

	return pills[0] as Element;
}

export async function remoteEntriesOn(
	app: StartupHarness,
	target: Element,
	labels: readonly string[],
) {
	await fireEvent.contextMenu(target);
	await waitFor(() =>
		expect(app.host.contextMenu.items().map(({ label }) => label)).toEqual(
			expect.arrayContaining(Array.from(labels)),
		),
	);

	return app.host.contextMenu
		.items()
		.filter(({ label }) => labels.includes(label));
}

export async function menuLabelsOn(
	app: StartupHarness,
	target: Element,
): Promise<string[]> {
	await fireEvent.contextMenu(target);
	await waitFor(() => expect(app.host.contextMenu.items()).not.toEqual([]));

	return app.host.contextMenu.items().map(({ label }) => label);
}
