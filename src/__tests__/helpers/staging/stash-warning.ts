import { screen } from "@testing-library/svelte";
import { expect } from "vitest";
import { press } from "../press-button.js";
import { openTab, showCommitForm } from "./commit-form.js";

export const warning = "Nothing to stash. Stage changes first.";

export async function showWarning() {
	const form = await showCommitForm({ stagedCount: 0 });
	await openTab("Stash");
	await press("Stash");
	expect(screen.getByText(warning)).toBeInTheDocument();

	return form;
}
