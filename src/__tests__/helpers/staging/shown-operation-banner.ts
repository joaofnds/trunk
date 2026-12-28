import { render, screen } from "@testing-library/svelte";
import type { ComponentProps } from "svelte";
import OperationBanner from "../../../components/staging/OperationBanner.svelte";
import { StoppedOperation } from "../../../lib/repo/stopped-operation.svelte.js";
import { FakeMessageEditor } from "../fake-message-editor.js";

export function showOperationBanner({
	operation,
	resolved = true,
	message = null,
}: {
	operation: ComponentProps<typeof OperationBanner>["operation"];
	resolved?: boolean;
	message?: string | null;
}) {
	const editor = new FakeMessageEditor(message);
	const shown = { settled: 0, editors: editor.opened };
	const stopped = new StoppedOperation("/repo", {
		openMessageEditor: editor.open,
		onsettled: () => {
			shown.settled += 1;
		},
	});
	render(OperationBanner, { props: { operation, stopped, resolved } });

	return shown;
}

export function bannerText() {
	return operationBanner().textContent?.replace(/\s+/g, " ").trim();
}

export function operationBanner(): HTMLElement {
	return screen.getByTestId("operation-banner");
}
