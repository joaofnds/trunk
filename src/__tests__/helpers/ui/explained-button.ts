import { render } from "@testing-library/svelte";
import { createRawSnippet } from "svelte";
import Button from "../../../lib/ui/Button.svelte";

export const label = createRawSnippet(() => ({
	render: () => "<span>Save</span>",
}));

export const REASON = "No threads shown to copy";

export const explainedButton = (props = {}) =>
	render(Button, {
		props: { disabledReason: REASON, children: label, ...props },
	});
