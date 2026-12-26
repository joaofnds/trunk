import { render, screen } from "@testing-library/svelte";
import UncommittedSummary from "../../../components/graph/UncommittedSummary.svelte";
import { FakeWipRow } from "../fake-wip-row.svelte.js";

export function showUncommittedSummary(
	...shown: ConstructorParameters<typeof FakeWipRow>
) {
	const wip = new FakeWipRow(...shown);
	render(UncommittedSummary, { wip, onfocus: () => {} });

	return wip.asked;
}

export function summaryLabel(): HTMLElement {
	return screen.getByRole("button", { name: /edit commit summary/ });
}
